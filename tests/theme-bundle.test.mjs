import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { lstatSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const fixturesRoot = join(root, 'tests', 'fixtures', 'theme-bundle');
const schema = JSON.parse(readFileSync(join(root, 'docs', 'theme-bundle.schema.json'), 'utf8'));
const themeFileName = 'theme.json';
const maxThemeFileBytes = 64 * 1024;

const supportedKeywords = new Set([
  '$schema', 'title', 'type', 'const', 'enum', 'required', 'properties', 'additionalProperties', 'items',
  'minItems', 'maxItems', 'minLength', 'maxLength', 'pattern', 'minimum', 'maximum',
]);

function typeMatches(type, value) {
  switch (type) {
    case 'object': return value !== null && typeof value === 'object' && !Array.isArray(value);
    case 'array': return Array.isArray(value);
    case 'string': return typeof value === 'string';
    case 'integer': return Number.isInteger(value);
    case 'number': return typeof value === 'number' && Number.isFinite(value);
    case 'boolean': return typeof value === 'boolean';
    default: throw new Error(`unsupported type ${type}`);
  }
}

function validateSchema(node, value, path, errors) {
  for (const keyword of Object.keys(node)) {
    if (!supportedKeywords.has(keyword)) throw new Error(`schema keyword not supported by the test validator: ${keyword}`);
  }
  if ('const' in node && value !== node.const) errors.push(`${path}: must equal ${node.const}`);
  if (node.enum && !node.enum.includes(value)) errors.push(`${path}: not in enum`);
  if (node.type && !typeMatches(node.type, value)) {
    errors.push(`${path}: expected ${node.type}`);
    return;
  }
  if (typeof value === 'string') {
    const length = [...value].length;
    if (node.minLength !== undefined && length < node.minLength) errors.push(`${path}: too short`);
    if (node.maxLength !== undefined && length > node.maxLength) errors.push(`${path}: too long`);
    if (node.pattern && !new RegExp(node.pattern).test(value)) errors.push(`${path}: pattern mismatch`);
  }
  if (typeof value === 'number') {
    if (node.minimum !== undefined && value < node.minimum) errors.push(`${path}: below minimum`);
    if (node.maximum !== undefined && value > node.maximum) errors.push(`${path}: above maximum`);
  }
  if (Array.isArray(value)) {
    if (node.minItems !== undefined && value.length < node.minItems) errors.push(`${path}: too few items`);
    if (node.maxItems !== undefined && value.length > node.maxItems) errors.push(`${path}: too many items`);
    if (node.items) value.forEach((item, index) => validateSchema(node.items, item, `${path}[${index}]`, errors));
  }
  if (value !== null && typeof value === 'object' && !Array.isArray(value)) {
    for (const key of node.required ?? []) if (!(key in value)) errors.push(`${path}.${key}: required`);
    for (const key of Object.keys(value)) {
      const child = node.properties?.[key];
      if (child) validateSchema(child, value[key], `${path}.${key}`, errors);
      else if (node.additionalProperties === false) errors.push(`${path}.${key}: not allowed`);
    }
  }
}

function parseStrictJson(text) {
  let position = 0;
  const fail = (message) => {
    throw new Error(message);
  };
  const skipWhitespace = () => {
    while (position < text.length && ' \t\n\r'.includes(text[position])) position += 1;
  };
  const match = (pattern) => {
    pattern.lastIndex = position;
    const found = pattern.exec(text);
    if (!found) fail('invalid json');
    position += found[0].length;
    return found[0];
  };
  const parseString = () => JSON.parse(match(/"(?:[^"\\\u0000-\u001f]|\\["\\/bfnrt]|\\u[0-9a-fA-F]{4})*"/y));
  const parseValue = () => {
    skipWhitespace();
    const next = text[position];
    if (next === '{') {
      position += 1;
      const entries = [];
      const seen = new Set();
      skipWhitespace();
      if (text[position] === '}') {
        position += 1;
        return {};
      }
      for (;;) {
        skipWhitespace();
        const key = parseString();
        if (seen.has(key)) fail('duplicate key');
        seen.add(key);
        skipWhitespace();
        if (text[position] !== ':') fail('invalid json');
        position += 1;
        entries.push([key, parseValue()]);
        skipWhitespace();
        const separator = text[position];
        position += 1;
        if (separator === '}') return Object.fromEntries(entries);
        if (separator !== ',') fail('invalid json');
      }
    }
    if (next === '[') {
      position += 1;
      const items = [];
      skipWhitespace();
      if (text[position] === ']') {
        position += 1;
        return items;
      }
      for (;;) {
        items.push(parseValue());
        skipWhitespace();
        const separator = text[position];
        position += 1;
        if (separator === ']') return items;
        if (separator !== ',') fail('invalid json');
      }
    }
    if (next === '"') return parseString();
    return JSON.parse(match(/-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?|true|false|null/y));
  };
  const value = parseValue();
  skipWhitespace();
  if (position !== text.length) fail('invalid json');
  return value;
}

function validateBundleDirectory(directory) {
  const errors = [];
  const entries = readdirSync(directory);
  const unexpected = entries.filter((entry) => entry !== themeFileName);
  if (unexpected.length > 0) return [`unexpected entry: ${unexpected[0]}`];
  if (!entries.includes(themeFileName)) return ['missing theme.json'];
  const stat = lstatSync(join(directory, themeFileName));
  if (!stat.isFile()) return ['theme.json is not a regular file'];
  if (stat.size > maxThemeFileBytes) return ['theme.json is too large'];
  let document;
  try {
    document = parseStrictJson(readFileSync(join(directory, themeFileName), 'utf8'));
  } catch (error) {
    return [error.message];
  }
  validateSchema(schema, document, '$', errors);
  if (errors.length > 0) return errors;
  const orders = new Set();
  const sourceIds = new Set();
  for (const app of document.apps ?? []) {
    if (orders.has(app.order)) errors.push(`duplicate order ${app.order}`);
    if (sourceIds.has(app.source_id)) errors.push(`duplicate source_id ${app.source_id}`);
    orders.add(app.order);
    sourceIds.add(app.source_id);
  }
  return errors;
}

function withGeneratedCase(kind, run) {
  const directory = mkdtempSync(join(tmpdir(), 'pomar-theme-'));
  try {
    const themePath = join(directory, themeFileName);
    if (kind === 'oversized-theme-file') {
      writeFileSync(themePath, `{ "format_version": 1, "name": "X" }${' '.repeat(maxThemeFileBytes)}`);
    } else if (kind === 'too-many-apps') {
      const apps = Array.from({ length: 65 }, (_, index) => ({ label: `App ${index}`, source_id: `app.${index}`, order: index }));
      writeFileSync(themePath, JSON.stringify({ format_version: 1, name: 'X', apps }));
    } else if (kind === 'theme-json-is-directory') {
      mkdirSync(themePath);
    } else if (kind === 'theme-json-is-fifo') {
      execFileSync('mkfifo', [themePath]);
    } else if (kind === 'theme-json-is-junction') {
      const linkDirectory = mkdtempSync(join(tmpdir(), 'pomar-theme-link-'));
      try {
        execFileSync('cmd', ['/C', 'mklink', '/J', join(linkDirectory, themeFileName), directory], { stdio: 'ignore' });
        return run(linkDirectory);
      } finally {
        rmSync(linkDirectory, { recursive: true, force: true });
      }
    } else if (kind === 'theme-json-is-dangling-symlink') {
      const linkDirectory = mkdtempSync(join(tmpdir(), 'pomar-theme-link-'));
      try {
        symlinkSync(join(directory, 'missing.json'), join(linkDirectory, themeFileName));
      } catch {
        rmSync(linkDirectory, { recursive: true, force: true });
        return null;
      }
      try {
        return run(linkDirectory);
      } finally {
        rmSync(linkDirectory, { recursive: true, force: true });
      }
    } else if (kind === 'theme-json-is-symlink') {
      const target = join(directory, 'real.txt');
      writeFileSync(target, '{ "format_version": 1, "name": "X" }');
      const linkDirectory = mkdtempSync(join(tmpdir(), 'pomar-theme-link-'));
      try {
        symlinkSync(target, join(linkDirectory, themeFileName));
      } catch {
        rmSync(linkDirectory, { recursive: true, force: true });
        return null;
      }
      try {
        return run(linkDirectory);
      } finally {
        rmSync(linkDirectory, { recursive: true, force: true });
      }
    } else if (kind !== 'empty-directory') {
      throw new Error(`unknown generated case ${kind}`);
    }
    return run(directory);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

const { cases } = JSON.parse(readFileSync(join(fixturesRoot, 'cases.json'), 'utf8'));

test('the shared case list is large and every invalid case names its expected error', () => {
  assert.ok(cases.length > 40);
  assert.ok(cases.some((entry) => entry.valid));
  for (const entry of cases) {
    assert.ok(entry.id);
    assert.ok(entry.dir || entry.generated, entry.id);
    if (!entry.valid) assert.match(entry.error, /^[a-z_]+$/, entry.id);
  }
  const ids = cases.map((entry) => entry.id);
  assert.equal(new Set(ids).size, ids.length);
});

test('every fixture directory is listed in the shared case list', () => {
  const listed = new Set(cases.filter((entry) => entry.dir).map((entry) => entry.dir));
  for (const group of ['valid', 'invalid']) {
    for (const name of readdirSync(join(fixturesRoot, group))) {
      assert.ok(listed.has(`${group}/${name}`), `${group}/${name} is not in cases.json`);
    }
  }
});

const platformApplies = (entry) =>
  entry.platform === undefined ||
  (entry.platform === 'posix' && process.platform !== 'win32') ||
  (entry.platform === 'windows' && process.platform === 'win32');

for (const entry of cases) {
  if (!['posix', 'windows', undefined].includes(entry.platform)) throw new Error(`unknown platform ${entry.platform}`);
  test(`case ${entry.id} is ${entry.valid ? 'accepted' : 'rejected'}`, { skip: !platformApplies(entry) }, () => {
    const errors = entry.dir
      ? validateBundleDirectory(join(fixturesRoot, entry.dir))
      : withGeneratedCase(entry.generated, validateBundleDirectory);
    if (errors === null) return;
    if (entry.valid) assert.deepEqual(errors, []);
    else assert.ok(errors.length > 0, `${entry.id} was accepted`);
  });
}

test('the strict parser rejects duplicate member names, including escaped spellings', () => {
  assert.throws(() => parseStrictJson('{"a":1,"a":2}'), /duplicate key/);
  assert.throws(() => parseStrictJson('{"a":1,"\\u0061":2}'), /duplicate key/);
  assert.throws(() => parseStrictJson('{"x":{"a":1,"a":2}}'), /duplicate key/);
  assert.throws(() => parseStrictJson('[{"a":1,"a":2}]'), /duplicate key/);
  assert.deepEqual(parseStrictJson('{"a":{"a":1},"b":[1,2.5,-3e2,true,null,"x"]}'), { a: { a: 1 }, b: [1, 2.5, -300, true, null, 'x'] });
  assert.throws(() => parseStrictJson('{"a":1,}'), /invalid json/);
  assert.throws(() => parseStrictJson('{"a":1} x'), /invalid json/);
});

test('the example bundle validates against the schema', () => {
  assert.deepEqual(validateBundleDirectory(join(root, 'themes', 'examples', 'pomar-default')), []);
});

test('themes contains only json files, never icons or other binary assets', () => {
  const walk = (directory) =>
    readdirSync(directory, { withFileTypes: true }).flatMap((entry) =>
      entry.isDirectory() ? walk(join(directory, entry.name)) : [join(directory, entry.name)],
    );
  const files = walk(join(root, 'themes'));
  assert.ok(files.length > 0);
  for (const file of files) assert.ok(file.endsWith('.json'), `unexpected asset ${file}`);
});

test('the schema forbids path, command and asset fields everywhere', () => {
  const forbidden = ['path', 'args', 'command', 'icon', 'icons', 'wallpaper', 'url', 'svg'];
  const walk = (node) => {
    if (node.properties) for (const key of Object.keys(node.properties)) assert.ok(!forbidden.includes(key), key);
    for (const child of Object.values(node.properties ?? {})) walk(child);
    if (node.items) walk(node.items);
    if (node.type === 'object') assert.equal(node.additionalProperties, false);
  };
  walk(schema);
});

test('schema limits match the constants of the Rust reader', () => {
  const source = readFileSync(join(root, 'crates', 'pomar-core', 'src', 'theme.rs'), 'utf8');
  const constant = (name) => {
    const match = source.match(new RegExp(`pub const ${name}: [a-z0-9]+ = ([0-9 *]+);`));
    assert.ok(match, name);
    return match[1].split('*').reduce((total, part) => total * Number(part.trim()), 1);
  };
  assert.equal(constant('MAX_APPS'), schema.properties.apps.maxItems);
  assert.equal(constant('MAX_NAME_CHARS'), schema.properties.name.maxLength);
  const app = schema.properties.apps.items.properties;
  assert.equal(constant('MAX_LABEL_CHARS'), app.label.maxLength);
  assert.equal(constant('MAX_SOURCE_ID_CHARS'), app.source_id.maxLength);
  assert.equal(constant('MAX_ORDER'), app.order.maximum);
  assert.equal(constant('MAX_THEME_FILE_BYTES'), maxThemeFileBytes);
  assert.equal(constant('FORMAT_VERSION'), schema.properties.format_version.const);
});

test('schema ranges match the sanitizers of the dock, glass and bar settings', () => {
  const settings = readFileSync(join(root, 'src', 'config_schema.rs'), 'utf8');
  const clamp = (field) => {
    const match = settings.match(new RegExp(`self\\.${field} = self\\.${field}\\.clamp\\(([0-9.]+), ([0-9.]+)\\)`));
    assert.ok(match, field);
    return [Number(match[1]), Number(match[2])];
  };
  const expectations = [
    ['dock', 'icon_size'], ['dock', 'max_scale'], ['dock', 'magnify_radius'],
    ['glass', 'intensity'], ['glass', 'blur'], ['glass', 'frost'], ['bar', 'height'], ['bar', 'opacity'],
  ];
  for (const [section, field] of expectations) {
    const property = schema.properties[section].properties[field];
    assert.deepEqual([property.minimum, property.maximum], clamp(field), `${section}.${field}`);
  }
});

test('the documentation states the numeric limits', () => {
  const doc = readFileSync(join(root, 'docs', 'theme-bundle.md'), 'utf8');
  for (const needle of ['65536', '64 apps', '48', '128', '255', 'theme.json']) assert.ok(doc.includes(needle), needle);
});
