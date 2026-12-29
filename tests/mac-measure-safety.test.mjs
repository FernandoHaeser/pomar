import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = path.join(path.dirname(fileURLToPath(import.meta.url)), "..", "tools", "mac", "measure-magnification.sh");
const skip = process.platform === "win32" ? "bash signal handling is not available on Windows runners" : false;

const DEFAULTS_STUB = `#!/bin/bash
store="$STUB_DIR/store"
log="$STUB_DIR/log"
cmd="$1"; shift
domain="$1"; shift
key="$1"; shift
case "$cmd" in
  read)
    if [ "$key" = "$STUB_FAIL_KEY" ]; then echo "simulated failure" >&2; exit 2; fi
    if [ -f "$store/$key" ]; then sed -n 2p "$store/$key"; exit 0; fi
    echo "The domain/default pair of ($domain, $key) does not exist" >&2; exit 1 ;;
  read-type)
    echo "Type is $(sed -n 1p "$store/$key")" ;;
  write)
    echo "write $key $*" >> "$log"
    type="$1"; value="$2"
    case "$type" in -int) kind=integer; stored="$value" ;; -bool) kind=boolean; if [ "$value" = "true" ]; then stored=1; else stored=0; fi ;; esac
    printf '%s\\n%s\\n' "$kind" "$stored" > "$store/$key" ;;
  delete)
    echo "delete $key" >> "$log"
    rm -f "$store/$key" ;;
esac
`;

function setup(initial, sweepBehavior) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "pomar-measure-test-"));
  const bin = path.join(dir, "bin");
  fs.mkdirSync(bin);
  fs.mkdirSync(path.join(dir, "store"));
  fs.writeFileSync(path.join(bin, "defaults"), DEFAULTS_STUB, { mode: 0o755 });
  fs.writeFileSync(path.join(bin, "killall"), '#!/bin/bash\necho "killall $*" >> "$STUB_DIR/log"\n', { mode: 0o755 });
  fs.writeFileSync(path.join(bin, "swiftc"), `#!/bin/bash
while [ "$#" -gt 0 ]; do if [ "$1" = "-o" ]; then out="$2"; fi; shift; done
cat > "$out" <<'INNER'
#!/bin/bash
if [ "$1" = "rest" ]; then echo "[]"; exit 0; fi
touch "$STUB_DIR/sweep-started"
${sweepBehavior}
INNER
chmod +x "$out"
`, { mode: 0o755 });
  fs.writeFileSync(path.join(bin, "sleep"), '#!/bin/bash\n/bin/sleep "${1%%.*}" 2>/dev/null || true\n', { mode: 0o755 });
  for (const [key, [kind, value]] of Object.entries(initial)) {
    fs.writeFileSync(path.join(dir, "store", key), `${kind}\n${value}\n`);
  }
  fs.writeFileSync(path.join(dir, "log"), "");
  const env = { ...process.env, PATH: `${bin}:${process.env.PATH}`, STUB_DIR: dir, STUB_FAIL_KEY: "" };
  delete env.CI;
  return { dir, env, output: path.join(dir, "out.json") };
}

function readStore(dir) {
  const store = path.join(dir, "store");
  const result = {};
  for (const key of fs.readdirSync(store)) result[key] = fs.readFileSync(path.join(store, key), "utf8");
  return result;
}

function readLog(dir) {
  return fs.readFileSync(path.join(dir, "log"), "utf8").split("\n").filter(Boolean);
}

test("absent keys are deleted again after a normal run", { skip }, () => {
  const { dir, env, output } = setup({}, "exit 0");
  try {
    const result = spawnSync("bash", [script, "90", output], { env, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(readStore(dir), {});
    const log = readLog(dir);
    assert.ok(log.some((l) => l.startsWith("write largesize -int 90")));
    assert.ok(log.some((l) => l === "delete largesize"));
    assert.ok(log.some((l) => l === "delete magnification"));
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("present values come back with the same type and value", { skip }, () => {
  const { dir, env, output } = setup({ largesize: ["integer", "64"], magnification: ["boolean", "0"] }, "exit 0");
  try {
    const before = readStore(dir);
    const result = spawnSync("bash", [script, "128", output], { env, encoding: "utf8" });
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(readStore(dir), before);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("a failed sweep still restores the original snapshot and keeps the failure status", { skip }, () => {
  const { dir, env, output } = setup({ largesize: ["integer", "64"] }, "exit 7");
  try {
    const before = readStore(dir);
    const result = spawnSync("bash", [script, "90", output], { env, encoding: "utf8" });
    assert.equal(result.status, 7);
    assert.deepEqual(readStore(dir), before);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("an unreadable preference aborts before any write", { skip }, () => {
  const { dir, env, output } = setup({ largesize: ["integer", "64"] }, "exit 0");
  try {
    const before = readStore(dir);
    const result = spawnSync("bash", [script, "90", output], { env: { ...env, STUB_FAIL_KEY: "magnification" }, encoding: "utf8" });
    assert.notEqual(result.status, 0);
    assert.deepEqual(readLog(dir), []);
    assert.deepEqual(readStore(dir), before);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

test("the script refuses to run in CI", { skip }, () => {
  const { dir, env, output } = setup({}, "exit 0");
  try {
    const result = spawnSync("bash", [script, "90", output], { env: { ...env, CI: "true" }, encoding: "utf8" });
    assert.equal(result.status, 2);
    assert.deepEqual(readLog(dir), []);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});

for (const [signal, code] of [["SIGTERM", 143], ["SIGINT", 130]]) {
  test(`${signal} during the sweep restores once and terminates`, { skip }, async () => {
    const { dir, env, output } = setup({ largesize: ["integer", "64"], magnification: ["boolean", "1"] }, "sleep 30");
    try {
      const before = readStore(dir);
      const child = spawn("bash", [script, "90", output], { env, stdio: "ignore" });
      const exited = new Promise((resolve) => child.on("exit", (status, sig) => resolve({ status, sig })));
      const started = path.join(dir, "sweep-started");
      const deadline = Date.now() + 10000;
      while (!fs.existsSync(started) && Date.now() < deadline) await new Promise((r) => setTimeout(r, 50));
      assert.ok(fs.existsSync(started), "sweep never started");
      const begin = Date.now();
      child.kill(signal);
      const result = await Promise.race([exited, new Promise((r) => setTimeout(() => r({ hung: true }), 8000))]);
      assert.ok(!result.hung, "script did not terminate");
      assert.ok(Date.now() - begin < 6000);
      assert.equal(result.status, code);
      assert.deepEqual(readStore(dir), before);
      const log = readLog(dir);
      assert.equal(log.filter((l) => l === "killall Dock").length, 2);
      assert.equal(log.filter((l) => l.startsWith("write largesize -int 64")).length, 1);
      assert.equal(log.filter((l) => l.startsWith("write magnification -bool true")).length, 2);
    } finally {
      fs.rmSync(dir, { recursive: true, force: true });
    }
  });
}
