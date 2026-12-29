import { test } from "node:test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, linkSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const script = path.join(repoRoot, "tools", "media", "optimize.sh");
const skip = process.platform === "win32" ? "POSIX shell script, exercised on Mac and Linux" : false;
const original = "ORIGINAL-CONTENT-0123456789";

const gifsicleShim = `#!/bin/sh
out=""
prev=""
for a in "$@"; do
  [ "$prev" = "-o" ] && out="$a"
  prev="$a"
done
[ -n "\${SHIM_LOG:-}" ] && printf '%s\\n' "$out" >> "$SHIM_LOG"
case "\${SHIM_MODE:-shrink}" in
  fail) exit 1 ;;
  empty) : > "$out" ;;
  grow) printf 'THIS-OUTPUT-IS-LONGER-THAN-THE-ORIGINAL-FILE-CONTENT' > "$out" ;;
  *) printf 'tiny' > "$out" ;;
esac
`;

const oxipngShim = gifsicleShim.replace('[ "$prev" = "-o" ]', '[ "$prev" = "--out" ]');

function makeSandbox({ withGifsicle = true, withOxipng = true } = {}) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), "pomar-optimize-")));
  const repo = path.join(root, "repo");
  const binDir = path.join(root, "bin");
  mkdirSync(path.join(repo, "docs", "img"), { recursive: true });
  mkdirSync(binDir);
  for (const tool of ["bash", "find", "wc", "tr", "mktemp", "mv", "dirname", "basename", "chmod", "rm", "sh"]) {
    const found = spawnSync("sh", ["-c", `command -v ${tool}`], { encoding: "utf8" }).stdout.trim();
    symlinkSync(found, path.join(binDir, tool));
  }
  if (withGifsicle) {
    writeFileSync(path.join(binDir, "gifsicle"), gifsicleShim);
    chmodSync(path.join(binDir, "gifsicle"), 0o755);
  }
  if (withOxipng) {
    writeFileSync(path.join(binDir, "oxipng"), oxipngShim);
    chmodSync(path.join(binDir, "oxipng"), 0o755);
  }
  return { root, repo, binDir, img: path.join(repo, "docs", "img") };
}

function run(sandbox, args, { mode = "shrink", cwd = sandbox.root, log = "" } = {}) {
  return spawnSync(path.join(sandbox.binDir, "bash"), [script, ...args], {
    cwd,
    encoding: "utf8",
    env: { PATH: sandbox.binDir, POMAR_MEDIA_REPO_ROOT: sandbox.repo, SHIM_MODE: mode, SHIM_LOG: log },
  });
}

function put(file, content = original) {
  writeFileSync(file, content);
  return file;
}

function read(file) {
  return readFileSync(file, "utf8");
}

test("shrinks only the given file and leaves siblings alone", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "a.png"));
  const sibling = put(path.join(s.img, "b.png"));
  const result = run(s, [target]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(target), "tiny");
  assert.equal(read(sibling), original);
  assert.deepEqual(readdirSync(s.img).sort(), ["a.png", "b.png"]);
});

test("optimizes gif and png in a folder, case-insensitive extensions", { skip }, () => {
  const s = makeSandbox();
  const gif = put(path.join(s.img, "x.GIF"));
  const png = put(path.join(s.img, "y.png"));
  const txt = put(path.join(s.img, "notes.txt"));
  const result = run(s, [s.img]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(gif), "tiny");
  assert.equal(read(png), "tiny");
  assert.equal(read(txt), original);
});

test("a filename with a newline never leaks into another file", { skip }, () => {
  const s = makeSandbox();
  const victim = put(path.join(s.root, "victim.png"));
  const odd = put(path.join(s.img, "prefix\nvictim.png"));
  const explicit = run(s, [odd]);
  assert.equal(explicit.status, 0, explicit.stderr);
  assert.equal(read(odd), "tiny");
  assert.equal(read(victim), original);
  put(odd);
  const scanned = run(s, [s.img]);
  assert.equal(scanned.status, 0, scanned.stderr);
  assert.equal(read(odd), "tiny");
  assert.equal(read(victim), original);
});

test("a file with another hard link is refused and the link stays untouched", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "a.png"));
  const other = path.join(s.root, "not-given.png");
  linkSync(target, other);
  const result = run(s, [target]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /hard link/);
  assert.equal(read(target), original);
  assert.equal(read(other), original);
});

test("a symlink argument is refused and its target stays untouched", { skip }, () => {
  const s = makeSandbox();
  const real = put(path.join(s.img, "real.png"));
  const link = path.join(s.img, "link.png");
  symlinkSync(real, link);
  const result = run(s, [link]);
  assert.equal(result.status, 2);
  assert.match(result.stderr, /symbolic link/);
  assert.equal(read(real), original);
});

test("symlinks inside a scanned folder are skipped", { skip }, () => {
  const s = makeSandbox();
  const outside = put(path.join(s.root, "outside.png"));
  symlinkSync(outside, path.join(s.img, "link.png"));
  const inside = put(path.join(s.img, "in.png"));
  const result = run(s, [s.img]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(outside), original);
  assert.equal(read(inside), "tiny");
});

test("paths outside docs/img and docs/media are refused, including via dotdot and a linked folder", { skip }, () => {
  const s = makeSandbox();
  const stray = put(path.join(s.repo, "stray.png"));
  assert.equal(run(s, [stray]).status, 2);
  assert.equal(run(s, [path.join(s.img, "..", "..", "stray.png")]).status, 2);
  const elsewhere = path.join(s.root, "elsewhere");
  mkdirSync(elsewhere);
  const outside = put(path.join(elsewhere, "o.png"));
  symlinkSync(elsewhere, path.join(s.img, "linked"));
  assert.equal(run(s, [path.join(s.img, "linked", "o.png")]).status, 2);
  assert.equal(run(s, [path.join(s.img, "linked")]).status, 2);
  assert.equal(read(stray), original);
  assert.equal(read(outside), original);
});

