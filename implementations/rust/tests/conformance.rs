use note_core::{Field, Limits, Profile, Record, decode, decode_wire, encode};
use serde_json::{Value, json};

const PROFILES: [Profile; 2] = [Profile::Performance, Profile::Compact];
fn unhex(v: &Value) -> Vec<u8> {
    let s = v.as_str().unwrap();
    assert!(s.len().is_multiple_of(2));
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn project(r: &Record) -> Value {
    let mut fields = vec![json!(r.tag as u8)];
    fields.extend(r.fields.iter().map(field));
    Value::Array(fields)
}
fn field(f: &Field) -> Value {
    match f {
        Field::Absent => Value::Null,
        Field::Text(s) => json!(s),
        Field::Index(i) => json!(i.to_string()),
        Field::Bytes(b) => json!(hex(b)),
        Field::Bool(b) => json!(b),
        Field::Node(n) => project(n),
        Field::List(items) => Value::Array(items.iter().map(field).collect()),
    }
}
#[test]
fn wire_corpus() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../conformance/vectors.json")).unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let id = case["id"].as_str().unwrap();
        let result = decode_wire(&unhex(&case["hex"]), Limits::default());
        if let Some(error) = case.get("error") {
            assert_eq!(
                format!("{:?}", result.unwrap_err()).to_lowercase(),
                *error,
                "{id}"
            );
        } else {
            let doc = result.unwrap();
            assert_eq!(doc.profile as u8, case["profile"], "{id}");
            assert_eq!(project(&doc.root), case["tree"], "{id}");
        }
    }
}
#[test]
fn document_corpus() {
    let cases: Vec<Value> =
        serde_json::from_str(include_str!("../../../conformance/documents.json")).unwrap();
    let limits = Limits::default();
    let mut counts = [0, 0];
    for case in cases {
        let id = case["id"].as_str().unwrap();
        if let Some(error) = case.get("error") {
            counts[0] += 1;
            let wire = unhex(&case["wire"]);
            let syntax = decode_wire(&wire, limits).unwrap();
            assert_eq!(syntax.profile, Profile::Performance);
            assert_eq!(project(&syntax.root), case["tree"], "{id}");
            let failure = decode(&wire, limits).unwrap_err();
            assert_eq!(format!("{failure:?}").to_lowercase(), *error, "{id}");
            for profile in PROFILES {
                assert_eq!(encode(&syntax.root, profile, limits), Err(failure), "{id}");
            }
        } else {
            counts[1] += 1;
            for (p, name) in PROFILES.into_iter().zip(["performance", "compact"]) {
                let wire = unhex(&case[name]);
                let doc = decode(&wire, limits).unwrap();
                assert_eq!(doc.profile, p, "{id}");
                assert_eq!(project(&doc.root), case["tree"], "{id}");
                for (target, key) in PROFILES.into_iter().zip(["performance", "compact"]) {
                    let bytes = encode(&doc.root, target, limits).unwrap();
                    assert_eq!(hex(&bytes), case[key], "{id}");
                    assert_eq!(decode(&bytes, limits).unwrap().root, doc.root, "{id}");
                }
            }
        }
    }
    assert!(counts.iter().all(|&n| n > 0));
}
