# note-core

Standalone Rust implementation of the [Note wire](../../specifications/note.md)
and [document](../../specifications/document.md) specifications. The crate has no
runtime dependencies. Tests use serde_json to consume the repository fixtures.
The crate is unpublished and its API is versioned independently.

Run these commands from this directory with a current stable Rust toolchain.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example roundtrip
```

The [example](examples/roundtrip.rs) constructs an ordered binding, encodes it
in both profiles and checks the recovered document. Use `decode` for normal
reads. `decode_wire` checks positional syntax only and can yield trees that
`encode` rejects. Use `encode` to validate and write a complete document.
It omits unknown optional sections. Neither operation compiles AEON,
evaluates selectors or resolves references.

Each `Record` pairs a `Tag` with fields in wire order. Use `Field::Absent`
for a missing optional, the actual field for a present one, and
`Field::List` for each list layer. Text is UTF-8, indexes are u64 and binary
values use raw bytes. Native trees are checked for field shape and roles.
Keep caller-built trees within the depth budget, including for ordinary
Rust operations like cloning and dropping that happen outside the codec.

## Limits

Each operation starts with fresh budgets. Defaults allow 32 MiB each for
the complete file and uncompressed positional bytes, 250,000 records,
500,000 cumulative list elements (including groups) and depth 64 from root
zero. Depth 64 is a hard ceiling. Lower limits are supported. A resource
refusal returns `Error::Limit`. These are logical bounds, not a heap quota.
Callers supply already resident input. Allow memory for the owned tree,
temporary positional bytes, key sets and output. The compact writer also
uses 65,536 position slots. Encoding stages shape-checked positional data
before checking document roles and returns bytes only on success.
