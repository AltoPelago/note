import { readFile } from 'node:fs/promises';
import { initialize } from './sdk.js';
export { Note, NoteError, decodeWire } from './sdk.js';
export type { Profile, Limits, Field, NoteNode, DocumentTree } from './sdk.js';

export function init(): Promise<void> {
  return initialize(async () => readFile(new URL('./wasm/note_bg.wasm', import.meta.url)));
}
