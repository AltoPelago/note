use super::*;
use aeon_core::{CompileToTelexOptions, ExportTelexOptions, SansaSelector as S};
use aes_cutover::{film, header_cutover};
use aes_telex::{
    self as aes, AEON_DOCUMENT_PROJECTION, COMPLETE_AES_PROFILE, TelexLimits, TelexRecord,
};
use render::{metadata, name, quote};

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
fn cutover_budget() -> aes_cutover::TelexLimits {
    aes_cutover::TelexLimits {
        max_input_bytes: MAX_BYTES,
        max_events: 8192,
        max_path_depth: 48,
        max_value_nesting_depth: 24,
        max_decoded_payload_bytes: MAX_BYTES,
        ..Default::default()
    }
}
fn project(input: &str, headers: bool) -> Result<String> {
    let result = aeon_core::compile_to_telex(
        input,
        CompileToTelexOptions {
            compile: options(),
            telex: ExportTelexOptions {
                include_headers: headers,
                limits: budget(),
                ..Default::default()
            },
        },
    );
    let text = result.telex.ok_or(Error::Unsupported)?;
    bounded(text.len())?;
    Ok(text)
}

pub fn to_telex(root: &Record, limits: Limits) -> Result<String> {
    let legacy = project_checked_source(root, limits)?;
    let stream = aes_cutover::parse_telex_with_limits(&legacy, &cutover_budget())
        .map_err(|_| Error::Telex)?;
    let revised = header_cutover::reproject_records(
        &stream.records,
        &header_cutover::ReprojectionContext {
            source_mapping_revision: Some(header_cutover::LEGACY_HEADER_MAPPING_REVISION),
            target_mapping_revision: Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION),
        },
        &stream.profile,
        Some(AEON_DOCUMENT_PROJECTION),
        &[],
        &cutover_budget(),
    )
    .map_err(|_| Error::Unsupported)?;
    let text = aes_cutover::encode_telex_with_projection_and_limits(
        &revised,
        None,
        Some(AEON_DOCUMENT_PROJECTION),
        &cutover_budget(),
    )
    .map_err(|_| Error::Telex)?;
    bounded(text.len())?;
    let read = header_cutover::read_telex(&text, &canonical_context(), &[], &cutover_budget())
        .map_err(|_| Error::Telex)?;
    if read.stream.records != revised || from_telex(&text, limits)? != *root {
        return Err(Error::Lossy);
    }
    Ok(text)
}

fn project_checked_source(root: &Record, limits: Limits) -> Result<String> {
    let text = project(&to_aeon(root, limits)?, root.fields[0] != F::Absent)?;
    if from_telex_legacy(&text, limits)? != *root {
        return Err(Error::Lossy);
    }
    Ok(text)
}
fn film_budget() -> film::FilmLimits {
    film::FilmLimits {
        max_input_bytes: MAX_BYTES,
        max_record_bytes: MAX_BYTES,
        max_field_bytes: MAX_BYTES,
        max_buffered_bytes: MAX_BYTES,
    }
}

pub fn to_film(root: &Record, limits: Limits) -> Result<Vec<u8>> {
    // Preserve the body-only Film framing when no header is present.
    let has_header = root.fields.first().is_some_and(|field| *field != F::Absent);
    let text = if has_header {
        to_telex(root, limits)?
    } else {
        project_checked_source(root, limits)?
    };
    let parsed =
        aes_cutover::parse_telex_with_limits(&text, &cutover_budget()).map_err(|_| Error::Film)?;
    let bytes = header_cutover::write_film(
        &film::FilmStream::from(&parsed),
        &header_cutover::Context {
            require_document_projection: has_header,
            ..canonical_context()
        },
        Some(header_cutover::TAGGED_FILM_LAYOUT_REVISION),
        &[],
        &film_budget(),
        &cutover_budget(),
    )
    .map_err(|_| Error::Film)?;
    bounded(bytes.len())?;
    Ok(bytes)
}

pub fn from_film(input: &[u8], limits: Limits) -> Result<Record> {
    bounded(input.len())?;
    let context = header_cutover::Context {
        // A body-only Film stream has no header mapping to interpret.
        require_document_projection: false,
        ..canonical_context()
    };
    let read = header_cutover::read_film(
        input,
        &context,
        Some(header_cutover::TAGGED_FILM_LAYOUT_REVISION),
        &[],
        &film_budget(),
        &cutover_budget(),
    )
    .map_err(|_| Error::Film)?;
    reconstruct_canonical(
        &read.stream.records,
        &read.stream.profile,
        read.stream.projection.as_deref(),
        limits,
    )
}

pub fn from_telex(input: &str, limits: Limits) -> Result<Record> {
    from_telex_canonical(input, &canonical_context(), limits)
}

