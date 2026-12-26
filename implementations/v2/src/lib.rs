//! Development interchange for Note 2.0, built against matching AEON and AES providers.
#[path = "../../interop/src/render.rs"]
mod render;
#[path = "../../interop/src/source.rs"]
mod source;

use aeon_core::{
    SourcePlane,
    header_prose::{self, Inspection, Record as Event, tokenize},
};
use aes_telex::{
    AEON_DOCUMENT_PROJECTION, COMPLETE_AES_PROFILE, TelexLimits, TelexRecord,
    film::{FilmLimits, FilmStream},
    v2::{self, Nodes},
};
use note_core::{Field as F, Limits, Profile, Record, Tag};
use std::collections::HashMap;

include!("../../interop/src/common.rs");
const WRAPPER: &str = ":aeon";
const REVISED: bool = true;

fn extension(value: &aeon_core::Value) -> Result<F> {
    match value {
        aeon_core::Value::ProseLiteral { value } => Ok(scalar(note_core::PROSE, value)),
        _ => Err(Error::Unsupported),
    }
}

fn tree(doc: &Inspection, limits: Limits) -> Result<Record> {
    doc.aeos_gate().map_err(|_| Error::Aeon)?;
    let root = source::convert(doc.bindings())?;
    check(&root, limits)?;
    Ok(root)
}

pub fn from_aeon(input: &str, limits: Limits) -> Result<Record> {
    bounded(input.len())?;
    check_expansion(input)?;
    tree(&header_prose::inspect(input, options()), limits)
}

fn budget() -> TelexLimits {
    TelexLimits {
        max_input_bytes: MAX_BYTES,
        max_events: 8192,
        max_path_depth: 48,
        max_value_nesting_depth: 24,
        max_decoded_payload_bytes: MAX_BYTES,
        ..Default::default()
    }
}
fn physical() -> FilmLimits {
    FilmLimits {
        max_input_bytes: MAX_BYTES,
        max_field_bytes: MAX_BYTES,
        max_buffered_bytes: MAX_BYTES,
        max_record_bytes: MAX_BYTES,
    }
}

fn field(plane: SourcePlane) -> &'static str {
    if plane == SourcePlane::Header {
        "header"
    } else {
        "path"
    }
}

// Map selectors, never string-replace a tag or a prefix inside a literal key.
// Current AEON has a single node head. Its metadata belongs on that head.
fn project(doc: &Inspection, document: bool) -> Result<FilmStream> {
    let events = doc.project_document().map_err(|_| Error::Aeon)?;
    let mut records = Vec::new();
    let mut paths = HashMap::new();
    // An AEON reference selects the node itself, while a child selector
    // starts at its synthetic head. Keep both locations for each body node.
    let mut targets = HashMap::new();
    for mut e in events {
        if !document && e.plane == SourcePlane::Header {
            return Err(Error::Lossy);
        }
        let (parent, _) = e.address_tail().ok_or(Error::Lossy)?;
        let mut path = if parent == "$" {
            e.address.clone()
        } else {
            format!(
                "{}{}",
                paths
                    .get(&(e.plane, parent.to_owned()))
                    .ok_or(Error::Lossy)?,
                &e.address[parent.len()..]
            )
        };
        if e.plane == SourcePlane::Body {
            targets.insert(e.address.clone(), path.clone());
        }
        if matches!(e.kind.as_str(), "CloneReference" | "PointerReference") {
            let target = e.value.as_ref().ok_or(Error::Lossy)?;
            e.value = Some(targets.get(target).ok_or(Error::Lossy)?.clone());
        }
        let key = field(e.plane);
        let (kind, value) = if e.kind == "NodeLiteral" {
            records.push(TelexRecord::new(vec![
                (key.into(), path.clone()),
                ("kind".into(), e.kind),
            ]));
            path.push_str("[0]");
            (
                "NodeHead".to_owned(),
                Some(e.tag.ok_or(Error::Unsupported)?),
            )
        } else {
            (e.kind, e.value)
        };
        paths.insert((e.plane, e.address), path.clone());
        let mut fields = vec![(key.into(), path), ("kind".into(), kind)];
        if let Some(id) = e.identity {
            fields.push(("identity".into(), id));
        }
        if let Some(value) = value {
            fields.push(("value".into(), value));
        }
        records.push(match e.descriptor {
            Some(d) => TelexRecord::with_datatype(fields, d),
            None => TelexRecord::new(fields),
        });
    }
    let stream = FilmStream {
        profile: COMPLETE_AES_PROFILE.into(),
        profile_explicit: false,
        projection: document.then(|| AEON_DOCUMENT_PROJECTION.into()),
        projection_explicit: document,
        records,
    };
    v2::validate(&stream, Nodes::Indexed, &budget()).map_err(|_| Error::Lossy)?;
    Ok(stream)
}

