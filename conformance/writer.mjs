// Test oracle only. Input is a small JSON tree from the conformance corpus.
import { schemas } from './reader.mjs';
import { validate } from './document.mjs';

function positional(tree) {
  const bytes = [];
  function length(n) {
    while (n >= 128) {
      bytes.push(128 + n % 128);
      n = Math.floor(n / 128);
    }
    bytes.push(n);
  }
  function emit(type, x) {
    switch (type[0]) {
      case 'n':
        bytes.push(x[0]);
        if (schemas[x[0]]) schemas[x[0]].split(' ').forEach((t, i) => emit(t, x[i + 1]));
        break;
      case '?':
        bytes.push(Number(x !== null));
        if (x !== null) emit(type.slice(1), x);
        break;
      case '*':
        length(x.length);
        for (const item of x) emit(type.slice(1), item);
        break;
      case 'b': bytes.push(Number(x)); break;
      case 'u': {
        const u = Buffer.alloc(8);
        u.writeBigUInt64LE(BigInt(x));
        for (const byte of u) bytes.push(byte);
        break;
      }
      case 't': case 'x': {
        const data = Buffer.from(x, type === 't' ? 'utf8' : 'hex');
        length(data.length);
        for (const byte of data) bytes.push(byte);
        break;
      }
      default: throw new Error('schema');
    }
  }
  emit('n', tree);
  return Buffer.from(bytes);
}

function compact(raw) {
  const slots = new Int32Array(65536).fill(-1);
  const tokens = [];
  let start = 0;
  function literals(end) {
    while (start < end) {
      const n = Math.min(128, end - start);
      tokens.push(n - 1);
      for (let i = 0; i < n; i++) tokens.push(raw[start++]);
    }
  }
  function visit(pos) {
    const slot = Math.imul(raw.readUInt32LE(pos), 2654435761) >>> 16;
    const old = slots[slot];
    slots[slot] = pos;
    return old;
  }
  for (let pos = 0; pos + 4 <= raw.length;) {
    const old = visit(pos);
    const distance = pos - old;
    let n = 0;
    if (old >= 0 && distance <= 65535) {
      while (n < 130 && pos + n < raw.length && raw[old + n] === raw[pos + n]) n++;
    }
    if (n < 4) {
      pos++;
      continue;
    }
    literals(pos);
    tokens.push(128 + n - 3, distance & 255, distance >>> 8);
    start = pos + n;
    for (pos++; pos < start; pos++) if (pos + 4 <= raw.length) visit(pos);
  }
  literals(raw.length);
  const size = Buffer.alloc(8);
  size.writeBigUInt64LE(BigInt(raw.length));
  return Buffer.concat([size, Buffer.from(tokens)]);
}

export function encode(tree, profile) {
  if (![1, 2].includes(profile)) throw new Error('profile');
  validate(tree);
  const raw = positional(tree);
  const data = profile === 1 ? raw : compact(raw);
  const header = Buffer.alloc(48);
  header.write('4e4f54450d0a1a89', 'hex');
  header.writeUInt16LE(1, 8);
  header[12] = profile;
  header.writeBigUInt64LE(BigInt(48 + data.length), 16);
  header.writeUInt16LE(1, 24);
  header.writeUInt16LE(1, 28);
  header.writeUInt16LE(1, 30);
  header.writeBigUInt64LE(48n, 32);
  header.writeBigUInt64LE(BigInt(data.length), 40);
  return Buffer.concat([header, data]);
}
