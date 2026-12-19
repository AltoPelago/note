import { initialize } from './sdk.js';
export { Note, NoteError, decodeWire } from './sdk.js';
export function init() {
    return initialize(async () => undefined);
}
