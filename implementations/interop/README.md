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
[current Telex mapping](../../specifications/interoperability-cutover.md).
Handle unsupported, lossy and limit errors. The adapter caps input, output
and retained payload at 1 MiB. Source formatting and comments are not retained.

## Canonical AES header Telex

`from_telex` and `to_telex` use the canonical header mapping and emit or
require `projection=aeon.document.v1`. This is a breaking change for Telex
header addresses. `from_telex_canonical(input, &context, limits)` additionally
lets callers supply trusted route pins: set both mapping revisions to
`CANONICAL_HEADER_MAPPING_REVISION` and `require_document_projection: true`.
The adapter uses the exact merged AES provider revision pinned in `Cargo.toml`,
validates the canonical Telex stream, checks Note reconstruction and the
reverse projection. `from_film` and `to_film` retain their current mapping.

The bytes `header=$.["aeon:version"]` are valid as a literal canonical header
member and as the historical address for `version`. The route pin is therefore
trusted configuration, not a value inferred from Telex. Note continues to
reject canonical documents outside its representable interchange subset.
This candidate uses a Git-pinned AES provider because the canonical mapping is
not in the released `altopelago-aes-telex` crate. It is not a publishable Note
interop release until the provider is published and the dependency is pinned
to that release.
