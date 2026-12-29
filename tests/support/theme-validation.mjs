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

export function validateSchema(node, value, path, errors) {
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

export function parseStrictJson(text) {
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
