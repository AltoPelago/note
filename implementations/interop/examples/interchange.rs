use note_core::{Limits, Profile, decode, encode};
use note_interop::*;

fn main() -> Result<(), Error> {
    let limits = Limits::default();
    let tree = from_aeon(
        include_str!("../../../conformance/interop/example.aeon"),
        limits,
    )?;
    let file = encode(&tree, Profile::Compact, limits)?;
    let doc = decode(&file, limits)?;
    let text = to_telex(&doc.root, limits)?;
    let bytes = to_film(&from_telex(&text, limits)?, limits)?;
    let source = to_aeon(&from_film(&bytes, limits)?, limits)?;
    assert_eq!(from_aeon(&source, limits)?, tree);
    print!("{source}");
    Ok(())
}
