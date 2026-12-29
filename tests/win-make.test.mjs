import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const makeVersion = spawnSync("make", ["--version"], { encoding: "utf8" });
const skip = process.platform === "win32" ? "POSIX make and sh are exercised on Mac and Linux" : makeVersion.status !== 0 ? "make not installed" : false;

function makeSandbox(name, { roots, realShell = false }) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), `pomar-make-${name}-`)));
  const work = path.join(root, "work dir");
  const binDir = path.join(root, "bin");
  mkdirSync(path.join(work, "tools"), { recursive: true });
  mkdirSync(binDir);
  cpSync(path.join(repoRoot, "tools", "win"), path.join(work, "tools", "win"), { recursive: true });
  const makefile = readFileSync(path.join(repoRoot, "Makefile"), "utf8");
  const rootsValue = (roots ?? []).map((r) => r.replaceAll(" ", "?")).join(" ");
  const patched = roots === null ? makefile : makefile.replace(/^GIT_FOR_WINDOWS_ROOTS := .*$/m, `GIT_FOR_WINDOWS_ROOTS := ${rootsValue}`);
  if (roots !== null) assert.notEqual(patched, makefile);
  const shelled = realShell ? patched.replace(/^SHELL := .*$/m, "SHELL := /bin/sh").replace(/^\.SHELLFLAGS := .*$/m, ".SHELLFLAGS := -c") : patched;
  writeFileSync(path.join(work, "Makefile"), shelled);
  const common = path.join(work, "tools", "win", "common.sh");
  writeFileSync(common, readFileSync(common, "utf8").replace(/^POMAR_LOCAL_DATA=.*$/m, `POMAR_LOCAL_DATA="${path.join(root, "Local Data")}"`));
  return { root, work, binDir };
}

function writeShStub(file) {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, '#!/bin/sh\nexec /bin/sh "$@"\n');
  chmodSync(file, 0o755);
}

function writeGitStub(sandbox, execPath) {
  writeFileSync(path.join(sandbox.binDir, "git"), `#!/bin/sh\n[ "$1" = "--exec-path" ] && echo '${execPath}'\nexit 0\n`);
  chmodSync(path.join(sandbox.binDir, "git"), 0o755);
}

function runMake(sandbox, args) {
  return spawnSync("make", ["OS=Windows_NT", ...args], {
    cwd: sandbox.work,
    encoding: "utf8",
    env: { PATH: `${sandbox.binDir}:${process.env.PATH}` },
  });
}

test("sh lookup: default Git bin/sh.exe is found and quoted despite spaces", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}Z`);
  const sb = makeSandbox("bin", { roots: [gitRoot] });
  writeShStub(path.join(gitRoot, "bin", "sh.exe"));
  const r = runMake(sb, ["-n", "test-config"]);
  assert.equal(r.status, 0, r.stderr);
  assert.ok(r.stdout.includes(`"${gitRoot}/bin/sh.exe" tools/win/test-config.sh`), r.stdout);
});

test("sh lookup: usr/bin/sh.exe is used when bin/sh.exe is missing", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}A`);
  const sb = makeSandbox("usr", { roots: [gitRoot] });
  writeShStub(path.join(gitRoot, "usr", "bin", "sh.exe"));
  const r = runMake(sb, ["-n", "test-config"]);
  assert.equal(r.status, 0, r.stderr);
  assert.ok(r.stdout.includes(`"${gitRoot}/usr/bin/sh.exe" tools/win/test-config.sh`), r.stdout);
});

test("sh lookup: bin/sh.exe wins over usr/bin/sh.exe and the first root wins", { skip }, () => {
  const first = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}B1`);
  const second = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}B2`);
  const sb = makeSandbox("order", { roots: [first, second] });
  writeShStub(path.join(first, "usr", "bin", "sh.exe"));
  writeShStub(path.join(first, "bin", "sh.exe"));
  writeShStub(path.join(second, "bin", "sh.exe"));
  const r = runMake(sb, ["-n", "test-config"]);
  assert.ok(r.stdout.includes(`"${first}/bin/sh.exe"`), r.stdout);
});

