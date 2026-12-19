import { initialize } from './sdk.js';
export { Note, NoteError, decodeWire } from './sdk.js';
export type { Profile, Limits, Field, NoteNode, DocumentTree } from './sdk.js';

export function init(): Promise<void> {
  return initialize(async () => undefined);
}
