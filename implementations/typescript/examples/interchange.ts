import { Note, init } from '@altopelago/note';

await init();
const source = Note.fromAeon('answer:number = 42');
try {
  const file = source.encode('compact');
  const doc = Note.decode(file);
  try {
    const stream = Note.fromTelex(doc.toTelex());
    try {
      const copy = Note.fromFilm(stream.toFilm());
      try {
        if (!copy.equals(source)) throw Error('Interchange mismatch');
        console.log(copy.toAeon());
      } finally {
        copy.dispose();
      }
    } finally {
      stream.dispose();
    }
  } finally {
    doc.dispose();
  }
} finally {
  source.dispose();
}
