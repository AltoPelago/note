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
[supported subset](https://github.com/AltoPelago/note/blob/v1.0/specifications/interoperability.md).
Handle unsupported, lossy and limit errors. The adapter caps input, output
and retained payload at 1 MiB. Source formatting and comments are not retained.
