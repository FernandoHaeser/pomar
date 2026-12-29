import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, statSync, symlinkSync, utimesSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const hasJq = spawnSync("jq", ["--version"]).status === 0;
const skip = process.platform === "win32" ? "POSIX sh scripts are exercised on Mac and Linux" : !hasJq ? "jq is required to run the gh jq filters in the stub" : false;

const SHA = "a".repeat(40);
const MERGE_SHA = "b".repeat(40);
const EXE_BYTES = "#!/bin/sh\necho FAKE EXE RAN \"$@\"\n";
const EXE_HASH = createHash("sha256").update(EXE_BYTES).digest("hex");

function privateTestDir(sb) {
  mkdirSync(sb.testDir, { recursive: true });
  chmodSync(sb.testDir, 0o700);
}

function makeSandbox(name) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), `pomar-win-${name}-`)));
  const scriptsDir = path.join(root, "scripts dir");
  const localData = path.join(root, "Local Data");
  const testDir = path.join(localData, "pomar-teste");
  mkdirSync(localData);
  const binDir = path.join(root, "bin");
  mkdirSync(scriptsDir);
  mkdirSync(binDir);
  cpSync(path.join(repoRoot, "tools", "win"), scriptsDir, { recursive: true });
  const common = readFileSync(path.join(scriptsDir, "common.sh"), "utf8").replace(/^POMAR_LOCAL_DATA=.*$/m, `POMAR_LOCAL_DATA="${localData}"`);
  assert.notEqual(common, readFileSync(path.join(repoRoot, "tools", "win", "common.sh"), "utf8"));
  const toolDir = path.join(root, "git utils");
  mkdirSync(toolDir);
  writeFileSync(path.join(toolDir, "sort"), '#!/bin/sh\nexec /usr/bin/sort "$@"\n');
  chmodSync(path.join(toolDir, "sort"), 0o755);
  writeFileSync(path.join(scriptsDir, "common.sh"), common.replace('POMAR_TOOL_DIRS="/usr/bin:/mingw64/bin"', `POMAR_TOOL_DIRS="${toolDir}"`));
  return { root, scriptsDir, testDir, localData, binDir, toolDir };
}

function writeGhStub(sandbox, scenarioData) {
  const fixture = path.join(sandbox.root, "scenario.json");
  writeFileSync(fixture, JSON.stringify(scenarioData));
  const stub = path.join(sandbox.root, "gh-stub.mjs");
  writeFileSync(
    path.join(sandbox.binDir, "gh"),
    `#!/bin/sh\necho "gh $*" >> "${sandbox.root}/gh.calls"\nexec node "${stub}" "$@"\n`,
  );
  chmodSync(path.join(sandbox.binDir, "gh"), 0o755);
  writeFileSync(
    stub,
    `import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { spawnSync } from "node:child_process";
const s = JSON.parse(readFileSync(${JSON.stringify(fixture)}, "utf8"));
const a = process.argv.slice(2);
const fail = (m) => { process.stderr.write(m + "\\n"); process.exit(1); };
const flag = (name) => { const i = a.indexOf(name); return i === -1 ? null : a[i + 1]; };
const jq = (doc, filter) => {
  const r = spawnSync("jq", ["-r", filter], { input: JSON.stringify(doc), encoding: "utf8" });
  if (r.status !== 0) fail("jq failed: " + r.stderr);
  process.stdout.write(r.stdout);
};
const repo = "FernandoHaeser/pomar";
if (a[0] === "pr" && a[1] === "view") {
  if (flag("--repo") !== repo || s.pr === null) fail("no pr");
  jq(s.pr, flag("--jq"));
} else if (a[0] === "api" && /^repos\\/FernandoHaeser\\/pomar\\/actions\\/runs\\?/.test(a[1])) {
  if (s.runsFail) { process.stdout.write("partial"); fail("boom"); }
  jq({ workflow_runs: s.runs }, flag("--jq"));
} else if (a[0] === "api" && /^repos\\/FernandoHaeser\\/pomar\\/actions\\/runs\\/\\d+\\/artifacts$/.test(a[1])) {
  jq({ artifacts: s.artifacts }, flag("--jq"));
} else if (a[0] === "api" && /^repos\\/FernandoHaeser\\/pomar\\/actions\\/runs\\/\\d+\\/jobs$/.test(a[1])) {
  jq({ jobs: s.jobs }, flag("--jq"));
} else if (a[0] === "api" && /^repos\\/FernandoHaeser\\/pomar\\/actions\\/jobs\\/\\d+\\/logs$/.test(a[1])) {
  process.stdout.write(s.log);
  if (s.logFail) fail("log gone");
} else if (a[0] === "run" && a[1] === "download") {
  if (flag("--repo") !== repo) fail("wrong repo");
  const d = flag("--dir");
  mkdirSync(d, { recursive: true });
  writeFileSync(d + "/pomar.exe", s.exeBytes, { mode: 0o755 });
} else fail("unexpected gh call " + a.join(" "));
`,
  );
}

function run(overrides = {}) {
  return {
    id: 100,
    name: "CI",
    conclusion: "success",
    head_sha: SHA,
    event: "push",
    head_branch: "feat/x",
    created_at: "2026-01-02T00:00:00Z",
    head_repository: { full_name: "FernandoHaeser/pomar" },
    ...overrides,
  };
}

function scenario(overrides = {}) {
  return {
    pr: { headRefOid: SHA, headRefName: "feat/x", headRepository: { name: "pomar" }, headRepositoryOwner: { login: "FernandoHaeser" } },
    runs: [run()],
    artifacts: [{ name: `pomar-${SHA}.exe`, expired: false }],
    jobs: [{ id: 555, name: "check", conclusion: "success" }],
    log: `2026-01-02T00:00:01Z build noise\n2026-01-02T00:00:02Z SHA256 ${EXE_HASH}\n`,
    exeBytes: EXE_BYTES,
    ...overrides,
  };
}

function runTry(sandbox, scenarioData, env = {}, args = []) {
  writeGhStub(sandbox, scenarioData);
  return spawnSync("sh", [path.join(sandbox.scriptsDir, "try-pr.sh"), ...args], {
    encoding: "utf8",
    env: { PATH: `${sandbox.binDir}:${process.env.PATH}`, PR: "7", ...env },
  });
}

function ghCalls(sandbox) {
  const file = path.join(sandbox.root, "gh.calls");
  return existsSync(file) ? readFileSync(file, "utf8") : "";
}

