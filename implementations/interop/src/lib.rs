//! Checked semantic adapters. The core stays independent of AEON and AES.
mod render;
mod source;
mod transport;

pub use aes_cutover::header_cutover::{
    CANONICAL_HEADER_MAPPING_REVISION, Context as HeaderMappingContext,
};
use note_core::{Field as F, Limits, Profile, Record, Tag};
pub use transport::{from_film, from_telex, from_telex_canonical, to_film, to_telex};

/// Maximum external source or transport size per conversion.
pub const MAX_BYTES: usize = 1 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Limit,
    Aeon,
    Telex,
    Film,
    Unsupported,
    Lossy,
    Note(note_core::Error),
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Note interchange: {self:?}")
    }
}
impl std::error::Error for Error {}
impl From<note_core::Error> for Error {
    fn from(e: note_core::Error) -> Self {
        if e == note_core::Error::Limit {
            Self::Limit
        } else {
            Self::Note(e)
        }
    }
}
type Result<T> = std::result::Result<T, Error>;

fn bounded(len: usize) -> Result<()> {
    if len > MAX_BYTES {
        Err(Error::Limit)
    } else {
        Ok(())
    }
}
fn options() -> aeon_core::CompileOptions {
    aeon_core::CompileOptions {
        max_input_bytes: Some(MAX_BYTES),
        max_events: Some(8192),
        max_value_nesting_depth: Some(24),
        max_nesting_depth: 48,
        max_path_depth: 48,
        shallow_event_values: true,
        ..Default::default()
    }
}
fn check(root: &Record, mut limits: Limits) -> Result<()> {
    // Conversion doesn't request a particular Note storage representation.
    limits.file_bytes = usize::MAX;
    limits.payload_bytes = limits.payload_bytes.min(MAX_BYTES);
    note_core::encode(root, Profile::Performance, limits)?;
    Ok(())
}

// Both compile and parse_document materialize full paths before enforcing
// their event limits. Bound potential fan-out using the provider lexer first.
// Count even punctuation and take the widest possible set of ancestor names,
// without needing to duplicate the parser or predict actual descendant counts.
fn check_expansion(input: &str) -> Result<()> {
    use aeon_core::TokenKind::*;
    let lexed = aeon_core::tokenize(input, Default::default());
    if !lexed.errors.is_empty() {
        return Err(Error::Aeon);
    }
    let tokens = &lexed.tokens;
    if tokens.len() > 32768 {
        return Err(Error::Limit);
    }
    let mut widths = Vec::new();
    for (i, token) in tokens.iter().enumerate() {
        // Skip large literal strings that cannot name a binding or node.
        if token.kind == Identifier
            || (token.kind == String
                && ((i > 0 && tokens[i - 1].kind == LeftAngle)
                    || matches!(
                        tokens.get(i + 1).map(|t| t.kind),
                        Some(Equals | At | Colon | StructuralIdentity)
                    )))
        {
            widths.push(token.text.len());
        }
    }
    widths.sort_unstable_by(|a, b| b.cmp(a));
    let width = 32 + widths.iter().take(48).sum::<usize>();
    if tokens.len() > (8 << 20) / width {
        return Err(Error::Limit);
    }
    Ok(())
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

/// Emit source only when recompilation recovers the exact retained tree.
pub fn to_aeon(root: &Record, limits: Limits) -> Result<String> {
    check(root, limits)?;
    let text = render::source(root)?;
    bounded(text.len())?;
    if from_aeon(&text, limits).map_err(|e| if e == Error::Aeon { Error::Lossy } else { e })?
        != *root
    {
        return Err(Error::Lossy);
    }
    Ok(text)
}

fn node(tag: Tag, fields: Vec<F>) -> F {
    Record::new(tag, fields).into()
}
fn scalar(tag: Tag, s: &str) -> F {
    node(tag, vec![s.into()])
}
fn opt(s: Option<&str>) -> F {
    s.map_or(F::Absent, F::from)
}
fn list<T>(items: &[T], f: impl FnMut(&T) -> Result<F>) -> Result<F> {
    Ok(F::List(items.iter().map(f).collect::<Result<_>>()?))
}
