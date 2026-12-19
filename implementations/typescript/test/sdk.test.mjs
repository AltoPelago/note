import { runInNewContext } from "node:vm";
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { Note, NoteError, init, decodeWire } from '@altopelago/note';

const cases = name => JSON.parse(readFileSync(new URL('../../../conformance/' + name + '.json', import.meta.url)));
const wire = cases('vectors');
const docs = cases('documents');
const bytes = hex => Buffer.from(hex, 'hex');
const fails = (code, fn) => assert.throws(fn, e => e instanceof NoteError && e.code === code);
const profiles = ['performance', 'compact'];

test('initialization is explicit and shared', async () => {
  fails('not_initialized', () => Note.decode(new Uint8Array()));
  const first = init();
  assert.equal(first, init());
  await first;
  await init();
  assert.ok(wire.length && docs.length);
});

for (const item of wire) {
  test('wire / ' + item.id, () => {
    const file = bytes(item.hex);
    if (item.error) {
      fails(item.error, () => decodeWire(file));
      fails(item.error, () => Note.decode(file));
    } else {
      assert.deepEqual(decodeWire(file), { profile: profiles[item.profile - 1], tree: item.tree });
    }
  });
}

for (const item of docs) {
  test('document / ' + item.id, () => {
    if (item.error) {
      assert.deepEqual(decodeWire(bytes(item.wire)), { profile: 'performance', tree: item.tree });
      fails(item.error, () => Note.decode(bytes(item.wire)));
      fails(item.error, () => Note.fromTree(item.tree));
      return;
    }
    const created = Note.fromTree(item.tree);
    try {
      assert.deepEqual(created.toTree(), item.tree);
      for (const p of profiles) {
        const file = bytes(item[p]);
        const doc = Note.decode(file);
        try {
          assert.equal(doc.profile, p);
          assert.ok(doc.equals(created));
          assert.deepEqual(doc.toTree(), item.tree);
          assert.deepEqual(doc.encode(), Uint8Array.from(file));
          for (const q of profiles) {
            assert.deepEqual(doc.encode(q), Uint8Array.from(bytes(item[q])));
            assert.deepEqual(created.encode(q), Uint8Array.from(bytes(item[q])));
          }
        } finally { doc.dispose(); }
      }
    } finally { created.dispose(); }
  });
}

const tree = value => [1, null, [[4, 'x', null, null, [], value]]];

test('retained ownership, snapshots and disposal', () => {
  const source = tree([12, '🌊']);
  const original = structuredClone(source);
  const a = Note.fromTree(source);
  const output = a.encode();
  const b = Note.decode(output);
  const c = Note.fromTree(tree([30, '🌊']));
  source[2].length = 0;
  a.toTree()[2].length = 0;
  output.fill(0);
  assert.deepEqual(a.toTree(), original);
  assert.deepEqual(b.toTree(), original);
  assert.ok(a.equals(a) && a.equals(b) && !a.equals(c));
  fails('profile', () => a.encode('other'));
  a.dispose();
  a.dispose();
  for (const fn of [() => a.encode(), () => a.profile, () => a.toTree(), () => b.equals(a)]) {
    fails('disposed', fn);
  }
  assert.deepEqual(b.toTree(), original);
  b.dispose();
  c.dispose();
});

test('field admission and exact integer bounds', () => {
  for (const index of [0, '-1', '01', '18446744073709551616']) {
    fails('shape', () => Note.fromTree(tree([27, 'pointer', [[29, index]]])));
  }
  fails('utf8', () => Note.fromTree(tree([12, '\ud800'])));
  fails('binary', () => Note.fromTree(tree([49, 'FG'])));
  fails('tag', () => Note.fromTree(tree([1.5])));
  fails('shape', () => Note.fromTree(tree([12])));
});

test('limits apply before file transfer and across retained operations', () => {
  const file = bytes(docs[0].performance);
  for (const options of [{ fileBytes: file.length - 1 }, { payloadBytes: 2 },
    { records: 0 }, { depth: -1 }, { records: 2 ** 32 }, { depth: NaN }]) {
    fails('limit', () => Note.decode(file, options));
  }
  const doc = Note.decode(file, { fileBytes: file.length });
  fails('limit', () => doc.encode('compact'));
  assert.deepEqual(doc.encode(), Uint8Array.from(file));
  doc.dispose();
  fails('limit', () => Note.fromTree(tree([12, 'x']), { listItems: 0 }));
  let child = [12, 'x'];
  for (let i = 0; i < 62; i++) child = [24, [child]];
  const deep = Note.fromTree(tree(child));
  const copy = Note.decode(deep.encode('compact'));
  assert.ok(deep.equals(copy));
  assert.deepEqual(deep.toTree(), copy.toTree());
  deep.dispose();
  copy.dispose();
  fails('limit', () => Note.fromTree(tree([24, [child]])));
});

test('readers accept foreign byte views and reject other typed arrays', () => {
  for (const profile of profiles) {
    const file = bytes(docs[0][profile]);
    const view = runInNewContext(
      'Uint8Array.from([0, ...file, 0]).subarray(1, -1)', { file });
    assert.equal(view instanceof Uint8Array, false);
    const doc = Note.decode(view);
    assert.equal(doc.profile, profile);
    assert.deepEqual(doc.toTree(), docs[0].tree);
    doc.dispose();
    assert.deepEqual(decodeWire(view), { profile, tree: docs[0].tree });
    const lookalike = new Uint8ClampedArray(file);
    Object.defineProperty(lookalike, Symbol.toStringTag, { value: 'Uint8Array' });
    for (const read of [Note.decode, decodeWire]) {
      fails('shape', () => read(lookalike));
      fails('shape', () => read(new DataView(file.buffer)));
      fails('limit', () => read(view, { fileBytes: view.length - 1 }));
    }
  }
});
