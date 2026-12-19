import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { readDocument } from './document.mjs';
import { encode } from './writer.mjs';
import { decode } from './reader.mjs';

const cases = JSON.parse(readFileSync(new URL('./documents.json', import.meta.url)));
const seen = new Set();
for (const item of cases) {
  test(item.id, () => {
    const { id, tree, error } = item;
    assert.ok(id && !seen.has(id));
    seen.add(id);
    if ('error' in item) {
      assert.deepEqual(Object.keys(item).sort(), ['error', 'id', 'tree', 'wire']);
      assert.match(item.wire, /^(?:[0-9a-f]{2})+$/);
      const file = Buffer.from(item.wire, 'hex');
      assert.deepEqual(decode(file), { profile: 1, tree });
      assert.throws(() => readDocument(file), { message: error });
      for (const p of [1, 2]) assert.throws(() => encode(tree, p), { message: error });
    } else {
      assert.deepEqual(Object.keys(item).sort(), ['compact', 'id', 'performance', 'tree']);
      for (const [p, name] of [[1, 'performance'], [2, 'compact']]) {
        const bytes = encode(tree, p);
        assert.equal(bytes.toString('hex'), item[name]);
        assert.deepEqual(readDocument(bytes), { profile: p, tree });
      }
    }
  });
}

test('both acceptance and rejection exercised', () => {
  assert.ok(cases.some(c => c.error) && cases.some(c => !c.error));
});

test('writer rejects invalid JSON field representations', () => {
  const doc = value => [1, null, [[4, 'k', null, null, [], value]]];
  for (const index of ['-1', '00', '18446744073709551616', 0]) {
    assert.throws(() => encode(doc([27, 'clone', [[29, index]]]), 1), /index/);
  }
  assert.throws(() => encode(doc([12, '\ud800']), 1), /text/);
  assert.throws(() => encode(doc([49, 'a']), 1), /binary/);
  assert.throws(() => encode(doc([12]), 1), /arity/);
  assert.throws(() => encode(doc([52]), 1), /tag/);
  assert.throws(() => encode(doc([12, '']), 3), /profile/);
});