fn canonical_context() -> header_cutover::Context<'static> {
    header_cutover::Context {
        input_mapping_revision: Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION),
        route_mapping_revision: Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION),
        require_document_projection: true,
    }
}

fn from_telex_legacy(input: &str, limits: Limits) -> Result<Record> {
    bounded(input.len())?;
    let stream = aes::parse_telex_with_limits(input, &budget()).map_err(|_| Error::Telex)?;
    reconstruct(
        &stream.records,
        &stream.profile,
        stream.projection.as_deref(),
        limits,
    )
}

/// Read a complete canonical-header Telex document under trusted route pins.
/// The default Telex reader uses the same canonical revision; this entry point
/// also lets callers verify their route configuration explicitly.
pub fn from_telex_canonical(
    input: &str,
    context: &header_cutover::Context<'_>,
    limits: Limits,
) -> Result<Record> {
    if context.input_mapping_revision != Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION)
        || context.route_mapping_revision != Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION)
        || !context.require_document_projection
    {
        return Err(Error::Unsupported);
    }
    bounded(input.len())?;
    let read =
        header_cutover::read_telex(input, context, &[], &cutover_budget()).map_err(|e| match e
            .code()
        {
            "AES_HEADER_REQUIRES_PROJECTION"
            | "AES_UNSUPPORTED_PROFILE"
            | "AES_UNSUPPORTED_PROJECTION" => Error::Unsupported,
            _ => Error::Telex,
        })?;
    reconstruct_canonical(
        &read.stream.records,
        &read.stream.profile,
        read.stream.projection.as_deref(),
        limits,
    )
}

// The pinned AEON 0.19 source adapter uses historical names internally.
// Convert once at that boundary, never infer a mapping from user keys.
fn reconstruct_canonical(
    records: &[aes_cutover::TelexRecord],
    profile: &str,
    projection: Option<&str>,
    limits: Limits,
) -> Result<Record> {
    // The intermediate Telex encoder defaults to complete. Check the original
    // profile before converting header addresses for the source adapter.
    if profile != COMPLETE_AES_PROFILE {
        return Err(Error::Unsupported);
    }
    let legacy = header_cutover::reproject_records(
        records,
        &header_cutover::ReprojectionContext {
            source_mapping_revision: Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION),
            target_mapping_revision: Some(header_cutover::LEGACY_HEADER_MAPPING_REVISION),
        },
        profile,
        projection,
        &[],
        &cutover_budget(),
    )
    .map_err(|_| Error::Unsupported)?;
    let legacy_wire = aes_cutover::encode_telex_with_projection_and_limits(
        &legacy,
        None,
        projection,
        &cutover_budget(),
    )
    .map_err(|_| Error::Telex)?;
    bounded(legacy_wire.len())?;
    let legacy_stream =
        aes::parse_telex_with_limits(&legacy_wire, &budget()).map_err(|_| Error::Telex)?;
    let tree = reconstruct(
        &legacy_stream.records,
        &legacy_stream.profile,
        legacy_stream.projection.as_deref(),
        limits,
    )?;
    let roundtrip = header_cutover::reproject_records(
        &legacy,
        &header_cutover::ReprojectionContext {
            source_mapping_revision: Some(header_cutover::LEGACY_HEADER_MAPPING_REVISION),
            target_mapping_revision: Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION),
        },
        profile,
        projection,
        &[],
        &cutover_budget(),
    )
    .map_err(|_| Error::Lossy)?;
    if roundtrip != records {
        return Err(Error::Lossy);
    }
    Ok(tree)
}

