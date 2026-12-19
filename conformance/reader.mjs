// Test-only syntax oracle for the small, checked-in vectors.
const cap = 65536;
function check(ok, category) {
  if (!ok) throw new Error(category);
}

function expand(input) {
  check(input.length >= 8, 'compact');
  const size = input.readBigUInt64LE();
  check(size <= BigInt(cap), 'limit');
  const out = Buffer.alloc(Number(size));
  let p = 0;
  for (let i = 8; i < input.length;) {
    const token = input[i++];
    const match = token >= 128;
    const count = match ? token - 128 + 3 : token + 1;
    check(p + count <= out.length && i + (match ? 2 : count) <= input.length, 'compact');
    if (match) {
      const distance = input.readUInt16LE(i);
      i += 2;
      check(distance && distance <= p, 'distance');
      for (let j = 0; j < count; j++, p++) out[p] = out[p - distance];
    } else {
      input.copy(out, p, i, i + count);
      i += count;
      p += count;
    }
  }
  check(p === out.length, 'compact');
  return out;
}

// Prefix ? means optional and * means list. Other codes follow section 2.
export const schemas = [
  null, '?n *n', '*n', 't n', 't ?t ?t *n n', 't n', '?t ?t ?n *n *n',
  '?t ?t *n n', 't', 't', 't', 't t', 't', 't', 't', 't', 't',
  't', 't', 't', 't', 't', 'n t t', 't ?t **n ?t *n', '*n', '*n',
  '*n', 't *n', 't', 'u', 't', 't *n ?n b t', 't b', 'u', '?u ?u',
  '', '', 't', '', '', 't', 't', 't', '*n', 't *n **n *n', 't', 't',
  't', 't', 'x', 'x', 'x',
];

function parse(bytes) {
  let p = 0;
  function take(n) {
    check(n <= bytes.length - p, 'truncated');
    const start = p;
    p += n;
    return bytes.subarray(start, p);
  }
  function flag() {
    const b = take(1)[0];
    check(b <= 1, 'flag');
    return Boolean(b);
  }
  function length() {
    let value = 0n;
    for (let i = 0; ; i++) {
      const b = take(1)[0];
      check((i < 9 || b <= 1) && (!i || b !== 0), 'varint');
      value |= BigInt(b & 127) << BigInt(i * 7);
      if (b < 128) {
        check(value <= BigInt(bytes.length - p), 'truncated');
        return Number(value);
      }
    }
  }
  const decoder = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
  function read(type, depth) {
    switch (type[0]) {
      case '?': return flag() ? read(type.slice(1), depth) : null;
      case '*': {
        const items = [];
        for (let n = length(); n; n--) items.push(read(type.slice(1), depth));
        return items;
      }
      case 'b': return flag();
      case 'u': return take(8).readBigUInt64LE().toString();
      case 't': {
        const data = take(length());
        try { return decoder.decode(data); }
        catch { throw new Error('utf8'); }
      }
      case 'x': {
        const n = length();
        check(n, 'binary');
        return take(n).toString('hex');
      }
      case 'n': {
        check(depth <= 64, 'limit');
        const tag = take(1)[0];
        const schema = schemas[tag];
        check(schema != null, 'tag');
        const fields = schema ? schema.split(' ').map(t => read(t, depth + 1)) : [];
        if (tag === 1) check((!fields[0] || fields[0][0] === 2)
          && fields[1].every(item => item[0] === 4), 'document');
        if (tag === 2) check(fields[0].every(item => item[0] === 3), 'header');
        if (tag === 26) check(fields[0].every(item => item[0] === 4), 'object');
        if (tag === 27) check(fields[1].every(item => [28, 29, 47].includes(item[0])), 'reference');
        return [tag, ...fields];
      }
      default: throw new Error('unknown schema');
    }
  }
  const tree = read('n', 0);
  check(tree[0] === 1, 'document');
  check(p === bytes.length, 'trailing');
  return tree;
}

export function decode(file) {
  check(file.length <= cap, 'limit');
  check(file.length >= 28 && file.toString('hex', 0, 8) === '4e4f54450d0a1a89', 'magic');
  check(file.readUInt32LE(8) === 1, 'version');
  const profile = file[12];
  check(profile === 1 || profile === 2, 'profile');
  check(file.readUIntLE(13, 3) === 0 && !file.readUInt16LE(26), 'reserved');
  check(file.readBigUInt64LE(16) === BigInt(file.length), 'size');
  const count = file.readUInt16LE(24);
  let cursor = 28 + count * 20;
  check(count && cursor <= file.length, 'directory');
  let last = -1;
  let payload;
  const ranges = [];
  for (let i = 28; i < cursor; i += 20) {
    const id = file.readUInt16LE(i);
    const flags = file.readUInt16LE(i + 2);
    const start = Number(file.readBigUInt64LE(i + 4));
    const end = start + Number(file.readBigUInt64LE(i + 12));
    check(id > last && flags <= 1, 'directory');
    check(start >= cursor && end <= file.length, 'range');
    if (id === 1) {
      check(flags === 1, 'required');
      payload = file.subarray(start, end);
    } else check(!flags, 'required');
    last = id;
    ranges.push([start, end]);
  }
  for (const [start, end] of ranges.sort(([a,b], [c,d]) => a - c || b - d)) {
    check(start === cursor, 'coverage');
    cursor = end;
  }
  check(cursor === file.length, 'coverage');
  check(payload, 'required');
  return { profile, tree: parse(profile === 1 ? payload : expand(payload)) };
}
