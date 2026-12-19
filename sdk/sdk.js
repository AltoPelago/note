import start, { Handle, wire_tree } from './wasm/note.js';
export class NoteError extends Error {
    code;
    constructor(code) {
        super('Note: ' + code);
        this.code = code;
        this.name = 'NoteError';
    }
}
let ready = false;
let pending;
export function initialize(load) {
    return pending ??= load().then(async (bytes) => {
        if (bytes)
            await start({ module_or_path: bytes });
        else
            await start();
        ready = true;
    }).catch(error => {
        pending = undefined;
        throw error;
    });
}
function budgets(options) {
    if (!ready)
        throw new NoteError('not_initialized');
    const { fileBytes = 32 << 20, payloadBytes = 32 << 20, records = 250_000, listItems = 500_000, depth = 64 } = options;
    const values = [fileBytes, payloadBytes, records, listItems, depth];
    if (values.some(n => !Number.isInteger(n) || n < 0 || n > 0xffffffff)) {
        throw new NoteError('limit');
    }
    return Uint32Array.from(values);
}
// The intrinsic getter recognizes foreign realms and ignores a spoofed tag.
const typedArrayTag = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(Uint8Array.prototype), Symbol.toStringTag).get;
function input(bytes, options) {
    const limits = budgets(options);
    if (typedArrayTag.call(bytes) !== 'Uint8Array')
        throw new NoteError('shape');
    if (bytes.byteLength > limits[0])
        throw new NoteError('limit');
    return limits;
}
function invoke(operation) {
    try {
        return operation();
    }
    catch (error) {
        if (typeof error === 'string')
            throw new NoteError(error);
        throw error;
    }
}
/** Read positional syntax only. The result may violate document rules. */
export function decodeWire(bytes, options = {}) {
    const limits = input(bytes, options);
    const tree = invoke(() => wire_tree(bytes, limits));
    return { profile: bytes[12] === 1 ? 'performance' : 'compact', tree };
}
const interchangeBytes = 1 << 20;
function sourceLimits(text, options) {
    const limits = budgets(options);
    if (typeof text !== 'string')
        throw new NoteError('shape');
    if (text.length > interchangeBytes)
        throw new NoteError('limit');
    // Reject unpaired surrogates before the UTF-8 encoder can substitute U+FFFD.
    if (/[\uD800-\uDFFF]/u.test(text))
        throw new NoteError('utf8');
    return limits;
}
/** Owns a retained Rust document. Call dispose() when finished. */
export class Note {
    #handle;
    constructor(handle) {
        this.#handle = handle;
    }
    static decode(bytes, options = {}) {
        const limits = input(bytes, options);
        return new Note(invoke(() => Handle.open(bytes, limits)));
    }
    static fromTree(tree, options = {}) {
        const limits = budgets(options);
        return new Note(invoke(() => Handle.create(tree, limits)));
    }
    static fromAeon(text, options = {}) {
        const limits = sourceLimits(text, options);
        return new Note(invoke(() => Handle.from_aeon(text, limits)));
    }
    static fromTelex(text, options = {}) {
        const limits = sourceLimits(text, options);
        return new Note(invoke(() => Handle.from_telex(text, limits)));
    }
    static fromFilm(bytes, options = {}) {
        const limits = budgets(options);
        if (typedArrayTag.call(bytes) !== 'Uint8Array')
            throw new NoteError('shape');
        if (bytes.byteLength > interchangeBytes)
            throw new NoteError('limit');
        return new Note(invoke(() => Handle.from_film(bytes, limits)));
    }
    toAeon() {
        return invoke(() => this.#live().to_aeon());
    }
    toTelex() {
        return invoke(() => this.#live().to_telex());
    }
    toFilm() {
        return invoke(() => this.#live().to_film());
    }
    #live() {
        if (!this.#handle)
            throw new NoteError('disposed');
        return this.#handle;
    }
    get profile() {
        return this.#live().profile() === 1 ? 'performance' : 'compact';
    }
    /** Create a detached snapshot in the portable fixture representation. */
    toTree() {
        return invoke(() => this.#live().tree());
    }
    encode(profile = this.profile) {
        if (profile !== 'performance' && profile !== 'compact')
            throw new NoteError('profile');
        return invoke(() => this.#live().encode(profile === 'performance' ? 1 : 2));
    }
    equals(other) {
        return invoke(() => this.#live().equals(other.#live()));
    }
    dispose() {
        this.#handle?.free();
        this.#handle = undefined;
    }
}
