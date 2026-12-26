use note_core::{Field as F, Limits, Profile, Record, Tag, decode, encode, v2};

#[test]
fn no_edition_fallback_or_implicit_prose_repair() {
    let doc = |header: F| Record::new(Tag::Document, vec![header, F::List(vec![])]);
    let l = Limits::default();
    for p in [Profile::Compact, Profile::Performance] {
        let v1 = encode(&doc(F::Absent), p, l).unwrap();
        let current = v2::encode(&doc(F::Absent), p, l).unwrap();
        assert_eq!(v2::decode(&v1, l).unwrap_err(), note_core::Error::Version);
        assert_eq!(decode(&current, l).unwrap_err(), note_core::Error::Version);
        let header = |items| doc(Record::new(Tag::Header, vec![F::List(items)]).into());
        assert!(v2::encode(&header(vec![]), p, l).is_err());
        for (tag, text, valid) in [
            (v2::PROSE, "", true),
            (v2::PROSE, "A\n\n  B", true),
            (v2::PROSE, " A", false),
            (Tag::String, " A", true),
            (v2::PROSE, "a\r", false),
        ] {
            let value = Record::new(tag, vec![text.into()]);
            let field = Record::new(Tag::HeaderField, vec!["p".into(), value.into()]);
            let tree = header(vec![field.into()]);
            assert_eq!(v2::encode(&tree, p, l).is_ok(), valid);
            let mut file = encode(&tree, p, l).unwrap();
            file[8] = 2;
            assert!(v2::decode_wire(&file, l).is_ok());
            assert_eq!(v2::decode(&file, l).is_ok(), valid);
        }
    }
}
