//! Standalone Note 1.0 and opt-in [v2] codecs. See the repository specification for field order.
//! Use [decode] for documents. [decode_wire] only checks positional syntax.
mod envelope;
mod model;
mod positional;
mod roles;
pub mod v2;

pub use model::{Field, Record, Tag};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Profile {
    Performance = 1,
    Compact = 2,
}

/// Equality compares the retained tree. Compare `profile` separately for storage identity.
#[derive(Debug, Clone)]
pub struct Document {
    pub profile: Profile,
    pub root: Record,
}

impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        self.root == other.root
    }
}
impl Eq for Document {}

/// Per-operation budgets. Depth counts record edges, with the root at zero.
/// The codec caps depth at 64 even when callers supply a higher limit.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub file_bytes: usize,
    pub payload_bytes: usize,
    pub records: usize,
    pub list_items: usize,
    pub depth: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            file_bytes: 32 << 20,
            payload_bytes: 32 << 20,
            records: 250_000,
            list_items: 500_000,
            depth: 64,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    Limit,
    Truncated,
    Magic,
    Version,
    Profile,
    Reserved,
    Size,
    Directory,
    Required,
    Range,
    Coverage,
    Compact,
    Distance,
    Flag,
    Varint,
    Utf8,
    Binary,
    Tag,
    Trailing,
    Document,
    Header,
    Object,
    Reference,
    Shape,
    Role,
    Duplicate,
    Datatype,
    Mode,
    Kind,
    Root,
    Canonical,
}
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Note codec error: {self:?}")
    }
}
impl std::error::Error for Error {}
type Result<T> = std::result::Result<T, Error>;

/// Check the envelope, expand the selected profile and parse the positional tree.
/// A successful result may still violate document semantics.
pub fn decode_wire(file: &[u8], limits: Limits) -> Result<Document> {
    let (profile, raw) = envelope::open(file, limits, 1)?;
    let root = positional::parse(&raw, limits)?;
    Ok(Document { profile, root })
}

/// Decode one complete file and enforce the retained document contract.
pub fn decode(file: &[u8], limits: Limits) -> Result<Document> {
    let doc = decode_wire(file, limits)?;
    roles::validate(&doc.root)?;
    Ok(doc)
}

/// Validate an owned tree and emit deterministic single-section bytes.
/// Rewriting a file discards optional extension sections.
pub fn encode(root: &Record, profile: Profile, limits: Limits) -> Result<Vec<u8>> {
    let mut staging = limits;
    staging.payload_bytes = staging
        .payload_bytes
        .min(envelope::staging_limit(profile, limits.file_bytes));
    let raw = positional::serialize(root, staging)?;
    roles::validate(root)?;
    envelope::wrap(raw, profile, limits, 1)
}
