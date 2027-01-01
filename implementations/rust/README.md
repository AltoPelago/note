# altopelago-note-core

This standalone Rust storage candidate supports Note 1.0 at the crate root
and Note 2.0 in `note_core::v2`. The default operations retain the
[Note 1.0 wire](https://github.com/AltoPelago/note/blob/v1.0/specifications/note.md)
and [document](https://github.com/AltoPelago/note/blob/v1.0/specifications/document.md) specifications. The crate has no
runtime dependencies. Tests use serde_json to consume the repository fixtures.
The crate API is versioned independently of the standard.

```toml
[dependencies]
altopelago-note-core = "=0.2.0-rc.1"
```

Use `cargo tree -i altopelago-note-core` in the consuming project to
check the resolved version. Select the edition before reading or writing.
Use `note_core::v2::{decode, validate, encode}` for Note 2.0 in either
storage profile. A present header requires at least one field.
`Tag::String` (12) preserves ordinary text and `v2::PROSE` (30) requires
already normalized prose. Readers reject the other edition's version pair.

The candidate contains storage only. AEON, Events, Telex and Film conversions
and generated bindings are outside this release. Projects using
`altopelago-note-interop` 0.1.1 for Note 1.0 should keep the matching
core 0.1.1. The two core versions have distinct Rust types.

Run these commands from `implementations/rust` in the repository with a current stable Rust toolchain.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo run --locked --example roundtrip
```

The shipped `examples/roundtrip.rs` checks both editions and storage
profiles, including header strings and prose in Note 2.0. Use `decode` for normal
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