test("sh lookup: no Git for Windows stops with one clear line", { skip }, () => {
  const missingRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}E0`);
  const sb = makeSandbox("none", { roots: [missingRoot] });
  writeGitStub(sb, "");
  for (const target of ["dev", "try", "test-config", "restore", "clean-test", "check"]) {
    const r = runMake(sb, [target]);
    assert.notEqual(r.status, 0, target);
    const lines = r.stderr.trim().split("\n").filter((line) => line.includes("Git for Windows"));
    assert.equal(lines.length, 1, `${target}: ${r.stderr}`);
    assert.match(lines[0], /Install it from https:\/\/git-scm.com\/download\/win/);
    assert.doesNotMatch(r.stdout + r.stderr, /CreateProcess|No such file/);
  }
});

test("sh lookup: a git exec-path without sh.exe still reports the install message", { skip }, () => {
  const missingRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}F0`);
  const emptyGit = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}F1`);
  const sb = makeSandbox("nogitsh", { roots: [missingRoot] });
  writeGitStub(sb, `${emptyGit}/mingw64/libexec/git-core`);
  const r = runMake(sb, ["try", "PR=1"]);
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /Git for Windows \(sh.exe\) not found/);
});

test("try and dev reach the scripts through the found sh with PR in the environment", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}G`);
  const sb = makeSandbox("run", { roots: [gitRoot], realShell: true });
  writeShStub(path.join(gitRoot, "bin", "sh.exe"));
  const dry = runMake(sb, ["-n", "try", "PR=18"]);
  assert.ok(dry.stdout.includes(`"${gitRoot}/bin/sh.exe" tools/win/try-pr.sh`), dry.stdout);
  const main = runMake(sb, ["-n", "try-main"]);
  assert.ok(main.stdout.includes(`"${gitRoot}/bin/sh.exe" tools/win/try-pr.sh main`), main.stdout);
  const dev = runMake(sb, ["-n", "dev"]);
  assert.ok(dev.stdout.includes(`"${gitRoot}/bin/sh.exe" tools/win/test-config.sh`), dev.stdout);
  assert.match(dev.stdout, /cargo run --release --locked -p pomar -- --config ".*\/pomar-teste\/config.json" --keep-taskbar/);
  const real = runMake(sb, ["test-config"]);
  assert.equal(real.status, 0, real.stderr);
  assert.ok(existsSync(path.join(sb.root, "Local Data", "pomar-teste", "config.json")));
});

test("check on Windows runs the node tests through the found sh", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}H`);
  const sb = makeSandbox("check", { roots: [gitRoot] });
  writeShStub(path.join(gitRoot, "bin", "sh.exe"));
  const r = runMake(sb, ["-n", "check"]);
  assert.ok(r.stdout.includes(`"${gitRoot}/bin/sh.exe" tools/win/node-tests.sh`), r.stdout);
});

test("unknown target prints the help and fails", { skip }, () => {
  const sb = makeSandbox("unknown", { roots: [] });
  const r = spawnSync("make", ["nonsense"], { cwd: sb.work, encoding: "utf8" });
  assert.notEqual(r.status, 0);
  assert.match(r.stdout, /make try:/);
  assert.match(r.stderr, /Unknown target 'nonsense'/);
});

test("help is the default goal and lists every target without needing sh", { skip }, () => {
  const sb = makeSandbox("help", { roots: [] });
  const r = spawnSync("make", [], { cwd: sb.work, encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
  for (const target of ["help", "dev", "check", "build", "restore", "test-config", "try", "clean-test"]) {
    assert.match(r.stdout, new RegExp(`make ${target}:`));
  }
});

test("PR and TEST_DIR values from the command line never reach a shell command line", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}I`);
  const sb = makeSandbox("inject", { roots: [gitRoot] });
  writeShStub(path.join(gitRoot, "bin", "sh.exe"));
  const r = runMake(sb, ["-n", "try", "clean-test", "dev", "restore", 'PR=1"; touch INJECTED #', "TEST_DIR=C:/Users"]);
  assert.equal(r.status, 0, r.stderr);
  assert.doesNotMatch(r.stdout, /INJECTED|C:\/Users/);
  assert.match(r.stdout, /tools\/win\/try-pr.sh/);
  assert.match(r.stdout, /--config ".*\/pomar-teste\/config.json"/);
});

