# Note

Note (`.note`) stores a retained binary AEON document. Both storage profiles
preserve the same ordered records, including the header, types, attributes,
references and literal families. A reader can open the file without replaying
an AES stream. Source layout and comments are outside this contract.

Start with the [wire draft](specifications/note.md) and
[conformance vectors](conformance/vectors.json). Run the tests from the
repository root with Node.js 22 or 24 and no dependencies.

```sh
node --test conformance/wire.test.mjs
```

The first milestone covers framing, positional syntax and compact expansion.
The test decoder is an independent check on the vectors. Passing this subset
does not establish full document or writer conformance. Each vector contains
a complete file in hexadecimal and either an expected profile and record tree
or an error category. Arrays start with a numeric tag followed by positional
fields. Lists are arrays, absent fields are null, binary fields are lowercase
hex and u64 fields are decimal strings. Error labels are local to the tests.
The two empty-document vectors and `literal-129-writer` pin deterministic
writer bytes. `literal-129-reader` exercises a different valid partition.

## Roadmap

- Build one production Rust codec and expose it through WASM to a TypeScript SDK.
- Add bidirectional AEON, Telex and Film adapters, examples and a playground.
- Expand coverage to document semantics, all tags, writer selection and
  cross-runtime tests before freezing the standard. Python bindings can follow.

The wire draft adapts the MIT-licensed BAEON v0.1 positional format and
compact algorithm. Note has a distinct signature and version. A BAEON file
cannot be migrated by changing its extension.
