# @altopelago/note

ES modules for Node 22+ and modern browsers with WebAssembly and
`String.prototype.isWellFormed`. The SDK retains documents in the Rust
core. Generated bindings are private. The package includes the compiled
WebAssembly module and TypeScript declarations.

```sh
npm install @altopelago/note@0.1.1
```

Run `npm ls @altopelago/note` in the consuming project to check the
installed version. When upgrading a browser deployment, replace the
JavaScript and WASM assets together from the same tarball.

Consumers need no Rust toolchain. Use Node 24 for repository tests and examples.

## Build and test

Install stable Rust and Node 24. From `implementations/typescript` in the repository run

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
npm ci
npm test
npm run test:browser
npm run test:package
```

The browser check uses installed Chrome or the executable in `CHROME_PATH`.
`npm run build` produces the package under `dist`. To try it in another
project, run `npm pack` here and install the resulting tarball there.

## Use

```ts
import { init, Note } from '@altopelago/note';

await init();
const doc = Note.fromTree([1, null, [[4, 'answer', null, 'number', [], [8, '42']]]]);
try {
  const bytes = doc.encode('compact');
  console.log(bytes.length);
} finally {
  doc.dispose();
}
```

The [round-trip example](https://github.com/AltoPelago/note/blob/v1.0/implementations/typescript/examples/roundtrip.ts) also demonstrates decoding
and equality. In a browser without a bundler, serve the complete `dist`
directory, import from `./browser.js` and serve `.wasm` as `application/wasm`.
The Node entry reads its own sibling WASM asset. Initialization is shared
within a module instance. Await it before using the synchronous API.

- `Note.decode(bytes, limits?)` validates one Uint8Array file and retains a
  document. `decodeWire(bytes, limits?)` returns a detached profile and tree
  after syntax checks only.
- `Note.fromTree(tree, limits?)` copies and validates a plain JSON data tree
  using the [positional fields](https://github.com/AltoPelago/note/blob/v1.0/specifications/note.md). Use dense
  arrays, integer tags, null for absence, booleans, strings, unsigned
  decimal strings for u64 and nonempty lowercase hex for bytes. Accessors,
  proxies and concurrently mutated input are outside the API.
- `doc.profile` is the original profile or `performance` for new trees.
  `doc.encode(profile?)` returns independent bytes, defaulting to that
  profile. Rewrites omit optional sections. `doc.equals(other)` compares
  retained content across profiles. `doc.toTree()` copies the full tree.
- Call `dispose()` on each document. It is idempotent. Subsequent reads
  throw `NoteError` with code `disposed`. Codec errors expose lowercase
  Rust error names in `code`. Initialization failures propagate loader errors.

Limits are nonnegative u32 values. Defaults are 32 MiB for each of
`fileBytes` and `payloadBytes`, 250,000 `records`, 500,000 cumulative
`listItems` and `depth` 64 (hard ceiling, root zero). File size is checked
before input transfer and on output. Tree admission charges records, list
elements and string/binary content during conversion. The core then checks
the complete positional size. A newly created tree has no file until
encoded. Budgets apply per operation and remain on the handle for writes.
They do not bound total memory across documents, caller inputs, temporary
copies or exported snapshots.

## Interchange

After `await init()`, call `Note.fromAeon(text, limits?)`,
`Note.fromTelex(text, limits?)` or `Note.fromFilm(bytes, limits?)`.
Each returns an owned document with the performance profile. Dispose of
it like a decoded file. `doc.toAeon()` and `doc.toTelex()` return strings.
`doc.toFilm()` returns a fresh Uint8Array. From the repository SDK directory run `node examples/interchange.ts`
after building.

The [interchange profile](https://github.com/AltoPelago/note/blob/v1.0/specifications/interoperability.md) defines
a restricted subset with a 1 MiB cap. `fileBytes` still governs .note files
only. Handle `NoteError` on both import and export. Conversion codes include
`aeon`, `telex`, `film`, `unsupported`, `lossy` and `limit`.