test("try: happy path on a push run verifies the hash and runs the exe", { skip }, () => {
  const sb = makeSandbox("happy");
  const r = runTry(sb, scenario());
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /SHA256 ok/);
  assert.match(r.stdout, /FAKE EXE RAN --config .*pomar-teste\/config.json --keep-taskbar/);
  assert.ok(existsSync(path.join(sb.testDir, "config.json")));
  assert.ok(!existsSync(path.join(sb.testDir, ".try-tmp")));
});

test("try: pull_request run uses the merge-sha artifact name", { skip }, () => {
  const sb = makeSandbox("merge");
  const r = runTry(
    sb,
    scenario({
      runs: [run({ id: 101, event: "pull_request" })],
      artifacts: [{ name: `pomar-${MERGE_SHA}.exe`, expired: false }],
    }),
  );
  assert.equal(r.status, 0, r.stderr);
  assert.match(ghCalls(sb), new RegExp(`--name pomar-${MERGE_SHA}.exe`));
});

test("try: push run with an artifact of another sha is rejected", { skip }, () => {
  const sb = makeSandbox("pushsha");
  const r = runTry(sb, scenario({ artifacts: [{ name: `pomar-${MERGE_SHA}.exe`, expired: false }] }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /expected pomar-a{40}\.exe/);
});

for (const bad of ['1"; touch INJECTED #', "1 2", "abc", "", "01", "$(touch INJECTED)", "1;2", "../1"]) {
  test(`try: PR value ${JSON.stringify(bad)} is rejected before any gh call or file write`, { skip }, () => {
    const sb = makeSandbox("inject");
    const r = runTry(sb, scenario(), { PR: bad });
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /usage: make try PR=<number>/);
    assert.equal(ghCalls(sb), "");
    assert.ok(!existsSync(sb.testDir));
    assert.ok(!existsSync(path.join(sb.root, "INJECTED")));
    assert.ok(!existsSync(path.join(sb.scriptsDir, "INJECTED")));
  });
}

test("try: unset PR is rejected", { skip }, () => {
  const sb = makeSandbox("nopr");
  writeGhStub(sb, scenario());
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "try-pr.sh")], { encoding: "utf8", env: { PATH: `${sb.binDir}:${process.env.PATH}` } });
  assert.notEqual(r.status, 0);
  assert.equal(ghCalls(sb), "");
});