impl From<header_prose::Failure> for Error {
    fn from(_: header_prose::Failure) -> Self {
        Self::Unsupported
    }
}

fn recover(s: &FilmStream, limits: Limits) -> Result<Record> {
    v2::validate(s, Nodes::Indexed, &budget()).map_err(|_| Error::Telex)?;
    if s.profile != COMPLETE_AES_PROFILE
        || s.projection
            .as_deref()
            .is_some_and(|p| p != AEON_DOCUMENT_PROJECTION)
    {
        return Err(Error::Unsupported);
    }
    let mut events = vec![];
    let mut paths = HashMap::new();
    let mut targets = HashMap::new();
    for r in &s.records {
        let plane = if r.contains("header") {
            SourcePlane::Header
        } else {
            SourcePlane::Body
        };
        let addr = r.get(field(plane)).ok_or(Error::Unsupported)?;
        let mut event = Event {
            plane,
            address: addr.into(),
            kind: r.get("kind").ok_or(Error::Unsupported)?.into(),
            tag: None,
            identity: r.get("identity").map(str::to_owned),
            descriptor: r.datatype().cloned(),
            value: r.get("value").map(str::to_owned),
        };
        let (parent, _) = event.address_tail().ok_or(Error::Unsupported)?;
        let mut mapped = if parent == "$" {
            "$".to_owned()
        } else {
            paths
                .get(&(plane, parent))
                .cloned()
                .ok_or(Error::Unsupported)?
        };
        if event.kind == "NodeHead" {
            if &addr[parent.len()..] != "[0]" {
                return Err(Error::Unsupported);
            }
            event.kind = "NodeLiteral".to_owned();
            event.tag = event.value.take();
        } else {
            mapped.push_str(&addr[parent.len()..]);
            // Only actual body occurrences are referenceable. Never fold
            // a reference to a synthetic head into a reference to its node.
            if plane == SourcePlane::Body {
                targets.insert(addr, mapped.clone());
            }
        }
        paths.insert((plane, addr), mapped.clone());
        if event.kind == "NodeLiteral" && event.tag.is_none() {
            continue;
        }
        event.address = mapped;
        events.push(event);
    }
    for event in &mut events {
        if matches!(event.kind.as_str(), "CloneReference" | "PointerReference") {
            let target = event.value.as_deref().ok_or(Error::Unsupported)?;
            event.value = Some(targets.get(target).ok_or(Error::Unsupported)?.clone());
        }
    }
    let doc =
        aeon_canonical::header_prose::reconstruct_document_checked(&events, options(), |source| {
            bounded(source.len())?;
            check_expansion(source)
        })?;
    let root = tree(&doc, limits)?;
    // Require exact record order, addresses, descriptors and values, ignoring
    // only in-memory ordering of named fields within a single record.
    let mut back = project(
        &header_prose::inspect(&to_aeon(&root, limits)?, options()),
        s.projection.is_some(),
    )?;
    back.profile_explicit = s.profile_explicit;
    if to_wire(&back)? != to_wire(s)? {
        return Err(Error::Lossy);
    }
    Ok(root)
}
fn to_wire(s: &FilmStream) -> Result<String> {
    v2::write_telex(s, Nodes::Indexed, &budget()).map_err(|_| Error::Telex)
}

pub fn from_events(s: &FilmStream, limits: Limits) -> Result<Record> {
    bounded(to_wire(s)?.len())?;
    recover(s, limits)
}
pub fn to_events(root: &Record, document: bool, limits: Limits) -> Result<FilmStream> {
    let text = to_aeon(root, limits)?;
    let stream = project(&header_prose::inspect(&text, options()), document)?;
    if from_events(&stream, limits)? != *root {
        return Err(Error::Lossy);
    }
    Ok(stream)
}
pub fn from_telex(text: &str, limits: Limits) -> Result<Record> {
    bounded(text.len())?;
    let stream = v2::read_telex(text, Nodes::Indexed, &budget()).map_err(|_| Error::Telex)?;
    recover(&stream, limits)
}
pub fn to_telex(root: &Record, limits: Limits) -> Result<String> {
    to_wire(&to_events(root, true, limits)?)
}
pub fn from_film(bytes: &[u8], limits: Limits) -> Result<Record> {
    bounded(bytes.len())?;
    let stream =
        v2::read_film(bytes, Nodes::Indexed, &physical(), &budget()).map_err(|_| Error::Film)?;
    recover(&stream, limits)
}
pub fn to_film(root: &Record, limits: Limits) -> Result<Vec<u8>> {
    v2::write_film(
        &to_events(root, true, limits)?,
        Nodes::Indexed,
        &physical(),
        &budget(),
    )
    .map_err(|_| Error::Film)
}
