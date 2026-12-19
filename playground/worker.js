import { Note, NoteError, init } from './sdk/browser.js';

const ready = init();
const limits = { fileBytes: 1 << 20, payloadBytes: 1 << 20, records: 8192, listItems: 16384 };
const readers = { aeon: Note.fromAeon, telex: Note.fromTelex, film: Note.fromFilm, note: Note.decode };

function read(format, source) {
  if (format === 'film' || format === 'note') {
    const hex = source.replace(/\s/g, '');
    if (hex.length % 2 || /[^a-f0-9]/i.test(hex)) throw new NoteError('hex');
    if (hex.length > 131072) throw new NoteError('limit');
    const bytes = new Uint8Array(hex.length / 2);
    for (let i = 0; i < bytes.length; i++) bytes[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
    return readers[format](bytes, limits);
  }
  if (new TextEncoder().encode(source).length > 65536) throw new NoteError('limit');
  return readers[format](source, limits);
}

// A comparison profile can exceed its file budget even when the selected
// output fits. Keep these refusals separate from input validation.
function encode(doc, profile) {
  try {
    return { data: doc.encode(profile) };
  } catch (e) {
    if (!(e instanceof NoteError)) throw e;
    return { error: e.code };
  }
}

function convert({ format, source, profile, target }) {
  const doc = read(format, source);
  try {
    const performance = encode(doc, 'performance');
    const compact = encode(doc, 'compact');
    const note = profile === 'compact' ? compact : performance;
    const result = { performance: performance.data?.length, compact: compact.data?.length,
      original: doc.profile, header: note.data?.slice(0, 48) };
    try {
      switch (target) {
        case 'note':
          result.output = note.data;
          result.exportError = note.error;
          break;
        case 'aeon': result.output = doc.toAeon(); break;
        case 'telex': result.output = doc.toTelex(); break;
        case 'film': result.output = doc.toFilm(); break;
        case 'tree': result.output = JSON.stringify(doc.toTree(), null, 2); break;
      }
    } catch (e) {
      if (!(e instanceof NoteError)) throw e;
      result.exportError = e.code;
    }
    return result;
  } finally {
    doc.dispose();
  }
}

self.onmessage = async ({ data }) => {
  try {
    await ready;
    self.postMessage(convert(data));
  } catch (e) {
    self.postMessage({ error: e instanceof NoteError ? e.code : 'runtime' });
  }
};
