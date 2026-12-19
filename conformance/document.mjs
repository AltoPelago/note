// Conformance helpers operate on the trusted JSON fixture representation.
import { decode, schemas } from './reader.mjs';

function requireRule(ok, error) {
  if (!ok) throw new Error(error);
}

const values = new Set([7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
  20, 21, 22, 23, 24, 25, 26, 27, 30, 48, 49, 50, 51]);
const binary = new Map([[49, 'base64'], [50, 'inline'], [51, 'embed']]);

function unique(entries) {
  const keys = new Set();
  for (const [, key] of entries) {
    requireRule(!keys.has(key), 'duplicate');
    keys.add(key);
  }
}

// Check the immediate edges after every child has passed its own schema.
function roles([tag, a, b, c, d, e]) {
  const only = (list, ...tags) => requireRule(list.every(x => tags.includes(x[0])), 'role');
  function map(entries, kind) {
    only(entries, kind);
    unique(entries);
  }
  function value(record, descriptor) {
    requireRule(values.has(record[0]), 'role');
    if (binary.has(record[0])) requireRule(binary.get(record[0]) === descriptor, 'datatype');
    if (descriptor === 'base64') requireRule(record[0] === 49, 'datatype');
  }
  switch (tag) {
    case 1: if (a) only([a], 2); map(b, 4); break;
    case 2: map(a, 3); break;
    case 3: value(b); break;
    case 4: map(d, 5); value(e, c); break;
    case 5: only([b], 6); break;
    case 6: if (c) value(c, b); map(d, 5); map(e, 5); break;
    case 7: map(c, 5); value(d, b); break;
    case 11: requireRule(['reserved', 'reason'].includes(a), 'mode'); break;
    case 22: only([a], 31); requireRule(a[5] === c, 'canonical'); break;
    case 23:
      for (const block of c) only(block, 5);
      unique(c.flat());
      for (const item of e) value(item);
      break;
    case 24: case 25: for (const item of a) value(item); break;
    case 26: map(a, 4); break;
    case 27:
      requireRule(['clone', 'pointer'].includes(a), 'kind');
      only(b, 28, 29, 47);
      break;
    case 31:
      requireRule(['absolute', 'contextual'].includes(a), 'root');
      only(b, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42);
      if (c) only([c], 43);
      break;
    case 43: only(a, 44); break;
    case 44:
      only(b, 44);
      for (const group of c) only(group, 44);
      only(d, 8, 45, 46);
  }
}

export function validate(tree) {
  function field(type, x, depth) {
    switch (type[0]) {
      case '?': if (x !== null) field(type.slice(1), x, depth); break;
      case '*':
        requireRule(Array.isArray(x), 'list');
        for (const item of x) field(type.slice(1), item, depth);
        break;
      case 'b': requireRule(typeof x === 'boolean', 'boolean'); break;
      case 't': requireRule(typeof x === 'string' && x.isWellFormed(), 'text'); break;
      case 'x':
        requireRule(typeof x === 'string' && /^(?:[a-f0-9]{2})+$/.test(x), 'binary');
        break;
      case 'u':
        requireRule(typeof x === 'string' && /^(0|[1-9][0-9]{0,19})$/.test(x)
          && BigInt(x) <= 0xffffffffffffffffn, 'index');
        break;
      case 'n': {
        requireRule(depth <= 64, 'limit');
        requireRule(Array.isArray(x) && Number.isInteger(x[0]) && schemas[x[0]] != null, 'tag');
        const types = schemas[x[0]] ? schemas[x[0]].split(' ') : [];
        requireRule(x.length === types.length + 1, 'arity');
        types.forEach((t, i) => field(t, x[i + 1], depth + 1));
        roles(x);
        break;
      }
      default: throw new Error('schema');
    }
  }
  field('n', tree, 0);
  requireRule(tree[0] === 1, 'root');
}

export function readDocument(file) {
  const result = decode(file);
  validate(result.tree);
  return result;
}
