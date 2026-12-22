# altopelago-note-interop

Lossless AEON, Telex and Film adapters for [Note 1.0](https://github.com/AltoPelago/note/blob/v1.0/specifications/1.0.md).
Use the core alone for file reading and writing. For adapters, the Cargo
dependencies for this release are

```toml
[dependencies]
altopelago-note-core = "0.1.1"
altopelago-note-interop = "0.1.1"
```

Interop pins its core dependency to the exact matching release. Update
both crates together and check the resolved pair with
`cargo tree -p altopelago-note-interop`.

```rust
use note_core::{Limits, Profile, encode};
use note_interop::{from_aeon, from_film, to_film};

fn main() -> Result<(), note_interop::Error> {
    let limits = Limits::default();
    let root = from_aeon("answer:number = 42", limits)?;
    let bytes = encode(&root, Profile::Compact, limits)?;
    let film = to_film(&root, limits)?;
    assert_eq!(from_film(&film, limits)?, root);
    println!("{} Note bytes", bytes.len());
    Ok(())
}
```

Conversions can fail for valid documents outside the
[supported subset](../../specifications/interoperability.md) and the
[current Telex and Film mapping](../../specifications/interoperability-cutover.md).
Handle unsupported, lossy and limit errors. The adapter caps input, output
and retained payload at 1 MiB. Source formatting and comments are not retained.

## Canonical AES headers

`from_telex`, `to_telex`, `from_film` and `to_film` use the canonical
mapping from `altopelago-aes-telex` 0.5.0. Telex requires the document
projection. Film preserves body-only framing for documents without a header.
`from_telex_canonical(input, &context, limits)` lets callers supply trusted
route pins. Set both mapping revisions to `CANONICAL_HEADER_MAPPING_REVISION`
and `require_document_projection: true`.

The record `header=$.["aeon:version"]` names a literal member, distinct
from `header=$.version`. Migrate historical files using known provenance.
The adapter retains a private conversion for the pinned AEON 0.19 source
compiler and verifies reconstruction by reverse projection. It never
selects an input mapping from the spelling of a key.
