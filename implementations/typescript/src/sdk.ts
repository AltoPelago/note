import start, { Handle, wire_tree } from './wasm/note.js';

export type Profile = 'performance' | 'compact';
export type Field = null | string | boolean | NoteNode | readonly Field[];
export type NoteNode = readonly [tag: number, ...fields: Field[]];
export type DocumentTree = readonly [1, NoteNode | null, readonly NoteNode[]];

export interface Limits {
  fileBytes?: number;
  payloadBytes?: number;
  records?: number;
  listItems?: number;
  depth?: number;
}

export class NoteError extends Error {
  constructor(readonly code: string) {
    super('Note: ' + code);
    this.name = 'NoteError';
  }
}

let ready = false;
let pending: Promise<void> | undefined;

export function initialize(load: () => Promise<Uint8Array<ArrayBuffer> | undefined>): Promise<void> {
  return pending ??= load().then(async bytes => {
    if (bytes) await start({ module_or_path: bytes });
    else await start();
    ready = true;
  }).catch(error => {
    pending = undefined;
    throw error;
  });
}

function budgets(options: Limits): Uint32Array {
  if (!ready) throw new NoteError('not_initialized');
  const { fileBytes = 32 << 20, payloadBytes = 32 << 20, records = 250_000,
    listItems = 500_000, depth = 64 } = options;
  const values = [fileBytes, payloadBytes, records, listItems, depth];
  if (values.some(n => !Number.isInteger(n) || n < 0 || n > 0xffffffff)) {
    throw new NoteError('limit');
  }
  return Uint32Array.from(values);
}

// The intrinsic getter recognizes foreign realms and ignores a spoofed tag.
const typedArrayTag = Object.getOwnPropertyDescriptor(
  Object.getPrototypeOf(Uint8Array.prototype), Symbol.toStringTag,
)!.get!;

function input(bytes: Uint8Array, options: Limits): Uint32Array {
  const limits = budgets(options);
  if (typedArrayTag.call(bytes) !== 'Uint8Array') throw new NoteError('shape');
  if (bytes.byteLength > limits[0]) throw new NoteError('limit');
  return limits;
}

function invoke<T>(operation: () => T): T {
  try {
    return operation();
  } catch (error) {
    if (typeof error === 'string') throw new NoteError(error);
    throw error;
  }
}

/** Read positional syntax only. The result may violate document rules. */
export function decodeWire(bytes: Uint8Array, options: Limits = {}): {
  profile: Profile; tree: DocumentTree;
} {
  const limits = input(bytes, options);
  const tree = invoke(() => wire_tree(bytes, limits)) as DocumentTree;
  return { profile: bytes[12] === 1 ? 'performance' : 'compact', tree };
}

const interchangeBytes = 1 << 20;

function sourceLimits(text: string, options: Limits): Uint32Array {
  const limits = budgets(options);
  if (typeof text !== 'string') throw new NoteError('shape');
  if (text.length > interchangeBytes) throw new NoteError('limit');
  // Reject unpaired surrogates before the UTF-8 encoder can substitute U+FFFD.
  if (/[\uD800-\uDFFF]/u.test(text)) throw new NoteError('utf8');
  return limits;
}

/** Owns a retained Rust document. Call dispose() when finished. */
export class Note {
  #handle?: Handle;
  private constructor(handle: Handle) {
    this.#handle = handle;
  }

  static decode(bytes: Uint8Array, options: Limits = {}): Note {
    const limits = input(bytes, options);
    return new Note(invoke(() => Handle.open(bytes, limits)));
  }

  static fromTree(tree: DocumentTree, options: Limits = {}): Note {
    const limits = budgets(options);
    return new Note(invoke(() => Handle.create(tree, limits)));
  }

  static fromAeon(text: string, options: Limits = {}): Note {
    const limits = sourceLimits(text, options);
    return new Note(invoke(() => Handle.from_aeon(text, limits)));
  }

  static fromTelex(text: string, options: Limits = {}): Note {
    const limits = sourceLimits(text, options);
    return new Note(invoke(() => Handle.from_telex(text, limits)));
  }

  static fromFilm(bytes: Uint8Array, options: Limits = {}): Note {
    const limits = budgets(options);
    if (typedArrayTag.call(bytes) !== 'Uint8Array') throw new NoteError('shape');
    if (bytes.byteLength > interchangeBytes) throw new NoteError('limit');
    return new Note(invoke(() => Handle.from_film(bytes, limits)));
  }

  toAeon(): string {
    return invoke(() => this.#live().to_aeon());
  }

  toTelex(): string {
    return invoke(() => this.#live().to_telex());
  }

  toFilm(): Uint8Array {
    return invoke(() => this.#live().to_film());
  }

  #live(): Handle {
    if (!this.#handle) throw new NoteError('disposed');
    return this.#handle;
  }

  get profile(): Profile {
    return this.#live().profile() === 1 ? 'performance' : 'compact';
  }

  /** Create a detached snapshot in the portable fixture representation. */
  toTree(): DocumentTree {
    return invoke(() => this.#live().tree());
  }

  encode(profile: Profile = this.profile): Uint8Array {
    if (profile !== 'performance' && profile !== 'compact') throw new NoteError('profile');
    return invoke(() => this.#live().encode(profile === 'performance' ? 1 : 2));
  }

  equals(other: Note): boolean {
    return invoke(() => this.#live().equals(other.#live()));
  }

  dispose(): void {
    this.#handle?.free();
    this.#handle = undefined;
  }
}
