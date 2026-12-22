//! Batch driver for trusted qualification fixtures. See conformance/qualification.
use aes_cutover::header_cutover;
use note_core::{Field, Limits, Profile, Record};
use note_interop::{self as adapter, Error};
use serde_json::{Value, json};
use std::io;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|v| format!("{v:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    assert!(s.len().is_multiple_of(2));
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn tree(r: &Record) -> Value {
    let mut items = vec![json!(r.tag as u8)];
    items.extend(r.fields.iter().map(field));
    Value::Array(items)
}

fn field(f: &Field) -> Value {
    match f {
        Field::Absent => Value::Null,
        Field::Text(s) => json!(s),
        Field::Index(i) => json!(i.to_string()),
        Field::Bytes(b) => json!(hex(b)),
        Field::Bool(b) => json!(b),
        Field::Node(n) => tree(n),
        Field::List(items) => Value::Array(items.iter().map(field).collect()),
    }
}

fn error(e: Error) -> Value {
    let name = match e {
        Error::Note(inner) => format!("{inner:?}"),
        _ => format!("{e:?}"),
    };
    json!({"error":name.to_ascii_lowercase()})
}

// Produce reference streams from the original source, bypassing Note.
fn provider(source: &str, headers: bool) -> Value {
    let telex = aeon_core::compile_to_telex(
        source,
        aeon_core::CompileToTelexOptions {
            telex: aeon_core::ExportTelexOptions {
                include_headers: headers,
                ..Default::default()
            },
            ..Default::default()
        },
    )
    .telex
    .expect("provider rejected fixture");
    let stream = aes_cutover::parse_telex(&telex).unwrap();
    let revised = header_cutover::reproject_records(
        &stream.records,
        &header_cutover::ReprojectionContext {
            source_mapping_revision: Some(header_cutover::LEGACY_HEADER_MAPPING_REVISION),
            target_mapping_revision: Some(header_cutover::CANONICAL_HEADER_MAPPING_REVISION),
        },
        &stream.profile,
        Some(aes_cutover::AEON_DOCUMENT_PROJECTION),
        &[],
        &Default::default(),
    )
    .unwrap();
    let canonical = aes_cutover::encode_telex_with_projection(
        &revised,
        None,
        Some(aes_cutover::AEON_DOCUMENT_PROJECTION),
    )
    .unwrap();
    let film =
        aes_cutover::film::telex_to_film(if headers { &canonical } else { &telex }, &[]).unwrap();
    json!({"telex":canonical,"film":hex(&film)})
}

fn run(q: &Value) -> Result<Value, Error> {
    let input = q["input"].as_str().unwrap();
    let mut limits = Limits::default();
    if q["limited"] == true {
        limits.records = 0;
    }
    let mut profile = Profile::Performance;
    let root = match q["format"].as_str().unwrap() {
        "provider" => return Ok(provider(input, q["headers"].as_bool().unwrap())),
        "wire" | "note" => {
            let bytes = unhex(input);
            let doc = if q["format"] == "wire" {
                note_core::decode_wire(&bytes, limits)?
            } else {
                note_core::decode(&bytes, limits)?
            };
            profile = doc.profile;
            doc.root
        }
        "aeon" => adapter::from_aeon(input, limits)?,
        "film" => adapter::from_film(&unhex(input), limits)?,
        "telex" => adapter::from_telex(input, limits)?,
        other => panic!("unknown format {other}"),
    };
    if q["readOnly"] == true {
        return Ok(json!({"accepted":true}));
    }
    let mut result = json!({"profile":profile as u8,"tree":tree(&root)});
    if q["format"] != "wire" {
        result["performance"] = json!(hex(&note_core::encode(
            &root,
            Profile::Performance,
            limits
        )?));
        result["compact"] = json!(hex(&note_core::encode(&root, Profile::Compact, limits)?));
    }
    if q["export"] == true {
        result["aeon"] = adapter::to_aeon(&root, limits)
            .map(Value::String)
            .unwrap_or_else(error);
        result["telex"] = adapter::to_telex(&root, limits)
            .map(Value::String)
            .unwrap_or_else(error);
        result["film"] = adapter::to_film(&root, limits)
            .map(|b| json!(hex(&b)))
            .unwrap_or_else(error);
    }
    Ok(result)
}

fn main() {
    let batch: Vec<Value> = serde_json::from_reader(io::stdin().lock()).unwrap();
    let results: Vec<_> = batch.iter().map(|q| run(q).unwrap_or_else(error)).collect();
    serde_json::to_writer(io::stdout().lock(), &results).unwrap();
}