// Consume complete event trees in document order. Reprojection below verifies
// every address, index, tag, metadata field, scalar and record position.
fn reconstruct(
    records: &[TelexRecord],
    profile: &str,
    projection: Option<&str>,
    limits: Limits,
) -> Result<Record> {
    if profile != COMPLETE_AES_PROFILE || projection.is_some_and(|p| p != AEON_DOCUMENT_PROJECTION)
    {
        return Err(Error::Unsupported);
    }
    if !aes::validate_telex_records_with_projection_and_limits(
        records,
        profile,
        projection,
        &[],
        &budget(),
    )
    .valid
    {
        return Err(Error::Telex);
    }
    let mut events = Vec::new();
    for r in records {
        if r.fields().iter().any(|(k, _)| {
            !matches!(
                k.as_str(),
                "path" | "header" | "kind" | "tag" | "value" | "identity" | "datatype"
            )
        }) {
            return Err(Error::Unsupported);
        }
        let header = r.contains("header");
        let path = r
            .get(if header { "header" } else { "path" })
            .ok_or(Error::Telex)?;
        let parsed = aeon_core::parse_sansa_address(path).map_err(|_| Error::Unsupported)?;
        let depth = parsed
            .selectors
            .iter()
            .filter(|s| !matches!(s, S::AttributeSpace))
            .count();
        let attr = parsed.selectors.iter().rev().nth(1) == Some(&S::AttributeSpace);
        let key = match parsed.selectors.last() {
            Some(S::Member { name, .. }) => Some(if header && depth == 1 {
                name.strip_prefix("aeon:")
                    .ok_or(Error::Unsupported)?
                    .to_owned()
            } else {
                name.clone()
            }),
            Some(S::Position { .. }) => None,
            _ => return Err(Error::Unsupported),
        };
        events.push(Event {
            header,
            key,
            depth,
            attr,
            r,
        });
    }
    let mut iter = events.iter().peekable();
    let mut header = vec![];
    let mut body = vec![];
    while let Some(next) = iter.peek() {
        if next.depth != 1 || next.attr {
            return Err(Error::Unsupported);
        }
        if next.header {
            header.push(emit(&mut iter)?);
        } else {
            body.push(emit(&mut iter)?);
        }
    }
    let mut source = String::new();
    if !header.is_empty() {
        source = format!("aeon:header = {{{}}}\n", header.join(", "));
    }
    source.push_str(&body.join("\n"));
    bounded(source.len())?;
    let tree = from_aeon(&source, limits)?;
    let canonical =
        aes::encode_telex_with_projection_and_limits(records, None, projection, &budget())
            .map_err(|_| Error::Telex)?;
    if project(&to_aeon(&tree, limits)?, projection.is_some())? != canonical {
        return Err(Error::Lossy);
    }
    Ok(tree)
}

struct Event<'a> {
    header: bool,
    key: Option<String>,
    depth: usize,
    attr: bool,
    r: &'a TelexRecord,
}
fn emit(iter: &mut std::iter::Peekable<std::slice::Iter<'_, Event<'_>>>) -> Result<String> {
    let event = iter.next().ok_or(Error::Telex)?;
    if event.depth > 24 {
        return Err(Error::Limit);
    }
    let r = event.r;
    let mut attributes = vec![];
    let mut children = vec![];
    while let Some(next) = iter.peek() {
        if next.depth <= event.depth {
            break;
        }
        if next.depth != event.depth + 1 {
            return Err(Error::Unsupported);
        }
        if next.attr {
            attributes.push(emit(iter)?);
        } else {
            children.push(emit(iter)?);
        }
    }
    let attrs = if attributes.is_empty() {
        String::new()
    } else {
        format!("@{{{}}}", attributes.join(", "))
    };
    let dt = r.datatype().map(aes::format_datatype_descriptor);
    let meta = metadata(r.get("identity"), &attrs, dt.as_deref());
    let kind = r.get("kind").ok_or(Error::Telex)?;
    let key = event.key.as_deref().map(name).unwrap_or_default();
    let v = r.get("value").unwrap_or_default();
    let joined = children.join(", ");
    let rhs = match kind {
        "NodeLiteral" => {
            let tag = r.get("tag").ok_or(Error::Telex)?;
            // The compiler qualifies top-level header tags as well as paths.
            let tag = if event.header && event.depth == 1 {
                tag.strip_prefix("aeon:").ok_or(Error::Unsupported)?
            } else {
                tag
            };
            return Ok(format!("<{}{meta}({joined})>", name(tag)));
        }
        "TupleLiteral" => format!("({joined})"),
        "ListNode" => format!("[{joined}]"),
        "ObjectNode" => format!("{{{joined}}}"),
        "StringLiteral" => name(v),
        "SymbolicLiteral" => quote(v, '|'),
        "NullLiteral" => match v {
            "none" | "notSet" | "notApplicable" | "tombstone" => format!("!{v}"),
            _ => format!("!{}", name(v)),
        },
        "HexLiteral" => format!("#{v}"),
        "EncodingLiteral" => format!("&{v}"),
        "RadixLiteral" => format!("%{v}"),
        "SeparatorLiteral" => format!("^{v}"),
        "PointerReference" | "CloneReference" => format!(
            "{}{}",
            if kind == "CloneReference" { "~" } else { "~>" },
            v.strip_prefix("$.").ok_or(Error::Unsupported)?
        ),
        "NumberLiteral"
        | "InfinityLiteral"
        | "NaNLiteral"
        | "ToggleLiteral"
        | "BooleanLiteral"
        | "DateLiteral"
        | "TimeLiteral"
        | "DateTimeLiteral"
        | "WTCDateTimeLiteral"
        | "SansaAddressLiteral" => v.into(),
        _ => return Err(Error::Unsupported),
    };
    if key.is_empty() && meta.is_empty() {
        Ok(rhs)
    } else {
        Ok(format!("{key}{meta} = {rhs}"))
    }
}