test("Windows make pins SHELL to cmd.exe under SystemRoot and never to a PATH or cwd sh", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}J`);
  const sb = makeSandbox("shellpin", { roots: [gitRoot] });
  writeShStub(path.join(gitRoot, "bin", "sh.exe"));
  const planted = path.join(sb.work, "sh.exe");
  const plantedMarker = path.join(sb.root, "planted-ran");
  writeFileSync(planted, `#!/bin/sh\ntouch "${plantedMarker}"\nexit 0\n`);
  chmodSync(planted, 0o755);
  const plantedBin = path.join(sb.binDir, "sh.exe");
  writeFileSync(plantedBin, `#!/bin/sh\ntouch "${plantedMarker}"\nexit 0\n`);
  chmodSync(plantedBin, 0o755);
  const r = spawnSync("make", ["-pn", "OS=Windows_NT", "test-config"], {
    cwd: sb.work,
    encoding: "utf8",
    env: { PATH: `${sb.binDir}:${process.env.PATH}`, SystemRoot: "C:\\Windows" },
  });
  assert.match(r.stdout, /^SHELL := C:\/Windows\/System32\/cmd\.exe$/m);
  assert.match(r.stdout, /^\.SHELLFLAGS := \/c$/m);
  assert.ok(r.stdout.includes(`"${gitRoot}/bin/sh.exe" tools/win/test-config.sh`));
  assert.ok(!existsSync(plantedMarker));
});

test("Windows make does not run git or any program while locating sh, so a planted git.exe is never executed", { skip }, () => {
  const missingRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}K0`);
  const sb = makeSandbox("nogitrun", { roots: [missingRoot] });
  const marker = path.join(sb.root, "git-ran");
  for (const dir of [sb.work, sb.binDir]) {
    writeFileSync(path.join(dir, "git"), `#!/bin/sh\ntouch "${marker}"\nexit 0\n`);
    chmodSync(path.join(dir, "git"), 0o755);
  }
  const r = runMake(sb, ["try", "PR=1"]);
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /Git for Windows \(sh.exe\) not found/);
  assert.ok(!existsSync(marker));
});

test("sh lookup: an empty git.exe plus a planted bin/sh.exe on PATH is never used or run", { skip }, () => {
  const missingRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}L0`);
  const plantedRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}L1`);
  const sb = makeSandbox("planted", { roots: [missingRoot], realShell: true });
  const marker = path.join(sb.root, "planted-ran");
  mkdirSync(path.join(plantedRoot, "cmd"), { recursive: true });
  writeFileSync(path.join(plantedRoot, "cmd", "git.exe"), "");
  mkdirSync(path.join(plantedRoot, "bin"), { recursive: true });
  writeFileSync(path.join(plantedRoot, "bin", "sh.exe"), `#!/bin/sh\ntouch "${marker}"\nexec /bin/sh "$@"\n`, { mode: 0o755 });
  for (const target of ["test-config", "try", "dev", "restore", "clean-test", "try-main"]) {
    const r = spawnSync("make", ["OS=Windows_NT", target], {
      cwd: sb.work,
      encoding: "utf8",
      env: { PATH: `${path.join(plantedRoot, "cmd")}:${path.join(plantedRoot, "bin")}:${process.env.PATH}` },
    });
    assert.notEqual(r.status, 0, target);
    assert.match(r.stderr, /Git for Windows \(sh.exe\) not found/, target);
    assert.match(r.stderr, /POMAR_GIT_SH/, target);
    assert.ok(!existsSync(marker), target);
  }
});

