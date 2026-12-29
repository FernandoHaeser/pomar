import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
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

function makeSandbox(name) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), `pomar-win-${name}-`)));
  const scriptsDir = path.join(root, "scripts dir");
  const testDir = path.join(root, "pomar teste");
  const binDir = path.join(root, "bin");
  mkdirSync(scriptsDir);
  mkdirSync(binDir);
  cpSync(path.join(repoRoot, "tools", "win"), scriptsDir, { recursive: true });
  const common = readFileSync(path.join(scriptsDir, "common.sh"), "utf8").replace('POMAR_TEST_DIR="C:/pomar-teste"', `POMAR_TEST_DIR="${testDir}"`);
  assert.notEqual(common, readFileSync(path.join(repoRoot, "tools", "win", "common.sh"), "utf8"));
  const toolDir = path.join(root, "git utils");
  mkdirSync(toolDir);
  writeFileSync(path.join(toolDir, "sort"), '#!/bin/sh\nexec /usr/bin/sort "$@"\n');
  chmodSync(path.join(toolDir, "sort"), 0o755);
  writeFileSync(path.join(scriptsDir, "common.sh"), common.replace('POMAR_TOOL_DIRS="/usr/bin:/mingw64/bin"', `POMAR_TOOL_DIRS="${toolDir}"`));
  return { root, scriptsDir, testDir, binDir, toolDir };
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

function runTry(sandbox, scenarioData, env = {}) {
  writeGhStub(sandbox, scenarioData);
  return spawnSync("sh", [path.join(sandbox.scriptsDir, "try-pr.sh")], {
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
  assert.match(r.stdout, /FAKE EXE RAN --config .*pomar teste\/config.json --keep-taskbar/);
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
    mkdirSync(sb.testDir, { recursive: true });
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
  mkdirSync(sb.testDir);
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

test("clean-test: the shipped constant is exactly C:/pomar-teste", { skip }, () => {
  const common = readFileSync(path.join(repoRoot, "tools", "win", "common.sh"), "utf8");
  assert.match(common, /^POMAR_TEST_DIR="C:\/pomar-teste"$/m);
  assert.match(common, /^POMAR_REPO="FernandoHaeser\/pomar"$/m);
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

test("restore: picks the newest exe and passes --restore-taskbar", { skip }, () => {
  const sb = makeSandbox("restore");
  const exe = path.join(sb.testDir, "pr-3");
  mkdirSync(exe, { recursive: true });
  writeFileSync(path.join(exe, "pomar.exe"), EXE_BYTES, { mode: 0o755 });
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.equal(r.status, 0, r.stderr);
  assert.match(r.stdout, /FAKE EXE RAN --restore-taskbar/);
  assert.match(r.stdout, /pomar teste\/pr-3\/pomar.exe/);
});

test("restore: clear error when no exe exists", { skip }, () => {
  const sb = makeSandbox("restore-none");
  const r = spawnSync("sh", [path.join(sb.scriptsDir, "restore.sh")], { encoding: "utf8", cwd: sb.root });
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /no pomar.exe found/);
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
  mkdirSync(path.join(realParent, "pomar teste", "pr-7"), { recursive: true });
  writeFileSync(path.join(realParent, "pomar teste", "pr-7", "keep.txt"), "keep");
  const linkParent = path.join(sb.root, "linkparent");
  symlinkSync(realParent, linkParent);
  const common = path.join(sb.scriptsDir, "common.sh");
  writeFileSync(common, readFileSync(common, "utf8").replace(`POMAR_TEST_DIR="${sb.testDir}"`, `POMAR_TEST_DIR="${linkParent}/pomar teste"`));
  const r = runTry(sb, scenario());
  assert.notEqual(r.status, 0);
  assert.match(r.stderr, /symbolic link/);
  assert.ok(existsSync(path.join(realParent, "pomar teste", "pr-7", "keep.txt")));
});

test("links: try refuses a symlinked pr folder and a symlinked scratch folder", { skip }, () => {
  for (const sub of ["pr-7", ".try-tmp"]) {
    const sb = makeSandbox("link-sub");
    const victim = path.join(sb.root, "victim");
    mkdirSync(victim);
    writeFileSync(path.join(victim, "keep.txt"), "keep");
    mkdirSync(sb.testDir);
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
  mkdirSync(path.join(realParent, "pomar teste"), { recursive: true });
  const linkParent = path.join(sb.root, "linkparent");
  symlinkSync(realParent, linkParent);
  const common = path.join(sb.scriptsDir, "common.sh");
  writeFileSync(common, readFileSync(common, "utf8").replace(`POMAR_TEST_DIR="${sb.testDir}"`, `POMAR_TEST_DIR="${linkParent}/pomar teste"`));
  const { r, rmCalls } = runClean(sb, "y\n");
  assert.notEqual(r.status, 0);
  assert.ok(existsSync(path.join(realParent, "pomar teste")));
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
  mkdirSync(sb.testDir);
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
