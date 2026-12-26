//! Note 2.0. Choose this edition before reading or writing a document.
//! Tag 30 carries established prose in this edition. Version 1 retains
//! its original interpretation and never accepts a version 2 envelope.

use crate::{Error, Field, Limits, Profile, Record, Result, Tag, envelope, positional, roles};

/// A validated 2.0 document. Encoding rechecks the tree after any edits.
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

/// Edition-specific spelling of positional tag 30.
pub const PROSE: Tag = Tag::Trimtick;

// A fixed point has LF separators, no blank edges or whitespace-only
// interior lines, and no common leading space or tab on nonblank lines.
fn fixed(text: &str) -> bool {
    if text.is_empty() {
        return true;
    }
    if text.contains('\r') || text.starts_with('\n') || text.ends_with('\n') {
        return false;
    }
    let mut common = text.as_bytes().first().copied();
    for line in text.split('\n').filter(|line| !line.is_empty()) {
        if line.trim_matches([' ', '\t']).is_empty() {
            return false;
        }
        if line.as_bytes().first().copied() != common {
            common = None;
        }
    }
    !matches!(common, Some(b' ' | b'\t'))
}

// Call only after positional validation has checked arities and budgets.
fn edition(record: &Record) -> Result<()> {
    match record.tag {
        Tag::Header if matches!(&record.fields[0], Field::List(fields) if fields.is_empty()) => {
            return Err(Error::Document);
        }
        PROSE if !matches!(&record.fields[0], Field::Text(text) if fixed(text)) => {
            return Err(Error::Document);
        }
        _ => {}
    }
    fn visit(field: &Field) -> Result<()> {
        match field {
            Field::Node(child) => edition(child),
            Field::List(items) => items.iter().try_for_each(visit),
            _ => Ok(()),
        }
    }
    record.fields.iter().try_for_each(visit)
}

fn check(root: &Record) -> Result<()> {
    roles::validate(root)?;
    edition(root)
}

/// Decode a complete performance or compact file. No fallback to 1.0.
pub fn decode(file: &[u8], limits: Limits) -> Result<Document> {
    let doc = decode_wire(file, limits)?;
    check(&doc.root)?;
    Ok(doc)
}

/// Positional syntax only. Use decode for document validity.
pub fn decode_wire(file: &[u8], limits: Limits) -> Result<Document> {
    let (profile, raw) = envelope::open(file, limits, 2)?;
    let root = positional::parse(&raw, limits)?;
    Ok(Document { profile, root })
}

/// Check a caller-provided tree, including shape and resource budgets.
pub fn validate(root: &Record, limits: Limits) -> Result<()> {
    positional::serialize(root, limits)?;
    check(root)
}

/// Produce deterministic single-section bytes only after document validation.
pub fn encode(root: &Record, profile: Profile, limits: Limits) -> Result<Vec<u8>> {
    let mut staging = limits;
    staging.payload_bytes = staging
        .payload_bytes
        .min(envelope::staging_limit(profile, limits.file_bytes));
    let raw = positional::serialize(root, staging)?;
    check(root)?;
    envelope::wrap(raw, profile, limits, 2)
}
