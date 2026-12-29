import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  ExportError,
  MAX_APPS,
  buildApps,
  buildDock,
  buildTheme,
  classifyRun,
  cleanLabel,
  collect,
  parseArgs,
  parseRaw,
  run,
  serializeTheme,
  slugify,
  validateWithCore,
  writeBundle,
} from '../tools/mac/export-theme.mjs';
import { parseStrictJson, validateSchema } from './support/theme-validation.mjs';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const fixtureRoot = join(root, 'tests', 'fixtures', 'theme-export');
const scriptPath = join(root, 'tools', 'mac', 'export-theme.mjs');
const schema = JSON.parse(readFileSync(join(root, 'docs', 'theme-bundle.schema.json'), 'utf8'));
const input = JSON.parse(readFileSync(join(fixtureRoot, 'input.json'), 'utf8'));

function schemaErrors(theme) {
  const errors = [];
  validateSchema(schema, theme, '$', errors);
  return errors;
}

function withTempDir(run) {
  const directory = mkdtempSync(join(tmpdir(), 'pomar-export-test-'));
  try {
    return run(directory);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

function fileTile(bundleIdentifier, label) {
  return { 'tile-type': 'file-tile', 'tile-data': { 'bundle-identifier': bundleIdentifier, 'file-label': label } };
}

test('fixture export matches the committed bundle byte for byte and validates against the schema', () => {
  const { theme } = buildTheme({ name: 'Fixture Dock', prefs: input.prefs, persistentApps: input.persistentApps });
  const expectedText = readFileSync(join(fixtureRoot, 'expected', 'theme.json'), 'utf8');
  assert.equal(serializeTheme(theme), expectedText);
  assert.deepEqual(schemaErrors(parseStrictJson(expectedText)), []);
  assert.deepEqual(readdirSync(join(fixtureRoot, 'expected')), ['theme.json']);
});

test('dock mapping covers every exported key and clamps to the bundle ranges', () => {
  assert.deepEqual(buildDock({}).dock, {});
  assert.deepEqual(
    buildDock({
      tilesize: 16,
      largesize: 128,
      magnification: true,
      orientation: 'bottom',
      autohide: false,
      'autohide-delay': 9,
      'show-process-indicators': true,
    }).dock,
    {
      icon_size: 24,
      magnify: true,
      max_scale: 2.5,
      position: 'bottom',
      auto_hide: false,
      auto_hide_delay_ms: 2000,
      show_indicators: true,
    },
  );
  assert.equal(buildDock({ tilesize: 500 }).dock.icon_size, 128);
  assert.equal(buildDock({ tilesize: 64, largesize: 32, magnification: true }).dock.max_scale, 1);
  assert.equal(buildDock({ largesize: 128, magnification: true }).dock.max_scale, 2);
  assert.equal('max_scale' in buildDock({ largesize: 128, magnification: false }).dock, false);
  assert.equal('max_scale' in buildDock({ largesize: 128 }).dock, false);
  assert.equal(buildDock({ autohide: 1 }).dock.auto_hide, true);
  assert.equal('auto_hide' in buildDock({ autohide: 'yes' }).dock, false);
  const odd = buildDock({ orientation: 'top' });
  assert.equal('position' in odd.dock, false);
  assert.equal(odd.notes.length, 1);
});

test('apps keep only label and bundle identifier and report what they skip', () => {
  const { apps, skipped } = buildApps(input.persistentApps);
  assert.deepEqual(
    apps.map((app) => [app.order, app.source_id, app.label]),
    [
      [0, 'com.apple.finder', 'Finder'],
      [1, 'com.apple.Safari', 'Safari'],
      [2, 'md.obsidian', 'Obsidian'],
      [3, 'com.apple.Terminal', 'Terminal'],
    ],
  );
  assert.deepEqual(skipped.map((entry) => entry.reason), ['no_valid_bundle_identifier', 'duplicate_source_id']);
  for (const app of apps) assert.deepEqual(Object.keys(app).sort(), ['label', 'order', 'source_id']);
});

test('finder is not duplicated and can be switched off', () => {
  const withFinder = buildApps([fileTile('com.apple.finder', 'Finder'), fileTile('md.obsidian', 'Obsidian')]);
  assert.deepEqual(withFinder.apps.map((app) => app.source_id), ['com.apple.finder', 'md.obsidian']);
  assert.equal(withFinder.skipped.length, 1);
  const without = buildApps([fileTile('md.obsidian', 'Obsidian')], { includeFinder: false });
  assert.deepEqual(without.apps.map((app) => app.source_id), ['md.obsidian']);
});

test('more apps than the bundle allows are cut and reported', () => {
  const tiles = Array.from({ length: MAX_APPS + 5 }, (_, index) => fileTile(`app.number${index}`, `App ${index}`));
  const { apps, skipped } = buildApps(tiles);
  assert.equal(apps.length, MAX_APPS);
  assert.equal(skipped.filter((entry) => entry.reason === 'too_many_apps').length, 6);
  assert.deepEqual(schemaErrors({ format_version: 1, name: 'X', apps }), []);
});

test('labels lose forbidden characters and are cut to 64 characters', () => {
  assert.equal(cleanLabel('A/B\\C<D>E\u0007F\u202eG\u2028H'), 'ABCDEFGH');
  assert.equal(cleanLabel('  Name  '), 'Name');
  assert.equal([...cleanLabel('x'.repeat(100))].length, 64);
  assert.equal(cleanLabel(undefined), '');
  assert.equal(cleanLabel('///'), '');
  const { apps, skipped } = buildApps([fileTile('app.empty', '///')], { includeFinder: false });
  assert.deepEqual(apps, []);
  assert.deepEqual(skipped, [{ label: 'app.empty', reason: 'no_valid_label' }]);
});

test('hostile dock data cannot add fields to the bundle', () => {
  const { theme } = buildTheme({
    prefs: { tilesize: 50, __proto__x: 'y', icon: '/Users/someone/icon.png', wallpaper: '/Users/someone/w.png' },
    persistentApps: [
      {
        'tile-type': 'file-tile',
        'tile-data': {
          'bundle-identifier': 'com.example.app',
          'file-label': 'Example',
          'file-data': { _CFURLString: 'file:///Users/someone/Applications/Example.app/' },
          path: '/Users/someone/Applications/Example.app',
          icon: 'icon.png',
        },
      },
    ],
  });
  const text = serializeTheme(theme);
  assert.equal(text.includes('/Users'), false);
  assert.equal(text.includes('file://'), false);
  assert.equal(/"(path|icon|icons|wallpaper|url|args|command)"/.test(text), false);
  assert.deepEqual(schemaErrors(theme), []);
});

test('bundle name is validated and slugified', () => {
  assert.equal(slugify('My Mac Dock'), 'my-mac-dock');
  for (const bad of ['', '.hidden', '../x', 'a/b', 'x'.repeat(49), 'tab\tname', 7]) {
    assert.throws(() => buildTheme({ name: bad }), ExportError);
  }
});

test('output folder holds only theme.json and is never overwritten', () => {
  withTempDir((directory) => {
    const outDir = join(directory, 'nested', 'bundle');
    const { theme } = buildTheme({ persistentApps: [] });
    writeBundle(outDir, theme);
    assert.deepEqual(readdirSync(outDir), ['theme.json']);
    assert.throws(() => writeBundle(outDir, theme), ExportError);
    const emptyDir = join(directory, 'empty');
    mkdirSync(emptyDir);
    writeBundle(emptyDir, theme);
    assert.deepEqual(readdirSync(emptyDir), ['theme.json']);
  });
});

test('command line writes a valid bundle and rejects unknown options', () => {
  withTempDir((directory) => {
    const outDir = join(directory, 'out');
    const result = spawnSync(
      process.execPath,
      [scriptPath, '--input', join(fixtureRoot, 'input.json'), '--out', outDir, '--name', 'Fixture Dock'],
      { encoding: 'utf8' },
    );
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(readdirSync(outDir), ['theme.json']);
    assert.deepEqual(schemaErrors(parseStrictJson(readFileSync(join(outDir, 'theme.json'), 'utf8'))), []);
    assert.match(result.stdout, /apps exported: 4/);
    assert.match(result.stdout, /icons are not exported/);
    const again = spawnSync(process.execPath, [scriptPath, '--input', join(fixtureRoot, 'input.json'), '--out', outDir], {
      encoding: 'utf8',
    });
    assert.equal(again.status, 2);
    assert.match(again.stderr, /not empty/);
    const unknown = spawnSync(process.execPath, [scriptPath, '--input', join(fixtureRoot, 'input.json'), '--include-wallpaper'], {
      encoding: 'utf8',
    });
    assert.equal(unknown.status, 2);
    assert.match(unknown.stderr, /unknown option/);
  });
  assert.throws(() => parseArgs(['--out']), ExportError);
});

test('default output folder is ignored by git', () => {
  const ignore = readFileSync(join(root, '.gitignore'), 'utf8').split(/\r?\n/);
  assert.ok(ignore.includes('themes/local/'));
});

test('live export on this Mac validates against the schema without leaking the user name', { skip: process.platform !== 'darwin' }, () => {
  const live = collect();
  const { theme } = buildTheme({ name: 'Live Check', prefs: live.prefs, persistentApps: live.persistentApps });
  assert.deepEqual(schemaErrors(theme), []);
  const text = serializeTheme(theme);
  assert.equal(text.includes('/Users'), false);
  assert.equal(text.includes('file://'), false);
});

test('raw plutil values become typed values', () => {
  assert.equal(parseRaw('true\n'), true);
  assert.equal(parseRaw('false'), false);
  assert.equal(parseRaw('46'), 46);
  assert.equal(parseRaw('0.5\n'), 0.5);
  assert.equal(parseRaw('left\n'), 'left');
});

const PLIST = '<?xml version="1.0"?><plist version="1.0"><dict/></plist>';
const NO_VALUE = { status: 1, stdout: '', stderr: 'Could not extract value, error: No value at that key path or invalid key path: x' };

function stubSpawn(handlers) {
  return (command, args) => {
    const key = command === 'plutil' ? `plutil:${args[1]}` : `${command}:${args[0]}`;
    const handler = handlers[key] ?? handlers[command] ?? handlers.default;
    if (!handler) throw new Error(`unexpected call ${key}`);
    return typeof handler === 'function' ? handler(args) : handler;
  };
}

const OK_DEFAULTS = { status: 0, stdout: PLIST, stderr: '' };

const cargoAvailable = () => {
  const found = spawnSync('cargo', ['--version'], {
    encoding: 'utf8',
    env: { ...process.env, PATH: `${process.env.HOME}/.cargo/bin:${process.env.PATH}` },
  });
  return found.status === 0;
};

test('a failed command is an error and only a missing key path is absent', () => {
  assert.deepEqual(classifyRun(NO_VALUE, 'plutil'), { kind: 'absent' });
  assert.deepEqual(classifyRun({ status: 0, stdout: 'x' }, 'plutil'), { kind: 'value', stdout: 'x' });
  const failures = [
    { error: Object.assign(new Error('spawn defaults ENOENT'), { code: 'ENOENT' }) },
    { error: Object.assign(new Error('timed out'), { code: 'ETIMEDOUT' }), status: null },
    { status: null, signal: 'SIGTERM' },
    { status: 1, stderr: 'Operation not permitted' },
    { status: 2, stderr: 'No value at that key path' },
    { status: 1, stderr: '' },
  ];
  for (const failure of failures) assert.throws(() => classifyRun(failure, 'defaults'), ExportError);
});

test('collect fails on a defaults failure instead of returning an empty Dock', () => {
  const failures = [
    { error: Object.assign(new Error('spawn defaults ENOENT'), { code: 'ENOENT' }) },
    { status: null, signal: 'SIGTERM', stdout: '' },
    { status: 1, stdout: '', stderr: 'Operation not permitted' },
    { status: 0, stdout: '', stderr: '' },
  ];
  for (const failure of failures) {
    assert.throws(() => collect({ spawn: stubSpawn({ defaults: failure }) }), ExportError);
  }
});

test('collect fails when plutil breaks on a key, including persistent-apps', () => {
  const broken = { status: 1, stdout: '', stderr: 'Operation not permitted' };
  assert.throws(() => collect({ spawn: stubSpawn({ defaults: OK_DEFAULTS, 'plutil:tilesize': broken, plutil: NO_VALUE }) }), ExportError);
  assert.throws(() => collect({ spawn: stubSpawn({ defaults: OK_DEFAULTS, 'plutil:persistent-apps': broken, plutil: NO_VALUE }) }), ExportError);
  assert.throws(() => collect({ spawn: stubSpawn({ defaults: OK_DEFAULTS, plutil: { error: Object.assign(new Error('x'), { code: 'ENOENT' }) } }) }), ExportError);
  assert.throws(() => collect({ spawn: stubSpawn({ defaults: OK_DEFAULTS, 'plutil:persistent-apps': { status: 0, stdout: 'many' }, plutil: NO_VALUE }) }), ExportError);
});

test('absent keys and an absent app list are a legitimate empty result', () => {
  const result = collect({ spawn: stubSpawn({ defaults: OK_DEFAULTS, plutil: NO_VALUE }) });
  assert.deepEqual(result, { prefs: {}, persistentApps: [] });
});

test('collect reads present keys and tile fields, tolerating absent tile fields', () => {
  const spawn = stubSpawn({
    defaults: OK_DEFAULTS,
    'plutil:tilesize': { status: 0, stdout: '48' },
    'plutil:persistent-apps': { status: 0, stdout: '2' },
    'plutil:persistent-apps.0.tile-type': { status: 0, stdout: 'file-tile' },
    'plutil:persistent-apps.0.tile-data.bundle-identifier': { status: 0, stdout: 'md.obsidian' },
    'plutil:persistent-apps.0.tile-data.file-label': { status: 0, stdout: 'Obsidian' },
    'plutil:persistent-apps.1.tile-type': { status: 0, stdout: 'spacer-tile' },
    plutil: NO_VALUE,
  });
  const result = collect({ spawn });
  assert.equal(result.prefs.tilesize, 48);
  assert.equal(result.persistentApps.length, 2);
  assert.deepEqual(buildApps(result.persistentApps, { includeFinder: false }).apps.map((app) => app.source_id), ['md.obsidian']);
});

function withStubPath(script, run) {
  return withTempDir((directory) => {
    const bin = join(directory, 'bin');
    mkdirSync(bin);
    if (script !== null) {
      writeFileSync(join(bin, 'defaults'), script);
      chmodSync(join(bin, 'defaults'), 0o755);
    }
    return run(directory, bin);
  });
}

for (const [label, script] of [
  ['defaults exits non-zero', '#!/bin/sh\necho "Operation not permitted" >&2\nexit 1\n'],
  ['defaults is missing', null],
]) {
  test(`command line exits non-zero and writes nothing when ${label}`, { skip: process.platform !== 'darwin' }, () => {
    withStubPath(script, (directory, bin) => {
      const outDir = join(directory, 'out');
      const result = spawnSync(process.execPath, [scriptPath, '--out', outDir], {
        encoding: 'utf8',
        env: { PATH: bin, HOME: directory },
      });
      assert.equal(result.status, 2, result.stdout);
      assert.match(result.stderr, /defaults export com\.apple\.dock/);
      assert.equal(existsSync(outDir), false);
      assert.equal(result.stdout.includes('apps exported'), false);
    });
  });
}

test('an invalid bundle is never written', () => {
  withTempDir((directory) => {
    const outDir = join(directory, 'out');
    const invalid = () => ({ theme: { format_version: 1, name: 'Bad', apps: [{ label: 'A', source_id: 'a.b', order: 0, path: '/x' }] }, skipped: [], notes: [] });
    const rejecting = () => {
      throw new ExportError('pomar-core rejected the bundle');
    };
    assert.throws(
      () => run(['--input', join(fixtureRoot, 'input.json'), '--out', outDir], { buildTheme: invalid, validate: rejecting }),
      /rejected/,
    );
    assert.equal(existsSync(outDir), false);
  });
});

test('the pomar-core validator accepts the export and rejects an invalid bundle', { skip: !cargoAvailable() }, () => {
  validateWithCore(readFileSync(join(fixtureRoot, 'expected', 'theme.json'), 'utf8'));
  const invalid = JSON.stringify({ format_version: 1, name: 'Bad', apps: [{ label: 'A', source_id: 'a.b', order: 0, path: '/x' }] });
  assert.throws(() => validateWithCore(invalid), /unknown_field/);
  withTempDir((directory) => {
    const outDir = join(directory, 'out');
    const badTheme = () => ({ theme: JSON.parse(invalid), skipped: [], notes: [] });
    assert.throws(() => run(['--input', join(fixtureRoot, 'input.json'), '--out', outDir], { buildTheme: badTheme }), ExportError);
    assert.equal(existsSync(outDir), false);
  });
});

test('a validator that cannot run stops the export without writing', () => {
  const broken = () => ({ error: Object.assign(new Error('spawn cargo ENOENT'), { code: 'ENOENT' }) });
  assert.throws(() => validateWithCore('{}', { spawn: broken }), /could not run the pomar-core validator/);
  assert.throws(() => validateWithCore('{}', { spawn: () => ({ status: 101, stderr: 'build failed' }) }), ExportError);
  withTempDir((directory) => {
    const outDir = join(directory, 'out');
    assert.throws(
      () => run(['--input', join(fixtureRoot, 'input.json'), '--out', outDir], { validate: (text) => validateWithCore(text, { spawn: broken }) }),
      ExportError,
    );
    assert.equal(existsSync(outDir), false);
  });
});
