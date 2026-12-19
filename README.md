# Note 1.0

**Frozen file standard** · [Release definition](specifications/1.0.md) · [SHA-256 manifest](specifications/1.0.sha256)

Note (`.note`) stores a retained binary AEON document. Both storage profiles
preserve the same ordered records, including the header, types, attributes,
references and literal families. A reader can open the file without replaying
an AES stream. Source layout and comments are outside this contract.

[Open the Note playground](https://altopelago.github.io/note/) to edit, inspect
and convert files in your browser. Documents stay on your device.
You can also [run it locally](playground/README.md#run-locally).

Start with the [wire specification](specifications/note.md), [document semantics](specifications/document.md)
and [wire vectors](conformance/vectors.json). Run the tests from the
repository root with Node.js 22 or 24 and no dependencies.

```sh
node --test conformance/*.test.mjs
```

The [document suite](conformance/documents.json) checks record roles,
ordered metadata, binary ownership and exact output for both base writers.
Its positive trees exercise all 51 tags. Golden files were constructed with
a separate Python encoder. The JavaScript reader and writer are test helpers
for small trusted fixtures. Source and query-language validation belong to
the adapters.

Each wire vector contains
a complete file in hexadecimal and either an expected profile and record tree
or an error category. Arrays start with a numeric tag followed by positional
fields. Lists are arrays, absent fields are null, binary fields are lowercase
hex and u64 fields are decimal strings. Error labels are local to the tests.
The two empty-document vectors and `literal-129-writer` pin deterministic
writer bytes. `literal-129-reader` exercises a different valid partition.

## Implementation packages

SDK 0.1.1 is a packaging release for the frozen Note 1.0 format.
It prepares trusted publishing from GitHub Actions and adds checks on
installed package metadata. Public APIs and file bytes are unchanged
from 0.1.0. Existing files need no migration. See the
[package checks and trusted publishing instructions](packaging/README.md).

| Registry | Distribution | Import |
| --- | --- | --- |
| crates.io | [altopelago-note-core](implementations/rust) | `note_core` |
| crates.io | [altopelago-note-interop](implementations/interop) | `note_interop` |
| npm | [@altopelago/note](implementations/typescript) | `@altopelago/note` |
| PyPI | [altopelago-note](implementations/python) | `altopelago.note` |

## Rust core

[The Rust crate](implementations/rust/README.md) reads and writes Note files
without runtime dependencies. From `implementations/rust` run
`cargo test --locked` and `cargo run --locked --example roundtrip`.

## TypeScript and WebAssembly

The [TypeScript SDK](implementations/typescript/README.md) uses the same
Rust codec in Node and browsers. It reads and writes files, constructs
documents from positional trees and retains them in WASM until disposal.
See the [example](implementations/typescript/examples/roundtrip.ts).

## Python

The [native Python bindings](implementations/python/README.md) expose the
same Rust core and adapters as `altopelago.note` on CPython 3.12–3.14.
See the [file and interchange example](implementations/python/examples/roundtrip.py).

## Interoperability

The [Rust adapters](implementations/interop), Python bindings and TypeScript SDK import and
export AEON source, Telex text and Film bytes. See the [supported subset and
limits](specifications/interoperability.md) and the [TypeScript example](implementations/typescript/examples/interchange.ts).
From `implementations/interop` run `cargo test --locked` and
`cargo run --locked --example interchange`.

## Qualification

The [qualification suite](conformance/qualification) exchanges both file profiles
and AEON, Telex and Film outputs across Rust, Python, Node and Chromium.
The [1.0 compatibility review](specifications/compatibility.md) records what
readers must accept, what survives a rewrite and what remains outside the
file contract. The freeze covers the file format and document semantics.
Implementation packages have independent versions.

The wire specification adapts the MIT-licensed BAEON v0.1 positional format and
compact algorithm. Note has a distinct signature and version. A BAEON file
cannot be migrated by changing its extension.
