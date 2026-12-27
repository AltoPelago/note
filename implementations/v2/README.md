# Note 2.0 development target

Use the `note_core::v2` module for the standalone codec. It offers `decode`,
`validate` and `encode` for performance and compact storage. `decode_wire`
checks positional syntax only. The default Note 1.0 codec stays separate.
Both reject the other edition's version pair. A present header must have a
field. Tag 30 (Rust `v2::PROSE`) retains normalized prose and tag 12 retains
ordinary strings. The reader and writer reject any non-fixed prose value.

The [regeneration examples](interop/) check both storage profiles, typed and untyped prose and revised header fields.

## Building the integrated target

This development workspace uses the matching AEON Core and canonical crates
(0.21.0) and AES Rust provider (0.5.0) from the I2 checkouts. Set
`AEON_ROOT` and `AES_ROOT` to their repository roots. These version numbers
alone do not identify the new APIs. `build.py` supplies the local Cargo
overrides to each invocation. It uses the existing native and WASM binding
sources, keeps all generated output in `target` and leaves released packages
untouched. No AEON or AES checkout is needed for the standalone codec.

Run here with Rust 1.93.1, the `wasm32-unknown-unknown` target,
`wasm-bindgen` 0.2.130, Node and Python 3.12–3.14. Select `test`, `adapter`,
`typescript` or `python` individually to build just that component.

```sh
(cd ../typescript && npm ci)
python3 -B build.py all
PYTHONPATH=target/python python3 -c 'from altopelago.note import Note; print(Note.from_aeon(":x=3").to_aeon())'
node --input-type=module -e 'import {init, Note} from "./target/typescript/index.js"; await init(); const n = Note.fromAeon(":x=3"); console.log(n.toAeon()); n.dispose()'
```

The 2.0 bindings retain the existing SDK methods. Select the edition at
build/import time. Both expose source import and expanded source export,
Note read and write, profile-independent equality, and complete indexed
Telex 2 and Film 2 conversion. These APIs use complete buffers.
Rust `from_events` accepts a complete body or document. `to_events` takes
a document-projection flag and fails on body-only export of a header.
Empty or multiple indexed heads are valid in portable AES but current AEON
cannot reproduce them. Reject unrepresentable conversions before returning
output. Recompilation checks ordered tree equality without canonical sorting.

## Verification

Set `AEONITE_CTS_ROOT` to the `cts` directory in
`5f76945c5929a312e8d2ee7d4a071c674c9d9132` and `AEONITE_SPECS_ROOT` to
the specs checkout at `6ff3df3916ccb33beb8ad2a57982e69283674c77`.

```sh
python3 -B "$AEONITE_CTS_ROOT/../runners/run_downstream.py" --specs-root "$AEONITE_SPECS_ROOT" --lane note --sut target/debug/examples/note_cts
python3 -B tests/bindings.py
```

The experimental `cts.protocol.v2` target `note-header-prose-cts-v1-snapshot-0.1`
covers 226 cases in the Rust adapter. The separate binding check runs 74
read/write cases per endpoint, including invalid input. Each cell counts
actual Note reads across 13 documents and two storage profiles.

| Writer ↓ / reader → | Rust | Python native | TypeScript WASM |
| --- | --- | --- | --- |
| Rust | 26 | 26 | 26 |
| Python native | 26 | 26 | 26 |
| TypeScript WASM | 26 | 26 | 26 |

The bindings also exchange eight source-derived documents in each direction
via Telex 2 and Film 2. This checks 64 reads including same-runtime replay.
