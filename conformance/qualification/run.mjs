import assert from 'node:assert/strict';
import { appendFileSync, readFileSync } from 'node:fs';
import { encode } from '../writer.mjs';
import { readDocument } from '../document.mjs';
import { native, withRuntimes } from './runtimes.mjs';

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8');
const vectors = JSON.parse(read('../vectors.json'));
const documents = JSON.parse(read('../documents.json'));
const adapters = JSON.parse(read('adapters.json'));
const example = {
  id: 'published', source: read('../interop/example.aeon'),
  rendered: read('../interop/example.rendered.aeon'),
  tree: JSON.parse(read('../interop/example.tree.json')),
};
adapters.push(example);
const published = {
  telex: read('../interop/example.canonical.telex'), film: read('../interop/example.canonical.film.hex').trim(),
};

function checkInventory(items, accepted, refused, negative) {
  assert.equal(new Set(items.map(v => v.id)).size, items.length);
  assert.ok(items.every(v => typeof v.id === 'string' && v.id.length));
  assert.equal(items.filter(negative).length, refused);
  assert.equal(items.length, accepted + refused);
}
checkInventory(vectors, 17, 46, v => 'error' in v);
checkInventory(documents, 11, 12, v => 'error' in v);
checkInventory(adapters, 8, 4, v => 'aesError' in v);

// The independent fixture writer is the byte oracle for every adapter tree.
function files(tree) {
  return { performance: encode(tree, 1).toString('hex'), compact: encode(tree, 2).toString('hex') };
}

const cases = [];
function add(id, request, expected, send = []) {
  const { format, input } = request;
  assert.equal(typeof input, 'string', id);
  if (['wire', 'note', 'film'].includes(format)) assert.match(input, /^(?:[0-9a-f]{2})+$/, id);
  if (expected.error) request.readOnly = true;
  cases.push({ id, request, expected, send });
}

for (const v of vectors) {
  const expected = v.error ? { error: v.error } : { profile: v.profile, tree: v.tree };
  add('wire/' + v.id, { format: 'wire', input: v.hex }, expected);
  // The unsigned scalar is wire-valid but not valid in its document position.
  const document = v.id === 'unsigned' ? { error: 'kind' }
    : v.error ? expected : { ...expected, ...files(v.tree) };
  add('decode/' + v.id, { format: 'note', input: v.hex }, document);
}
for (const v of documents) {
  if (v.error) {
    add('syntax/' + v.id, { format: 'wire', input: v.wire }, { profile: 1, tree: v.tree });
    add('document/' + v.id, { format: 'note', input: v.wire }, { error: v.error });
  } else {
    const { performance, compact, tree } = v;
    assert.deepEqual(files(tree), { performance, compact }, v.id);
    add('document/' + v.id, { format: 'note', input: performance },
      { profile: 1, tree, performance, compact }, ['performance', 'compact']);
  }
}

const accepted = adapters.filter(v => !v.aesError);
const reference = native(accepted.map(v => ({
  format: 'provider', input: v.source, headers: v.tree[1] !== null,
})));
assert.equal(reference.length, accepted.length);
const streams = new Map(accepted.map((v, i) => [v.id, reference[i]]));
assert.deepEqual(streams.get(example.id), published, 'published provider streams');
for (const v of adapters) {
  const { id, tree, source, aesError } = v;
  assert.deepEqual(Object.keys(v).sort(), aesError
    ? ['aesError', 'id', 'rendered', 'source', 'tree'] : ['id', 'rendered', 'source', 'tree'], id);
  assert.equal(typeof v.rendered, 'string', id);
  const error = { error: aesError };
  const aes = aesError ? { telex: error, film: error } : streams.get(id);
  const send = ['performance', 'compact', 'aeon'];
  if (!aesError) send.push('telex', 'film');
  add('source/' + id, { format: 'aeon', input: source, export: true },
    { profile: 1, tree, aeon: v.rendered, ...files(tree), ...aes }, send);
}

for (const [id, format, input, error] of [
  ['syntax', 'aeon', 'x=', 'aeon'],
  ['unresolved', 'aeon', 'a=~missing', 'aeon'],
  ['partial', 'telex', 'telex.aes=1\nprofile=aes.partial.v1\n', 'unsupported'],
  ['projection', 'telex', published.telex.replace('aeon.document.v1', 'unknown'), 'unsupported'],
  ['truncated', 'film', published.film.slice(0, -2), 'film'],
  ['wrong-codec', 'film', documents.find(v => !v.error).compact, 'film'],
]) add('invalid/' + id, { format, input }, { error });

for (const [format, input] of Object.entries({
  note: documents.find(v => !v.error).compact, aeon: example.source, ...published,
})) add('limit/' + format, { format, input, limited: true }, { error: 'limit' });

async function check(runtime, driver, batch) {
  const results = await driver(batch.map(c => c.request));
  assert.ok(Array.isArray(results));
  assert.equal(results.length, batch.length, runtime + ' batch length');
  for (const [i, { id, expected }] of batch.entries()) {
    const actual = results[i];
    try {
      assert.deepEqual(actual, expected);
    } catch (e) {
      throw new Error(runtime + ' / ' + id + ': ' + e.message, { cause: e });
    }
  }
  return results;
}

await withRuntimes(async runtimes => {
  const names = Object.keys(runtimes);
  assert.deepEqual(names, ['rust', 'python', 'node', 'chromium']);
  assert.equal(cases.length, 183);
  const exchange = [];
  const rows = [];
  for (const [writer, driver] of Object.entries(runtimes)) {
    const counts = {};
    const results = await check(writer, driver, cases);
    for (const [i, { id, send, expected }] of cases.entries()) {
      for (const kind of send) {
        counts[kind] = (counts[kind] ?? 0) + 1;
        const input = results[i][kind];
        const binary = ['performance', 'compact'].includes(kind);
        const profile = kind === 'compact' ? 2 : 1;
        if (binary) assert.deepEqual(readDocument(Buffer.from(input, 'hex')), { profile, tree: expected.tree });
        const request = { format: binary ? 'note' : kind, input, export: !!cases[i].request.export };
        exchange.push({ id: [writer, id, kind].join('/'), request, expected: { ...expected, profile } });
      }
    }
    assert.deepEqual(counts, { performance: 23, compact: 23, aeon: 12, telex: 8, film: 8 });
    const total = Object.values(counts).reduce((a, b) => a + b);
    rows.push([writer, ...names.map(() => total)].join(' | '));
    console.log(writer, cases.length, 'fixture checks passed');
  }
  for (const [reader, driver] of Object.entries(runtimes)) {
    await check(reader, driver, exchange);
    console.log(reader, exchange.length, 'exchanges passed');
  }
  const summary = [
    '## Note qualification', '',
    cases.length + ' fixture checks per runtime. Passed exchanges by writer (row) and reader (column).', '',
    ['Writer', ...names].join(' | '), names.concat('total').map(() => '---').join(' | '),
    ...rows, '', 'Each pair exchanged 23 performance, 23 compact, 12 AEON, 8 Telex and 8 Film outputs.', '',
  ].join('\n');
  console.log(summary);
  if (process.env.GITHUB_STEP_SUMMARY) appendFileSync(process.env.GITHUB_STEP_SUMMARY, summary);
});
