import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const read = path => readFileSync(new URL('../' + path, import.meta.url));
const digest = bytes => createHash('sha256').update(bytes).digest('hex');

test('Note 1.0 specifications and fixtures match the frozen edition', () => {
  const manifest = read('specifications/1.0.sha256');
  // Pin the list itself so removing entries or regenerating hashes fails too.
  assert.equal(digest(manifest), '56e76af12b45840e4efd03cdcfae8a0efd9122fd34dace81ef07ccc2fa080cb0');
  for (const line of manifest.toString('utf8').trimEnd().split('\n')) {
    const [expected, path] = line.split('  ');
    assert.equal(digest(read(path)), expected, path);
  }
});
