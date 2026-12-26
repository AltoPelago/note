//! Checked semantic adapters. The core stays independent of AEON and AES.
mod render;
mod source;
mod transport;

pub use aes_cutover::header_cutover::{
    CANONICAL_HEADER_MAPPING_REVISION, Context as HeaderMappingContext,
};
use note_core::{Field as F, Limits, Profile, Record, Tag};
pub use transport::{from_film, from_telex, from_telex_canonical, to_film, to_telex};

include!("common.rs");
use aeon_core::tokenize;
const REVISED: bool = false;
const WRAPPER: &str = "aeon:header";
fn extension(_: &aeon_core::Value) -> Result<F> {
    Err(Error::Unsupported)
}

/// Compile AEON and retain its ordered, unflattened document.
pub fn from_aeon(input: &str, limits: Limits) -> Result<Record> {
    bounded(input.len())?;
    check_expansion(input)?;
    let options = options();
    if !aeon_core::compile(input, options.clone()).errors.is_empty() {
        return Err(Error::Aeon);
    }
    let bindings = aeon_core::parse_document(input, &aeon_core::AeonCompileLimits::from(&options))
        .map_err(|_| Error::Aeon)?;
    let root = source::convert(&bindings)?;
    check(&root, limits)?;
    Ok(root)
}