test("try: hash mismatch deletes the exe and does not run it", { skip }, () => {
  const sb = makeSandbox("mismatch");
  const r = runTry(sb, scenario({ log: `ts SHA256 ${"f".repeat(64)}\n` }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /SHA256 mismatch/);
  assert.ok(!existsSync(path.join(sb.testDir, "pr-7", "pomar.exe")));
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("try: log without a hash line is rejected", { skip }, () => {
  const sb = makeSandbox("nohash");
  const r = runTry(sb, scenario({ log: "ts nothing here\n" }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /0 SHA256 lines/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("try: two SHA256 lines in the log are ambiguous and rejected", { skip }, () => {
  const sb = makeSandbox("ambiguous");
  const r = runTry(sb, scenario({ log: `ts SHA256 ${"a".repeat(64)}\nts SHA256 ${EXE_HASH}\n` }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /2 SHA256 lines/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("try: a failing log fetch fails closed even if it printed a matching hash", { skip }, () => {
  const sb = makeSandbox("logfail");
  const r = runTry(sb, scenario({ logFail: true }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /could not read the log/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("try: a failing run listing fails closed", { skip }, () => {
  const sb = makeSandbox("runsfail");
  const r = runTry(sb, scenario({ runsFail: true }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /could not list CI runs/);
});

test("try: PR with no successful run for the head branch is rejected", { skip }, () => {
  const sb = makeSandbox("norun");
  const r = runTry(sb, scenario({ runs: [run({ head_branch: "other-branch" })] }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /no successful CI run/);
});

test("try: the newest matching run is picked", { skip }, () => {
  const sb = makeSandbox("newest");
  const r = runTry(
    sb,
    scenario({
      runs: [
        run({ id: 100, created_at: "2026-01-01T00:00:00Z" }),
        run({ id: 300, created_at: "2026-01-03T00:00:00Z" }),
        run({ id: 200, created_at: "2026-01-02T00:00:00Z" }),
      ],
    }),
  );
  assert.equal(r.status, 0, r.stderr);
  assert.match(ghCalls(sb), /runs\/300\/artifacts/);
  assert.doesNotMatch(ghCalls(sb), /runs\/100\//);
});

test("try: fork PR head is rejected", { skip }, () => {
  const sb = makeSandbox("fork");
  const r = runTry(sb, scenario({ pr: { headRefOid: SHA, headRefName: "feat/x", headRepository: { name: "pomar" }, headRepositoryOwner: { login: "someone-else" } } }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /not FernandoHaeser\/pomar/);
  assert.doesNotMatch(ghCalls(sb), /actions/);
});

test("try: PR that cannot be read is rejected", { skip }, () => {
  const sb = makeSandbox("nopr2");
  const r = runTry(sb, scenario({ pr: null }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /could not read PR/);
});

test("try: malformed head sha is rejected", { skip }, () => {
  const sb = makeSandbox("badsha");
  const r = runTry(sb, scenario({ pr: { headRefOid: 'x"; touch INJECTED #', headRefName: "feat/x", headRepository: { name: "pomar" }, headRepositoryOwner: { login: "FernandoHaeser" } } }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /unexpected head commit/);
  assert.doesNotMatch(ghCalls(sb), /actions/);
});

test("try: expired or missing artifact is rejected", { skip }, () => {
  const sb = makeSandbox("noartifact");
  const r = runTry(sb, scenario({ artifacts: [] }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /0 pomar-<sha>.exe artifacts/);
});

test("try: two candidate artifacts are rejected", { skip }, () => {
  const sb = makeSandbox("twoartifacts");
  const r = runTry(sb, scenario({ artifacts: [{ name: `pomar-${SHA}.exe`, expired: false }, { name: `pomar-${MERGE_SHA}.exe`, expired: false }] }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /2 pomar-<sha>.exe artifacts/);
});

test("try: more than one check job is rejected", { skip }, () => {
  const sb = makeSandbox("twojobs");
  const r = runTry(sb, scenario({ jobs: [{ id: 1, name: "check", conclusion: "success" }, { id: 2, name: "check", conclusion: "success" }] }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /2 successful 'check' jobs/);
});

function runClean(sandbox, input, env = {}) {
  const stubDir = path.join(sandbox.root, "cleanbin");
  mkdirSync(stubDir, { recursive: true });
  const rmLog = path.join(sandbox.root, "rm.calls");
  writeFileSync(path.join(stubDir, "rm"), `#!/bin/sh\necho "$@" >> "${rmLog}"\n/bin/rm "$@"\n`);
  chmodSync(path.join(stubDir, "rm"), 0o755);
  const r = spawnSync("sh", [path.join(sandbox.scriptsDir, "clean-test.sh")], {
    encoding: "utf8",
    input,
    env: { PATH: `${stubDir}:${process.env.PATH}`, ...env },
  });
  return { r, rmCalls: existsSync(rmLog) ? readFileSync(rmLog, "utf8") : "" };
}

test("clean-test: removes exactly the fixed folder after a yes", { skip }, () => {
  const sb = makeSandbox("clean-yes");
  mkdirSync(path.join(sb.testDir, "pr-1"), { recursive: true });
  const { r, rmCalls } = runClean(sb, "y\n");
  assert.equal(r.status, 0, r.stderr);
  assert.ok(!existsSync(sb.testDir));
  assert.equal(rmCalls.trim(), `-rf ${sb.testDir}`);
});

test("clean-test: keeps everything on no or empty answer", { skip }, () => {
  for (const input of ["n\n", "\n", ""]) {
    const sb = makeSandbox("clean-no");
    privateTestDir(sb);
    const { r, rmCalls } = runClean(sb, input);
    assert.equal(r.status, 0, r.stderr);
    assert.ok(existsSync(sb.testDir));
    assert.equal(rmCalls, "");
  }
});

test("clean-test: ignores TEST_DIR and similar variables from the environment", { skip }, () => {
  const sb = makeSandbox("clean-env");
  const victim = path.join(sb.root, "victim");
  mkdirSync(victim);
  privateTestDir(sb);
  const { r, rmCalls } = runClean(sb, "y\n", { TEST_DIR: victim, POMAR_TEST_DIR: victim, PR: victim });
  assert.equal(r.status, 0, r.stderr);
  assert.ok(existsSync(victim));
  assert.ok(!existsSync(sb.testDir));
  assert.equal(rmCalls.trim(), `-rf ${sb.testDir}`);
});

test("clean-test: refuses when the folder is a symlink to elsewhere", { skip }, async () => {
  const { symlinkSync } = await import("node:fs");
  const sb = makeSandbox("clean-link");
  const victim = path.join(sb.root, "victim");
  mkdirSync(victim);
  symlinkSync(victim, sb.testDir);
  const { r, rmCalls } = runClean(sb, "y\n");
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /symbolic link/);
  assert.ok(existsSync(victim));
  assert.equal(rmCalls, "");
});

test("clean-test: nothing to do when the folder is missing", { skip }, () => {
  const sb = makeSandbox("clean-missing");
  const { r, rmCalls } = runClean(sb, "y\n");
  assert.equal(r.status, 0);
  assert.match(r.stdout, /nothing to remove/);
  assert.equal(rmCalls, "");
});

test("clean-test: the shipped test folder is exactly <LOCALAPPDATA>/pomar-teste", { skip }, () => {
  const common = readFileSync(path.join(repoRoot, "tools", "win", "common.sh"), "utf8");
  assert.match(common, /^POMAR_TEST_DIR="\$POMAR_LOCAL_DATA\/pomar-teste"$/m);
  assert.match(common, /^POMAR_REPO="FernandoHaeser\/pomar"$/m);
  assert.doesNotMatch(common, /C:\/pomar-teste/);
});

test("test-config: creates the config once and keeps an existing one", { skip }, () => {
  const sb = makeSandbox("config");
  const run = () => spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.equal(run().status, 0);
  const file = path.join(sb.testDir, "config.json");
  const parsed = JSON.parse(readFileSync(file, "utf8"));
  assert.equal(parsed.hide_windows_taskbar, false);
  writeFileSync(file, '{"custom":true}');
  assert.equal(run().status, 0);
  assert.equal(readFileSync(file, "utf8"), '{"custom":true}');
});

function installDownload(sb, pr, { bytes = EXE_BYTES, savedHash = EXE_HASH, withHashFile = true } = {}) {
  privateTestDir(sb);
  const dir = path.join(sb.testDir, `pr-${pr}`);
  mkdirSync(dir, { recursive: true });
  writeFileSync(path.join(dir, "pomar.exe"), bytes, { mode: 0o755 });
  if (withHashFile) writeFileSync(path.join(dir, "pomar.exe.sha256"), `${savedHash}\n`);
  return path.join(dir, "pomar.exe");
}

function runRestore(sb, cwd = sb.root, env = {}) {
  return spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd, env: { PATH: process.env.PATH, ...env } });
}

test("restore: runs a downloaded exe only after rechecking the hash saved by try", { skip }, () => {
  const sb = makeSandbox("restore");
  installDownload(sb, 3);
  const r = runRestore(sb);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /FAKE EXE RAN --restore-taskbar/);
  assert.match(r.stdout, /pomar-teste\/pr-3\/pomar.exe/);
});

test("restore: refuses a downloaded exe swapped after verification", { skip }, () => {
  const sb = makeSandbox("restore-swap");
  installDownload(sb, 3, { bytes: "#!/bin/sh\necho SWAPPED\n" });
  const r = runRestore(sb);
  assert.notEqual(r.status, 0);
  assert.doesNotMatch(r.stdout, /SWAPPED|FAKE EXE RAN/);
  assert.match(r.stderr, /hash differs/);
});

test("restore: refuses a downloaded exe with no saved hash", { skip }, () => {
  const sb = makeSandbox("restore-nohash");
  installDownload(sb, 3, { withHashFile: false });
  const r = runRestore(sb);
  assert.notEqual(r.status, 0);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("restore: prefers the owned local build without any hash check", { skip }, () => {
  const sb = makeSandbox("restore-local");
  installDownload(sb, 3);
  const work = path.join(sb.root, "repo");
  mkdirSync(path.join(work, "target", "release"), { recursive: true });
  writeFileSync(path.join(work, "target", "release", "pomar.exe"), '#!/bin/sh\necho LOCAL BUILD "$@"\n', { mode: 0o755 });
  const r = runRestore(sb, work);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /LOCAL BUILD --restore-taskbar/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("restore: among verified downloads the newest wins and tampered ones are skipped", { skip }, () => {
  const sb = makeSandbox("restore-newest");
  const older = installDownload(sb, 1);
  const newer = installDownload(sb, 2, { bytes: "#!/bin/sh\necho TAMPERED\n" });
  const now = Date.now() / 1000;
  utimesSync(older, now - 100, now - 100);
  utimesSync(newer, now, now);
  const r = runRestore(sb);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /pr-1\/pomar.exe/);
  assert.doesNotMatch(r.stdout, /TAMPERED/);
});

test("restore: clear error when no exe exists", { skip }, () => {
  const sb = makeSandbox("restore-none");
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /no verified pomar.exe found/);
});

const decoys = {
  "head sha": run({ id: 900, head_sha: MERGE_SHA }),
  "head repository": run({ id: 901, head_repository: { full_name: "someone-else/pomar" } }),
  "event": run({ id: 902, event: "workflow_dispatch" }),
  "branch": run({ id: 903, head_branch: "other-branch" }),
  "workflow name": run({ id: 904, name: "Release" }),
  "conclusion": run({ id: 905, conclusion: "failure" }),
};

for (const [filter, decoy] of Object.entries(decoys)) {
  test(`trust filter: a run differing only by ${filter} is never used`, { skip }, () => {
    const sb = makeSandbox(`decoy-${decoy.id}`);
    const only = runTry(sb, scenario({ runs: [{ ...decoy, created_at: "2026-02-01T00:00:00Z" }] }));
    assert.notEqual(only.status, 0);
    assert.match(only.stderr, /no successful CI run/);
    assert.doesNotMatch(ghCalls(sb), new RegExp(`runs/${decoy.id}/`));
    assert.doesNotMatch(only.stdout, /FAKE EXE RAN/);
  });

  test(`trust filter: a newer decoy differing by ${filter} loses to the older genuine run`, { skip }, () => {
    const sb = makeSandbox(`decoy2-${decoy.id}`);
    const r = runTry(sb, scenario({ runs: [run({ id: 100, created_at: "2026-01-01T00:00:00Z" }), { ...decoy, created_at: "2026-02-01T00:00:00Z" }] }));
    assert.equal(r.status, 0, r.stderr);
    assert.match(ghCalls(sb), /runs\/100\/artifacts/);
    assert.doesNotMatch(ghCalls(sb), new RegExp(`runs/${decoy.id}/`));
  });
}

test("trust filter: expired artifact is never used", { skip }, () => {
  const sb = makeSandbox("expired");
  const r = runTry(sb, scenario({ artifacts: [{ name: `pomar-${SHA}.exe`, expired: true }] }));
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /0 pomar-<sha>.exe artifacts/);
});

test("trust filter: artifact name must be pomar-<40 hex>.exe", { skip }, () => {
  for (const event of ["push", "pull_request"]) {
    for (const name of ["pomar-latest.exe", `pomar-${SHA}.zip`, `evil-${SHA}.exe`, `pomar-${SHA}.exe.bak`, `xpomar-${SHA}.exe`, `pomar-${SHA.toUpperCase()}.exe`]) {
      const sb = makeSandbox("artname");
      const r = runTry(sb, scenario({ runs: [run({ event })], artifacts: [{ name, expired: false }] }));
      assert.notEqual(r.status, 0, `${event} ${name}`);
      assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
    }
  }
});

test("trust filter: only the successful check job is used", { skip }, () => {
  for (const jobs of [[{ id: 7, name: "msrv", conclusion: "success" }], [{ id: 7, name: "check", conclusion: "failure" }]]) {
    const sb = makeSandbox("jobfilter");
    const r = runTry(sb, scenario({ jobs }));
    assert.notEqual(r.status, 0);
    assert.doesNotMatch(ghCalls(sb), /jobs\/7\/logs/);
  }
});

test("trust filter: a hash line from a non-matching format is not accepted", { skip }, () => {
  for (const log of [`ts SHA256: ${EXE_HASH}\n`, `ts sha256 ${EXE_HASH}\n`, `ts SHA256 ${EXE_HASH.slice(1)}\n`, `ts SHA256 ${EXE_HASH}0\n`, `ts SHA256 ${EXE_HASH} trailing\n`, `ts SHA256 ${EXE_HASH}\textra\n`, `ts SHA256 ${EXE_HASH.toUpperCase()}\n`]) {
    const sb = makeSandbox("hashfmt");
    const r = runTry(sb, scenario({ log }));
    assert.notEqual(r.status, 0, log);
    assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
  }
});

test("try: every gh call targets only FernandoHaeser/pomar", { skip }, () => {
  const sb = makeSandbox("repoargs");
  const r = runTry(sb, scenario());
  assert.equal(r.status, 0, r.stderr);
  for (const line of ghCalls(sb).trim().split("\n")) {
    assert.match(line, /FernandoHaeser\/pomar/, line);
  }
  assert.match(ghCalls(sb), /run download 100 --repo FernandoHaeser\/pomar --name pomar-a{40}\.exe/);
});

function failingSha256(sandbox) {
  const dir = path.join(sandbox.root, "hashbin");
  mkdirSync(dir);
  for (const name of ["sha256sum", "shasum"]) {
    writeFileSync(path.join(dir, name), "#!/bin/sh\nexit 1\n");
    chmodSync(path.join(dir, name), 0o755);
  }
  return dir;
}

test("try: a hashing failure leaves no exe behind and restore never runs a download", { skip }, () => {
  const sb = makeSandbox("hashfail");
  const stubDir = failingSha256(sb);
  writeGhStub(sb, scenario());
  const env = { PATH: `${stubDir}:${sb.binDir}:${process.env.PATH}`, PR: "7" };
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "try-pr.sh")], { encoding: "utf8", env });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /could not hash/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
  assert.ok(!existsSync(path.join(sb.testDir, "pr-7", "pomar.exe")));
  const restore = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.notEqual(restore.status, 0);
  assert.doesNotMatch(restore.stdout, /FAKE EXE RAN/);
});

test("try: a mismatch leaves no exe behind and restore never runs a download", { skip }, () => {
  const sb = makeSandbox("mismatch2");
  const r = runTry(sb, scenario({ log: `ts SHA256 ${"f".repeat(64)}\n` }));
  assert.notEqual(r.status, 0);
  assert.ok(!existsSync(path.join(sb.testDir, "pr-7", "pomar.exe")));
  const restore = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.notEqual(restore.status, 0);
  assert.doesNotMatch(restore.stdout, /FAKE EXE RAN/);
});

test("try: a failed try keeps the previously verified exe of the same PR", { skip }, () => {
  const sb = makeSandbox("keepold");
  assert.equal(runTry(sb, scenario()).status, 0);
  const exe = path.join(sb.testDir, "pr-7", "pomar.exe");
  const before = readFileSync(exe, "utf8");
  const r = runTry(sb, scenario({ log: `ts SHA256 ${"f".repeat(64)}\n`, exeBytes: "#!/bin/sh\necho OTHER\n" }));
  assert.notEqual(r.status, 0);
  assert.equal(readFileSync(exe, "utf8"), before);
});

test("links: try refuses a symlinked base folder and deletes nothing outside", { skip }, () => {
  const sb = makeSandbox("link-base");
  const victim = path.join(sb.root, "victim");
  mkdirSync(path.join(victim, "pr-7"), { recursive: true });
  writeFileSync(path.join(victim, "pr-7", "keep.txt"), "keep");
  symlinkSync(victim, sb.testDir);
  const r = runTry(sb, scenario());
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /symbolic link/);
  assert.ok(existsSync(path.join(victim, "pr-7", "keep.txt")));
  assert.deepEqual(readdirSyncSorted(victim), ["pr-7"]);
  assert.equal(ghCalls(sb), "");
});

test("links: try refuses a symlinked parent component", { skip }, () => {
  const sb = makeSandbox("link-parent");
  const realParent = path.join(sb.root, "real");
  mkdirSync(path.join(realParent, "pomar-teste", "pr-7"), { recursive: true });
  writeFileSync(path.join(realParent, "pomar-teste", "pr-7", "keep.txt"), "keep");
  const linkParent = path.join(sb.root, "linkparent");
  symlinkSync(realParent, linkParent);
  const common = path.join(sb.scriptsDir, "common.sh");
  writeFileSync(common, readFileSync(common, "utf8").replace(`POMAR_LOCAL_DATA="${sb.localData}"`, `POMAR_LOCAL_DATA="${linkParent}"`));
  const r = runTry(sb, scenario());
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /symbolic link/);
  assert.ok(existsSync(path.join(realParent, "pomar-teste", "pr-7", "keep.txt")));
});

test("links: try refuses a symlinked pr folder and a symlinked scratch folder", { skip }, () => {
  for (const sub of ["pr-7", ".try-tmp"]) {
    const sb = makeSandbox("link-sub");
    const victim = path.join(sb.root, "victim");
    mkdirSync(victim);
    writeFileSync(path.join(victim, "keep.txt"), "keep");
    privateTestDir(sb);
    symlinkSync(victim, path.join(sb.testDir, sub));
    const r = runTry(sb, scenario());
    assert.notEqual(r.status, 0, sub);
    assert.ok(existsSync(path.join(victim, "keep.txt")), sub);
    assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
  }
});

test("links: test-config refuses a symlinked base folder and writes nothing outside", { skip }, () => {
  const sb = makeSandbox("link-config");
  const victim = path.join(sb.root, "victim");
  mkdirSync(victim);
  symlinkSync(victim, sb.testDir);
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.notEqual(r.status, 0);
  assert.deepEqual(readdirSyncSorted(victim), []);
});

test("links: restore refuses a symlinked base folder", { skip }, () => {
  const sb = makeSandbox("link-restore");
  const victim = path.join(sb.root, "victim");
  mkdirSync(path.join(victim, "pr-1"), { recursive: true });
  writeFileSync(path.join(victim, "pr-1", "pomar.exe"), EXE_BYTES, { mode: 0o755 });
  symlinkSync(victim, sb.testDir);
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.notEqual(r.status, 0);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("links: clean-test refuses a symlinked parent component", { skip }, () => {
  const sb = makeSandbox("link-clean-parent");
  const realParent = path.join(sb.root, "real");
  mkdirSync(path.join(realParent, "pomar-teste"), { recursive: true });
  const linkParent = path.join(sb.root, "linkparent");
  symlinkSync(realParent, linkParent);
  const common = path.join(sb.scriptsDir, "common.sh");
  writeFileSync(common, readFileSync(common, "utf8").replace(`POMAR_LOCAL_DATA="${sb.localData}"`, `POMAR_LOCAL_DATA="${linkParent}"`));
  const { r, rmCalls } = runClean(sb, "y\n");
  assert.notEqual(r.status, 0);
  assert.ok(existsSync(path.join(realParent, "pomar-teste")));
  assert.equal(rmCalls, "");
});

function readdirSyncSorted(dir) {
  return readdirSync(dir).sort();
}

test("links: restore skips an exe inside a symlinked pr folder", { skip }, () => {
  const sb = makeSandbox("link-restore-sub");
  const victim = path.join(sb.root, "victim");
  mkdirSync(victim);
  writeFileSync(path.join(victim, "pomar.exe"), EXE_BYTES, { mode: 0o755 });
  privateTestDir(sb);
  symlinkSync(victim, path.join(sb.testDir, "pr-1"));
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.notEqual(r.status, 0);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("tool path: the Git utility dirs come before the inherited PATH so Windows sort.exe never wins", { skip }, () => {
  const common = readFileSync(path.join(repoRoot, "tools", "win", "common.sh"), "utf8");
  assert.match(common, /^POMAR_TOOL_DIRS="\/usr\/bin:\/mingw64\/bin"$/m);
  assert.match(common, /^PATH="\$POMAR_TOOL_DIRS:\$PATH"$/m);
});

test("tool path: try uses the Git utility sort even when a hostile sort comes first in PATH", { skip }, () => {
  const sb = makeSandbox("toolpath");
  const hostileDir = path.join(sb.root, "system32");
  mkdirSync(hostileDir);
  const marker = path.join(sb.root, "hostile-sort-ran");
  writeFileSync(path.join(hostileDir, "sort"), `#!/bin/sh\ntouch "${marker}"\necho 'The system cannot find the file specified.' >&2\nexit 1\n`);
  chmodSync(path.join(hostileDir, "sort"), 0o755);
  writeGhStub(sb, scenario());
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "try-pr.sh")], {
    encoding: "utf8",
    env: { PATH: `${hostileDir}:${sb.binDir}:${process.env.PATH}`, PR: "7" },
  });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /SHA256 ok/);
  assert.ok(!existsSync(marker));
});

test("tool path: the Git utility dirs are also first for restore and node-tests helpers", { skip }, () => {
  const sb = makeSandbox("toolpath2");
  const hostileDir = path.join(sb.root, "system32");
  mkdirSync(hostileDir);
  const marker = path.join(sb.root, "hostile-ls-ran");
  writeFileSync(path.join(sb.toolDir, "marker-tool"), `#!/bin/sh\necho GIT_UTIL\n`);
  chmodSync(path.join(sb.toolDir, "marker-tool"), 0o755);
  writeFileSync(path.join(hostileDir, "marker-tool"), `#!/bin/sh\ntouch "${marker}"\necho HOSTILE\n`);
  chmodSync(path.join(hostileDir, "marker-tool"), 0o755);
  const probe = path.join(sb.scriptsDir, "probe.sh");
  writeFileSync(probe, '#!/bin/sh\nset -eu\n. "$(dirname "$0")/common.sh"\nmarker-tool\n');
  const r = spawnSync("sh", [probe], { encoding: "utf8", env: { PATH: `${hostileDir}:${process.env.PATH}` } });
  assert.equal(r.stdout.trim(), "GIT_UTIL");
  assert.ok(!existsSync(marker));
});

test("try: saves the verified hash next to the stored exe and rechecks it at the final path", { skip }, () => {
  const sb = makeSandbox("savehash");
  const r = runTry(sb, scenario());
  assert.equal(r.status, 0, r.stderr);
  assert.equal(readFileSync(path.join(sb.testDir, "pr-7", "pomar.exe.sha256"), "utf8").trim(), EXE_HASH);
});

test("try: an exe that changes between the staging hash and the final-path hash is never run", { skip }, () => {
  const sb = makeSandbox("finalrecheck");
  const dir = path.join(sb.root, "hashbin");
  mkdirSync(dir);
  const counter = path.join(sb.root, "hash-calls");
  writeFileSync(
    path.join(dir, "sha256sum"),
    `#!/bin/sh\nn=$(cat "${counter}" 2>/dev/null || echo 0)\nn=$((n+1))\necho $n > "${counter}"\nif [ "$n" -ge 2 ]; then echo "${"0".repeat(64)}  $1"; else /usr/bin/shasum -a 256 "$1"; fi\n`,
  );
  chmodSync(path.join(dir, "sha256sum"), 0o755);
  writeFileSync(path.join(sb.toolDir, "sha256sum"), readFileSync(path.join(dir, "sha256sum")), { mode: 0o755 });
  writeGhStub(sb, scenario());
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "try-pr.sh")], { encoding: "utf8", env: { PATH: `${sb.binDir}:${process.env.PATH}`, PR: "7" } });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /differs from the verified hash/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
  assert.ok(!existsSync(path.join(sb.testDir, "pr-7", "pomar.exe")));
});

function stubOtherOwner(sb) {
  writeFileSync(path.join(sb.toolDir, "id"), "#!/bin/sh\necho 99999\n");
  chmodSync(path.join(sb.toolDir, "id"), 0o755);
  writeFileSync(path.join(sb.toolDir, "stat"), "#!/bin/sh\nexit 1\n");
  chmodSync(path.join(sb.toolDir, "stat"), 0o755);
}

test("owner: every script refuses an existing test folder owned by someone else", { skip }, () => {
  for (const script of ["test-config.sh", "restore.sh", "try-pr.sh"]) {
    const sb = makeSandbox("owner");
    privateTestDir(sb);
    stubOtherOwner(sb);
    writeGhStub(sb, scenario());
    const r = spawnSync("sh", [path.join(sb.scriptsDir, script)], { encoding: "utf8", cwd: sb.root, env: { PATH: `${sb.binDir}:${process.env.PATH}`, PR: "7" } });
    assert.notEqual(r.status, 0, script);
    assert.match(r.stderr, /not owned by the current user/, script);
    assert.deepEqual(readdirSyncSorted(sb.testDir), [], script);
    assert.equal(ghCalls(sb), "", script);
  }
});

test("owner: clean-test refuses a folder owned by someone else and removes nothing", { skip }, () => {
  const sb = makeSandbox("owner-clean");
  mkdirSync(path.join(sb.testDir, "pr-1"), { recursive: true });
  stubOtherOwner(sb);
  const { r, rmCalls } = runClean(sb, "y\n");
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /not owned by the current user/);
  assert.equal(rmCalls, "");
  assert.ok(existsSync(path.join(sb.testDir, "pr-1")));
});

test("owner: a folder owned by the current user is accepted", { skip }, () => {
  const sb = makeSandbox("owner-ok");
  privateTestDir(sb);
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
});

test("location: the test folder is derived from LOCALAPPDATA with forward slashes", { skip }, () => {
  const probe = path.join(mkdtempSync(path.join(tmpdir(), "pomar-probe-")), "probe.sh");
  writeFileSync(probe, `#!/bin/sh\nset -eu\n. "${path.join(repoRoot, "tools", "win", "common.sh")}"\necho "$POMAR_TEST_DIR"\n`);
  const r = spawnSync("sh", [probe], { encoding: "utf8", env: { PATH: process.env.PATH, LOCALAPPDATA: "C:\\Users\\Some One\\AppData\\Local" } });
  assert.equal(r.stdout.trim(), "C:/Users/Some One/AppData/Local/pomar-teste");
});

test("location: without LOCALAPPDATA nothing is created and scripts stop", { skip }, () => {
  const work = mkdtempSync(path.join(tmpdir(), "pomar-nolocal-"));
  for (const script of ["test-config.sh", "restore.sh", "clean-test.sh"]) {
    const r = spawnSync("sh", [path.join(repoRoot, "tools", "win", script)], { encoding: "utf8", cwd: work, input: "y\n", env: { PATH: process.env.PATH } });
    assert.notEqual(r.status, 0, script);
    assert.match(r.stderr, /LOCALAPPDATA is not set/, script);
  }
  assert.deepEqual(readdirSyncSorted(work), []);
  assert.ok(!existsSync("/pomar-teste"));
});

const MAIN_SHA = "c".repeat(40);

function mainRun(overrides = {}) {
  return run({ id: 500, head_sha: MAIN_SHA, head_branch: "main", event: "push", ...overrides });
}

function mainScenario(overrides = {}) {
  return scenario({
    pr: null,
    runs: [mainRun()],
    artifacts: [{ name: `pomar-${MAIN_SHA}.exe`, expired: false }],
    ...overrides,
  });
}

test("try-main: runs the latest green push of main, takes the sha from the run, and never reads a PR", { skip }, () => {
  const sb = makeSandbox("main-happy");
  const r = runTry(sb, mainScenario({ runs: [mainRun({ id: 400, created_at: "2026-01-01T00:00:00Z", head_sha: "d".repeat(40) }), mainRun({ id: 500, created_at: "2026-01-05T00:00:00Z" })] }), { PR: "not-a-number" }, ["main"]);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /SHA256 ok/);
  assert.match(r.stdout, /branch main/);
  assert.match(r.stdout, /FAKE EXE RAN --config .*pomar-teste\/config.json --keep-taskbar/);
  assert.doesNotMatch(ghCalls(sb), /pr view/);
  assert.match(ghCalls(sb), /run download 500 --repo FernandoHaeser\/pomar --name pomar-c{40}\.exe/);
  assert.match(ghCalls(sb), /runs\?branch=main&event=push/);
  assert.equal(readFileSync(path.join(sb.testDir, "pr-main", "pomar.exe.sha256"), "utf8").trim(), EXE_HASH);
});

const mainDecoys = {
  "event": mainRun({ id: 910, event: "pull_request" }),
  "branch": mainRun({ id: 911, head_branch: "feat/x" }),
  "head repository": mainRun({ id: 912, head_repository: { full_name: "someone-else/pomar" } }),
  "workflow name": mainRun({ id: 913, name: "Release" }),
  "conclusion": mainRun({ id: 914, conclusion: "failure" }),
};

for (const [filter, decoy] of Object.entries(mainDecoys)) {
  test(`try-main: a run differing only by ${filter} is never used`, { skip }, () => {
    const sb = makeSandbox(`main-decoy-${decoy.id}`);
    const only = runTry(sb, mainScenario({ runs: [{ ...decoy, created_at: "2026-02-01T00:00:00Z" }] }), {}, ["main"]);
    assert.notEqual(only.status, 0);
    assert.match(only.stderr, /no successful CI run/);
    assert.doesNotMatch(ghCalls(sb), new RegExp(`runs/${decoy.id}/`));
    const sb2 = makeSandbox(`main-decoy2-${decoy.id}`);
    const r = runTry(sb2, mainScenario({ runs: [mainRun({ id: 500, created_at: "2026-01-01T00:00:00Z" }), { ...decoy, created_at: "2026-02-01T00:00:00Z" }] }), {}, ["main"]);
    assert.equal(r.status, 0, r.stderr);
    assert.doesNotMatch(ghCalls(sb2), new RegExp(`runs/${decoy.id}/`));
  });
}

test("try-main: the artifact must be pomar-<run head sha>.exe", { skip }, () => {
  const sb = makeSandbox("main-artifact");
  const r = runTry(sb, mainScenario({ artifacts: [{ name: `pomar-${SHA}.exe`, expired: false }] }), {}, ["main"]);
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /expected pomar-c{40}\.exe/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("try-main: hash mismatch, missing hash and duplicate hash lines stop before running", { skip }, () => {
  for (const log of [`ts SHA256 ${"f".repeat(64)}\n`, "ts nothing\n", `ts SHA256 ${EXE_HASH}\nts SHA256 ${EXE_HASH}\n`]) {
    const sb = makeSandbox("main-hash");
    const r = runTry(sb, mainScenario({ log }), {}, ["main"]);
    assert.notEqual(r.status, 0, log);
    assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
    assert.ok(!existsSync(path.join(sb.testDir, "pr-main", "pomar.exe")));
  }
});

test("try-main: refuses a symlinked pr-main folder", { skip }, () => {
  const sb = makeSandbox("main-link");
  const victim = path.join(sb.root, "victim");
  mkdirSync(victim);
  writeFileSync(path.join(victim, "keep.txt"), "keep");
  privateTestDir(sb);
  symlinkSync(victim, path.join(sb.testDir, "pr-main"));
  const r = runTry(sb, mainScenario(), {}, ["main"]);
  assert.notEqual(r.status, 0);
  assert.ok(existsSync(path.join(victim, "keep.txt")));
});

test("try-main: restore can use the verified main download", { skip }, () => {
  const sb = makeSandbox("main-restore");
  assert.equal(runTry(sb, mainScenario(), {}, ["main"]).status, 0);
  const r = runRestore(sb);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /pr-main\/pomar.exe/);
});

test("try: PR validation stays and an unknown mode is rejected", { skip }, () => {
  const sb = makeSandbox("mode");
  const bad = runTry(sb, scenario(), { PR: "x" }, []);
  assert.notEqual(bad.status, 0);
  assert.match(bad.stderr, /usage: make try PR=<number>/);
  const unknown = runTry(sb, scenario(), {}, ["nightly"]);
  assert.notEqual(unknown.status, 0);
  assert.match(unknown.stderr, /usage: try-pr.sh/);
  assert.equal(ghCalls(sb), "");
});

function modeOf(file) {
  return statSync(file).mode & 0o777;
}

test("private folder: a script-created test folder is mode 0700", { skip }, () => {
  const sb = makeSandbox("mode-create");
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
  assert.equal(modeOf(sb.testDir), 0o700);
});

test("private folder: an owned but group or world accessible folder is refused by every entry point", { skip }, () => {
  for (const mode of [0o777, 0o770, 0o750, 0o755, 0o707]) {
    for (const script of ["test-config.sh", "restore.sh", "try-pr.sh"]) {
      const sb = makeSandbox("mode-open");
      privateTestDir(sb);
      chmodSync(sb.testDir, mode);
      writeGhStub(sb, scenario());
      const r = spawnSync("sh", [path.join(sb.scriptsDir, script), ...(script === "try-pr.sh" ? ["main"] : [])], {
        encoding: "utf8",
        cwd: sb.root,
        env: { PATH: `${sb.binDir}:${process.env.PATH}`, PR: "7" },
      });
      assert.notEqual(r.status, 0, `${script} ${mode.toString(8)}`);
      assert.match(r.stderr, /must be private/, `${script} ${mode.toString(8)}`);
      assert.equal(ghCalls(sb), "", script);
    }
  }
});

test("private folder: mode 0700 is accepted", { skip }, () => {
  const sb = makeSandbox("mode-ok");
  privateTestDir(sb);
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
});

function installIcaclsStub(sb, aclOutput) {
  const calls = path.join(sb.root, "icacls.calls");
  writeFileSync(path.join(sb.toolDir, "whoami"), "#!/bin/sh\necho 'DESKTOP\\me'\n");
  chmodSync(path.join(sb.toolDir, "whoami"), 0o755);
  const outputFile = path.join(sb.root, "icacls.out");
  writeFileSync(outputFile, aclOutput);
  writeFileSync(path.join(sb.toolDir, "icacls"), `#!/bin/sh\necho "$*" >> "${calls}"\ncase "$*" in *"/inheritance:r"*) exit 0;; esac\ncat "${outputFile}"\n`);
  chmodSync(path.join(sb.toolDir, "icacls"), 0o755);
  return calls;
}

const goodAcl = (dir) => `${dir} DESKTOP\\me:(OI)(CI)(F)\n${" ".repeat(dir.length)} NT AUTHORITY\\SYSTEM:(OI)(CI)(F)\n${" ".repeat(dir.length)} BUILTIN\\Administrators:(OI)(CI)(F)\n\nSuccessfully processed 1 files; Failed processing 0 files\n`;

test("windows ACL: creation removes inheritance and grants only the user, SYSTEM and Administrators", { skip }, () => {
  const sb = makeSandbox("acl-create");
  const calls = installIcaclsStub(sb, goodAcl(sb.testDir));
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
  const log = readFileSync(calls, "utf8");
  assert.match(log, /\/inheritance:r \/grant:r DESKTOP\\me:\(OI\)\(CI\)F \*S-1-5-18:\(OI\)\(CI\)F \*S-1-5-32-544:\(OI\)\(CI\)F/);
  assert.doesNotMatch(log, /Everyone|Users|Authenticated/);
});

test("windows ACL: a correct ACL is accepted before try, try-main and restore", { skip }, () => {
  for (const args of [[], ["main"]]) {
    const sb = makeSandbox("acl-good");
    privateTestDir(sb);
    installIcaclsStub(sb, goodAcl(sb.testDir));
    const r = runTry(sb, args.length ? mainScenario() : scenario(), {}, args);
    assert.equal(r.status, 0, r.stderr);
  }
});

test("windows ACL: any other principal on the folder is refused before try, try-main, restore and test-config", { skip }, () => {
  for (const extra of ["BUILTIN\\Users:(OI)(CI)(M)", "Everyone:(OI)(CI)(R)", "DESKTOP\\other:(OI)(CI)(F)", "NT AUTHORITY\\Authenticated Users:(I)(OI)(CI)(M)"]) {
    for (const script of ["test-config.sh", "restore.sh", "try-pr.sh", "try-main"]) {
      const sb = makeSandbox("acl-bad");
      privateTestDir(sb);
      installIcaclsStub(sb, `${goodAcl(sb.testDir)}${" ".repeat(10)} ${extra}\n`);
      writeGhStub(sb, scenario());
      const isMain = script === "try-main";
      const r = spawnSync("sh", [path.join(sb.scriptsDir, isMain ? "try-pr.sh" : script), ...(isMain ? ["main"] : [])], {
        encoding: "utf8",
        cwd: sb.root,
        env: { PATH: `${sb.binDir}:${process.env.PATH}`, PR: "7" },
      });
      assert.notEqual(r.status, 0, `${script} ${extra}`);
      assert.match(r.stderr, /grants access to/, `${script} ${extra}`);
      assert.equal(ghCalls(sb), "", script);
    }
  }
});

test("windows ACL: the user name comes from the Windows whoami, not the Git one, ignoring case", { skip }, () => {
  const sb = makeSandbox("acl-system-whoami");
  const calls = installIcaclsStub(sb, goodAcl(sb.testDir));
  const systemDir = path.join(sb.root, "System 32");
  mkdirSync(systemDir);
  writeFileSync(path.join(systemDir, "whoami.exe"), "#!/bin/sh\nprintf '%s\\r\\n' 'desktop\\me'\n", { mode: 0o755 });
  writeFileSync(path.join(sb.toolDir, "whoami"), "#!/bin/sh\necho me\n", { mode: 0o755 });
  writeFileSync(path.join(sb.toolDir, "cygpath"), `#!/bin/sh\ncase "$1" in -S) echo "${systemDir}";; -w) echo "$2";; esac\n`, { mode: 0o755 });
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
  assert.equal(r.status, 0, r.stderr);
  assert.match(readFileSync(calls, "utf8"), /\/grant:r desktop\\me:\(OI\)\(CI\)F/);
});

test("restore: re-verifies the hash of the selected exe right before exec", { skip }, () => {
  const sb = makeSandbox("restore-lasthash");
  installDownload(sb, 3);
  const counter = path.join(sb.root, "hash-calls");
  writeFileSync(
    path.join(sb.toolDir, "sha256sum"),
    `#!/bin/sh\nn=$(cat "${counter}" 2>/dev/null || echo 0)\nn=$((n+1))\necho $n > "${counter}"\nif [ "$n" -ge 2 ]; then echo "${"0".repeat(64)}  $1"; else /usr/bin/shasum -a 256 "$1"; fi\n`,
    { mode: 0o755 },
  );
  const r = runRestore(sb);
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /changed after it was selected/);
  assert.doesNotMatch(r.stdout, /FAKE EXE RAN/);
});

test("restore: a local build not owned by the current user is skipped in favor of a verified download", { skip }, () => {
  const sb = makeSandbox("restore-foreign-local");
  installDownload(sb, 3);
  const work = path.join(sb.root, "repo");
  mkdirSync(path.join(work, "target", "release"), { recursive: true });
  writeFileSync(path.join(work, "target", "release", "pomar.exe"), '#!/bin/sh\necho LOCAL BUILD "$@"\n', { mode: 0o755 });
  writeFileSync(path.join(sb.toolDir, "stat"), '#!/bin/sh\ncase "$*" in *target/release*) echo 99999;; *) exit 1;; esac\n', { mode: 0o755 });
  const r = runRestore(sb, work);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stderr, /not owned by the current user/);
  assert.match(r.stdout, /FAKE EXE RAN --restore-taskbar/);
  assert.doesNotMatch(r.stdout, /LOCAL BUILD/);
});

test("restore: an owned local build runs without a hash check", { skip }, () => {
  const sb = makeSandbox("restore-owned-local");
  privateTestDir(sb);
  const work = path.join(sb.root, "repo");
  mkdirSync(path.join(work, "target", "release"), { recursive: true });
  writeFileSync(path.join(work, "target", "release", "pomar.exe"), '#!/bin/sh\necho LOCAL BUILD "$@"\n', { mode: 0o755 });
  const r = runRestore(sb, work);
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /local build, no hash check/);
  assert.match(r.stdout, /LOCAL BUILD --restore-taskbar/);
});

test("windows ACL: principals are compared exactly, so look-alike names are refused", { skip }, () => {
  for (const extra of ["xBUILTIN\\Administrators:(OI)(CI)(F)", "NT AUTHORITY\\SYSTEM2:(OI)(CI)(F)", "DESKTOP\\me2:(OI)(CI)(F)", "evil DESKTOP\\me:(OI)(CI)(F)", "DESKTOP\\me :(OI)(CI)(F)"]) {
    const sb = makeSandbox("acl-lookalike");
    privateTestDir(sb);
    installIcaclsStub(sb, `${goodAcl(sb.testDir)}${" ".repeat(10)} ${extra}\n`);
    const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
    assert.notEqual(r.status, 0, extra);
    assert.match(r.stderr, /grants access to/, extra);
  }
});

test("windows ACL: an ACL with no entries, or without the current user, is refused", { skip }, () => {
  for (const acl of ["Successfully processed 1 files; Failed processing 0 files\n", "", (dir) => `${dir} NT AUTHORITY\\SYSTEM:(OI)(CI)(F)\n BUILTIN\\Administrators:(OI)(CI)(F)\n`]) {
    const sb = makeSandbox("acl-empty");
    privateTestDir(sb);
    installIcaclsStub(sb, typeof acl === "function" ? acl(sb.testDir) : acl);
    const r = spawnSync("sh", [path.join(sb.scriptsDir, "test-config.sh")], { encoding: "utf8" });
    assert.notEqual(r.status, 0);
    assert.match(r.stderr, /could not confirm/);
  }
});
