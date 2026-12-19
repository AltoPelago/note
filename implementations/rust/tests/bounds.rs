use Field::{Absent, List};
use Profile::{Compact, Performance};
use note_core::{Error, Field, Limits, Profile, Record, Tag, decode, encode};

fn document(value: Record) -> Record {
    let binding = Record::new(
        Tag::Binding,
        vec!["x".into(), Absent, Absent, List(vec![]), value.into()],
    );
    Record::new(Tag::Document, vec![Absent, List(vec![binding.into()])])
}
fn nested(n: usize) -> Record {
    let mut value = Record::new(Tag::String, vec!["🌊".into()]);
    for _ in 0..n {
        value = Record::new(Tag::List, vec![List(vec![value.into()])]);
    }
    document(value)
}
#[test]
fn exact_limits_and_one_under() {
    let root = nested(62);
    let normal = Limits::default();
    let payload_bytes = encode(&root, Performance, normal).unwrap().len() - 48;
    for p in [Performance, Compact] {
        let file = encode(&root, p, normal).unwrap();
        let exact = Limits {
            payload_bytes,
            file_bytes: file.len(),
            records: 65,
            list_items: 63,
            depth: 64,
        };
        assert_eq!(decode(&file, exact).unwrap().root, root);
        assert_eq!(encode(&root, p, exact).unwrap(), file);
        for small in [
            Limits { depth: 63, ..exact },
            Limits {
                records: 64,
                ..exact
            },
            Limits {
                list_items: 62,
                ..exact
            },
            Limits {
                payload_bytes: payload_bytes - 1,
                ..exact
            },
            Limits {
                file_bytes: file.len() - 1,
                ..exact
            },
        ] {
            assert_eq!(decode(&file, small), Err(Error::Limit));
            assert_eq!(encode(&root, p, small), Err(Error::Limit));
        }
        assert_eq!(
            encode(
                &nested(63),
                p,
                Limits {
                    depth: 999,
                    ..normal
                }
            ),
            Err(Error::Limit)
        );
    }
}
#[test]
fn invalid_native_inputs() {
    for (value, err) in [
        (Record::new(Tag::Number, vec![]), Error::Shape),
        (Record::new(Tag::String, vec![Absent]), Error::Shape),
        (
            Record::new(Tag::List, vec![List(vec![Absent])]),
            Error::Shape,
        ),
        (
            Record::new(Tag::Base64, vec![Field::Bytes(vec![])]),
            Error::Binary,
        ),
        (Record::new(Tag::Key, vec!["key".into()]), Error::Role),
    ] {
        assert_eq!(
            encode(&document(value), Compact, Limits::default()),
            Err(err)
        );
    }
}
#[test]
fn compact_and_directory_extremes() {
    let mut bytes = encode(&nested(0), Compact, Limits::default()).unwrap();
    bytes[48..56].fill(255);
    assert_eq!(decode(&bytes, Limits::default()), Err(Error::Limit));
    bytes[40..48].fill(255);
    assert_eq!(decode(&bytes, Limits::default()), Err(Error::Range));
}

#[test]
fn multibyte_lengths_and_long_runs() {
    let text = "abc🌊".repeat(10_000);
    let root = document(Record::new(Tag::String, vec![Field::Text(text)]));
    for p in [Performance, Compact] {
        let bytes = encode(&root, p, Limits::default()).unwrap();
        assert_eq!(decode(&bytes, Limits::default()).unwrap().root, root);
    }
}

#[test]
fn document_equality_ignores_storage_but_preserves_content() {
    let limits = Limits::default();
    let roundtrip =
        |root: &Record, profile| decode(&encode(root, profile, limits).unwrap(), limits).unwrap();
    let root = nested(0);
    let a = roundtrip(&root, Performance);
    let b = roundtrip(&root, Compact);
    assert_ne!(a.profile, b.profile);
    assert_eq!(a, b);
    assert_ne!(a, roundtrip(&nested(1), Performance));
    assert_ne!(
        b,
        roundtrip(
            &document(Record::new(Tag::Trimtick, vec!["🌊".into()])),
            Compact
        )
    );
}
