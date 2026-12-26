import { readFileSync } from 'node:fs';
import { init, Note, NoteError } from '../target/typescript/index.js';
await init();
const requests = JSON.parse(readFileSync(0, 'utf8'));
const bytes = field => Buffer.from(field, 'hex');
const hex = data => Buffer.from(data).toString('hex');
function run({ operation, input }) {
  const doc = operation === 'read' ? Note.decode(bytes(input.bytes_hex))
    : operation === 'source' ? Note.fromAeon(input.source)
    : operation === 'telex' ? Note.fromTelex(bytes(input.bytes_hex).toString('utf8'))
    : operation === 'film' ? Note.fromFilm(bytes(input.bytes_hex))
    : Note.fromTree(input.tree);
  try {
    if (operation === 'write') return hex(doc.encode(input.profile === 1 ? 'performance' : 'compact'));
    if (operation === 'source') {
      return { tree: doc.toTree(), telex: hex(doc.toTelex()), film: hex(doc.toFilm()) };
    }
    return doc.toTree();
  } finally {
    doc.dispose();
  }
}
process.stdout.write(JSON.stringify(requests.map(request => {
  try { return run(request); }
  catch (error) {
    if (!(error instanceof NoteError)) throw error;
    return { error: error.code };
  }
})));