test("docs/media is an allowed folder", { skip }, () => {
  const s = makeSandbox();
  mkdirSync(path.join(s.repo, "docs", "media"));
  const file = put(path.join(s.repo, "docs", "media", "m.gif"));
  const result = run(s, [file]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(file), "tiny");
});

test("missing optimizer exits 3 and touches nothing", { skip }, () => {
  const s = makeSandbox({ withGifsicle: false, withOxipng: false });
  const png = put(path.join(s.img, "a.png"));
  const gif = put(path.join(s.img, "b.gif"));
  const result = run(s, [s.img]);
  assert.equal(result.status, 3);
  assert.match(result.stderr, /gifsicle not installed/);
  assert.match(result.stderr, /oxipng not installed/);
  assert.equal(read(png), original);
  assert.equal(read(gif), original);
});

test("only the tool needed by the given files is required", { skip }, () => {
  const s = makeSandbox({ withGifsicle: false });
  const png = put(path.join(s.img, "a.png"));
  assert.equal(run(s, [png]).status, 0);
  assert.equal(read(png), "tiny");
  const gif = put(path.join(s.img, "b.gif"));
  assert.equal(run(s, [gif]).status, 3);
  assert.equal(read(gif), original);
});

test("missing tool also fails a dry run", { skip }, () => {
  const s = makeSandbox({ withOxipng: false });
  put(path.join(s.img, "a.png"));
  assert.equal(run(s, ["--dry-run"]).status, 3);
});

test("optimizer failure exits 1, keeps the original and leaves no temp file", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "a.png"));
  const result = run(s, [target], { mode: "fail" });
  assert.equal(result.status, 1);
  assert.equal(read(target), original);
  assert.deepEqual(readdirSync(s.img), ["a.png"]);
});

test("an empty optimizer output never replaces the original", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "a.gif"));
  const result = run(s, [target], { mode: "empty" });
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /kept:/);
  assert.equal(read(target), original);
  assert.deepEqual(readdirSync(s.img), ["a.gif"]);
});

test("a larger optimizer output is discarded", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "a.png"));
  const result = run(s, [target], { mode: "grow" });
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(target), original);
  assert.deepEqual(readdirSync(s.img), ["a.png"]);
});

test("dry run changes nothing", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "a.png"));
  const result = run(s, ["--dry-run", target]);
  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /would optimize/);
  assert.equal(read(target), original);
});

test("unsupported type, missing path and empty folder fail with exit 2", { skip }, () => {
  const s = makeSandbox();
  const txt = put(path.join(s.img, "a.txt"));
  assert.equal(run(s, [txt]).status, 2);
  assert.equal(run(s, [path.join(s.img, "nope.png")]).status, 2);
  assert.equal(run(s, [s.img]).status, 2);
  assert.equal(read(txt), original);
  assert.equal(existsSync(path.join(s.img, "nope.png")), false);
});

test("a file name starting with a dash is handled as a path", { skip }, () => {
  const s = makeSandbox();
  const target = put(path.join(s.img, "-dash.png"));
  const result = run(s, [target]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(target), "tiny");
});

test("a directory whose name ends in a newline never selects its sibling without the newline", { skip }, () => {
  const s = makeSandbox();
  const plain = path.join(s.img, "dir");
  const odd = path.join(s.img, "dir\n");
  mkdirSync(plain);
  mkdirSync(odd);
  const plainFile = put(path.join(plain, "a.png"));
  const oddFile = put(path.join(odd, "a.png"));
  const result = run(s, [odd]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(plainFile), original);
  assert.equal(read(oddFile), "tiny");
  assert.deepEqual(readdirSync(odd), ["a.png"]);
  assert.deepEqual(readdirSync(plain), ["a.png"]);
});

test("a file inside a newline-terminated directory is addressed by its exact parent", { skip }, () => {
  const s = makeSandbox();
  const plain = path.join(s.img, "dir");
  const odd = path.join(s.img, "dir\n");
  mkdirSync(plain);
  mkdirSync(odd);
  const plainFile = put(path.join(plain, "a.png"));
  const oddFile = put(path.join(odd, "a.png"));
  const result = run(s, [oddFile]);
  assert.equal(result.status, 0, result.stderr);
  assert.equal(read(plainFile), original);
  assert.equal(read(oddFile), "tiny");
});

test("temp files never leave docs/img when a newline-terminated folder has a symlinked sibling", { skip }, () => {
  const s = makeSandbox();
  const outside = path.join(s.root, "outside");
  mkdirSync(outside);
  symlinkSync(outside, path.join(s.img, "dir"));
  const odd = path.join(s.img, "dir\n");
  mkdirSync(odd);
  const oddFile = put(path.join(odd, "a.png"));
  const log = path.join(s.root, "shim.log");
  writeFileSync(log, "");
  for (const args of [[s.img], [oddFile], [odd]]) {
    put(oddFile);
    const result = run(s, args, { log });
    assert.equal(result.status, 0, result.stderr);
    assert.equal(read(oddFile), "tiny");
    assert.deepEqual(readdirSync(outside), []);
  }
  const logged = readFileSync(log, "utf8");
  assert.ok(logged.includes(`${odd}/.optimize.`));
  assert.ok(!logged.includes(`${s.img}/dir/.optimize.`));
  assert.ok(!logged.includes(outside));
});
