# Note

The [Rust storage candidate](implementations/rust) adds opt-in Note 2.0 via
`note_core::v2`. The [Note 2.0 adapters and bindings](implementations/v2/README.md)
remain private development targets. The published SDKs below use Note 1.0.

**[Note 1.0 file standard](https://github.com/AltoPelago/note/releases/tag/v1.0)** · [SDK 0.1.1 packages](#implementation-packages) · [Release definition](specifications/1.0.md) · [SHA-256 manifest](specifications/1.0.sha256)

Note (`.note`) stores a retained binary AEON document. Both storage profiles
preserve the same ordered records, including the header, types, attributes,
references and literal families. A reader can open the file without replaying
an AES stream. Source layout and comments are outside this contract.

[Open the Note playground](https://altopelago.github.io/note/) to edit, inspect
and convert files in your browser. Documents stay on your device.
You can also [run it locally](playground/README.md#run-locally).

[Query a Note file with SANSA](https://altopelago.github.io/note/sansa.html)
or try the sample catalog.

## Choosing a format

Use UTF-8 AEON for editable source, NEON for text with binary attachments
and Film for AES event replay. Choose Note when multiple readers need the
same typed document. In a local Rust measurement, opening 500 rows as
Compact Note took 0.76 ms versus 5.77 ms to import AEON into the same tree.
Compact reduced those repeated rows from 18,897 to 2,737 bytes, while
1,000 varying integers stayed smaller as AEON.
[Compare formats and reproduce the measurements](choosing-note.md).

## Maintaining the standard

Aeonite maintains the [Note 1.0 specifications](https://github.com/aeonite-org/aeonite-specs/tree/main/sources/note/v1)
and [conformance test suite](https://github.com/aeonite-org/aeonite-cts/tree/main/cts/note/v1).
Propose standard and CTS changes there. This repository maintains the SDKs,
adapters and playgrounds. Local specification and conformance files preserve
the frozen v1.0 release and support offline SDK testing. The original tag
and manifest remain unchanged.

## Implementation packages

[Note 1.0](specifications/1.0.md) defines the frozen `.note` file format.
The libraries follow a separate release cycle.
[SDK 0.1.1](https://github.com/AltoPelago/note/releases/tag/sdk-v0.1.1)
adds trusted publishing and package metadata checks. Public APIs and file bytes
are unchanged from SDK 0.1.0. Existing files need no migration.

| Library | Published package (0.1.1) | Import |
| --- | --- | --- |
| [Rust core](implementations/rust) | crates.io · [altopelago-note-core](https://crates.io/crates/altopelago-note-core/0.1.1) | `note_core` |
| [Rust adapters](implementations/interop) | crates.io · [altopelago-note-interop](https://crates.io/crates/altopelago-note-interop/0.1.1) | `note_interop` |
| [TypeScript + WebAssembly](implementations/typescript) | npm · [@altopelago/note](https://www.npmjs.com/package/@altopelago/note/v/0.1.1) | `@altopelago/note` |
| [Python](implementations/python) | PyPI · [altopelago-note](https://pypi.org/project/altopelago-note/0.1.1/) | `altopelago.note` |

See [package checks and trusted publishing](packaging/README.md) for release verification.

## Conformance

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
limits](specifications/interoperability.md), the [current Telex and Film mapping](specifications/interoperability-cutover.md)
and the [TypeScript example](implementations/typescript/examples/interchange.ts).
From `implementations/interop` run `cargo test --locked` and
`cargo run --locked --example interchange`.

Both transports use [canonical header addresses](implementations/interop/README.md#canonical-aes-headers).
Migrate historical streams before importing them. The frozen interchange
profile records the earlier mapping.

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
