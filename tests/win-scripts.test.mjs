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
  writeFileSync(path.join(scriptsDir, "common.sh"), common);
  return { root, scriptsDir, testDir, binDir };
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
