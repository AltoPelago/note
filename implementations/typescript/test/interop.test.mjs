import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { Note, init, NoteError } from '@altopelago/note';

await init();
const read = ext => readFileSync('../../conformance/interop/example.' + ext, 'utf8');
const aeon = read('aeon');
const telex = read('telex');
const film = Buffer.from(read('film.hex').trim(), 'hex');
const tree = [1, [2, [[3, 'version', [12, '1']]]], [
  [4, 'answer', 'id', 'number', [[5, 'unit', [6, null, null, [12, 'm'], [], []]]], [8, '42']],
  [4, 'item', null, null, [], [23, 'item', null, [], null, [[12, 'café'], [14, 'true']]]],
  [4, 'copy', null, null, [], [27, 'pointer', [[28, 'item'], [29, '0']]]],
  [4, 'data', null, 'base64', [], [49, '0102']]],
];

for (const [format, load] of [
  ['AEON', () => Note.fromAeon(aeon)],
  ['Telex', () => Note.fromTelex(telex)],
  ['Film', () => Note.fromFilm(film)],
]) test(format + ' through both storage profiles', () => {
  const doc = load();
  assert.deepEqual(doc.toTree(), tree);
  for (const profile of ['performance', 'compact']) {
    const copy = Note.decode(doc.encode(profile));
    assert.equal(copy.toTelex(), telex);
    assert.deepEqual(Buffer.from(copy.toFilm()), film);
    const source = Note.fromAeon(copy.toAeon());
    assert.deepEqual(source.toTree(), tree);
    source.dispose();
    copy.dispose();
  }
  doc.dispose();
  assert.throws(() => doc.toFilm(), { code: 'disposed' });
});

test('refuse malformed data, invalid source trees and lossy projections', () => {
  assert.throws(() => Note.fromAeon('a="\ud800"'), { code: 'utf8' });
  assert.throws(() => Note.fromAeon('a='), { code: 'aeon' });
  assert.throws(() => Note.fromFilm(new Uint16Array()), { code: 'shape' });
  assert.throws(() => Note.fromFilm(film.subarray(1)), { code: 'film' });
  assert.throws(() => Note.fromTelex(aeon), { code: 'telex' });
  const invalid = Note.fromTree([1, null, [[4, 'a', null, null, [], [8, 'true']]]]);
  assert.throws(() => invalid.toAeon(), { code: 'lossy' });
  invalid.dispose();
  const doc = Note.fromAeon('a=1.00');
  assert.throws(() => doc.toTelex(), { code: 'lossy' });
  assert.throws(() => doc.toFilm(), NoteError);
  doc.dispose();
});

test('limits apply independently to interchange and file writes', () => {
  assert.throws(() => Note.fromAeon(' '.repeat(1048577)), { code: 'limit' });
  assert.throws(() => Note.fromTelex(telex, { records: 1 }), { code: 'limit' });
  assert.throws(() => Note.fromFilm(film, { payloadBytes: 1 }), { code: 'limit' });
  const doc = Note.fromAeon('a="🌏"', { fileBytes: 0 });
  assert.throws(() => doc.encode(), { code: 'limit' });
  assert.match(doc.toAeon(), /🌏/);
  doc.dispose();
});

test('node attributes and header tags retain their context', () => {
  for (const text of ['a@{<tag()>}=1', 'aeon:header={<tag()>}', '<tag@{}()>']) {
    const doc = Note.fromAeon(text);
    const copy = Note.fromAeon(doc.toAeon());
    assert.ok(copy.equals(doc));
    copy.dispose();
    if (text.includes('@{}')) {
      assert.throws(() => doc.toFilm(), { code: 'lossy' });
    } else {
      const filmDoc = Note.fromFilm(doc.toFilm());
      assert.ok(filmDoc.equals(doc));
      filmDoc.dispose();
    }
    doc.dispose();
  }
});

test('refuse high path expansion under long keys', () => {
  const prefix = ('"' + '中'.repeat(1000) + '"={').repeat(8);
  const list = '[' + '0,'.repeat(127) + '0]';
  const text = prefix + 'a=' + list + ',b=' + list + '}'.repeat(8);
  assert.throws(() => Note.fromAeon(text), { code: 'limit' });
});
