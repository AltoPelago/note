import { init, Note, type DocumentTree } from '@altopelago/note';

await init();
const tree: DocumentTree = [1, null, [[4, 'answer', null, 'number', [], [8, '42']]]];
const original = Note.fromTree(tree);
try {
  const bytes = original.encode('compact');
  const copy = Note.decode(bytes);
  try {
    if (!copy.equals(original)) throw new Error('Round trip mismatch');
    console.log(copy.profile, bytes.length, copy.toTree());
  } finally {
    copy.dispose();
  }
} finally {
  original.dispose();
}
