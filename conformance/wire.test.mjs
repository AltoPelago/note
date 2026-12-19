import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { decode } from './reader.mjs';

const vectors = JSON.parse(readFileSync(new URL('./vectors.json', import.meta.url), 'utf8'));
const ids = new Set();
for (const { id, hex, error, profile, tree } of vectors) {
  test(id, () => {
    assert.ok(id && !ids.has(id));
    ids.add(id);
    assert.match(hex, /^(?:[0-9a-f]{2})+$/);
    const file = Buffer.from(hex, 'hex');
    if (error) {
      assert.throws(() => decode(file), { message: error });
    } else {
      assert.deepEqual(decode(file), { profile, tree });
    }
  });
}

test('suite includes both profiles and rejection cases', () => {
  assert.deepEqual(new Set(vectors.map(v => v.profile)), new Set([1, 2, undefined]));
  assert.ok(vectors.some(v => v.error));
});