test("sh lookup: POMAR_GIT_SH chosen by the owner is used, even with spaces and backslashes", { skip }, () => {
  const missingRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}N0`);
  const ownerRoot = path.join(realpathSync(tmpdir()), `Owner Git ${process.pid}N1`);
  const sb = makeSandbox("explicit", { roots: [missingRoot] });
  writeShStub(path.join(ownerRoot, "bin", "sh.exe"));
  const viaEnv = spawnSync("make", ["-n", "OS=Windows_NT", "test-config"], { cwd: sb.work, encoding: "utf8", env: { PATH: process.env.PATH, POMAR_GIT_SH: path.join(ownerRoot, "bin", "sh.exe") } });
  assert.equal(viaEnv.status, 0, viaEnv.stderr);
  assert.ok(viaEnv.stdout.includes(`"${ownerRoot}/bin/sh.exe" tools/win/test-config.sh`), viaEnv.stdout);
  const viaBackslash = spawnSync("make", ["-n", "OS=Windows_NT", "test-config"], { cwd: sb.work, encoding: "utf8", env: { PATH: process.env.PATH, POMAR_GIT_SH: `${ownerRoot}/bin/sh.exe`.replaceAll("/", "\\") } });
  assert.equal(viaBackslash.status, 0, viaBackslash.stderr);
  assert.ok(viaBackslash.stdout.includes(`"${ownerRoot}/bin/sh.exe"`), viaBackslash.stdout);
});

test("sh lookup: POMAR_GIT_SH pointing to a missing file stops and names the variable", { skip }, () => {
  const sb = makeSandbox("explicit-missing", { roots: [] });
  const r = spawnSync("make", ["-n", "OS=Windows_NT", "test-config"], { cwd: sb.work, encoding: "utf8", env: { PATH: process.env.PATH, POMAR_GIT_SH: "/nonexistent dir/sh.exe" } });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /POMAR_GIT_SH is set to '\/nonexistent dir\/sh.exe' but that file does not exist/);
});

test("sh lookup: the fixed roots come from ProgramFiles, ProgramW6432 and LOCALAPPDATA/Programs/Git", { skip }, () => {
  const base = realpathSync(tmpdir());
  const cases = [
    { env: { ProgramFiles: path.join(base, `PF ${process.pid}`) }, sh: (e) => path.join(e.ProgramFiles, "Git", "bin", "sh.exe") },
    { env: { ProgramW6432: path.join(base, `PW ${process.pid}`) }, sh: (e) => path.join(e.ProgramW6432, "Git", "usr", "bin", "sh.exe") },
    { env: { LOCALAPPDATA: path.join(base, `LA ${process.pid}`) }, sh: (e) => path.join(e.LOCALAPPDATA, "Programs", "Git", "bin", "sh.exe") },
  ];
  for (const { env, sh } of cases) {
    const sb = makeSandbox("fixedroots", { roots: null });
    const shPath = sh(env);
    writeShStub(shPath);
    const r = spawnSync("make", ["-n", "OS=Windows_NT", "test-config"], { cwd: sb.work, encoding: "utf8", env: { PATH: process.env.PATH, ...env } });
    assert.equal(r.status, 0, r.stderr);
    assert.ok(r.stdout.includes(`"${shPath}" tools/win/test-config.sh`), r.stdout);
  }
});

test("sh lookup: PATH is never consulted", { skip }, () => {
  const sb = makeSandbox("nopath", { roots: null });
  const src = readFileSync(path.join(sb.work, "Makefile"), "utf8");
  assert.doesNotMatch(src, /\$\((PATH|Path)\)/);
  assert.doesNotMatch(src, /git\.exe/);
});

test("the test config path in make comes from LOCALAPPDATA with forward slashes", { skip }, () => {
  const gitRoot = path.join(realpathSync(tmpdir()), `Pomar Git ${process.pid}M`);
  const sb = makeSandbox("localappdata", { roots: [gitRoot] });
  writeShStub(path.join(gitRoot, "bin", "sh.exe"));
  const r = spawnSync("make", ["-n", "OS=Windows_NT", "dev"], {
    cwd: sb.work,
    encoding: "utf8",
    env: { PATH: process.env.PATH, LOCALAPPDATA: "C:\\Users\\Some One\\AppData\\Local" },
  });
  assert.ok(r.stdout.includes('--config "C:/Users/Some One/AppData/Local/pomar-teste/config.json" --keep-taskbar'), r.stdout);
});
