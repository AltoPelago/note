use note_core::{Error, Field, Limits, Profile, Record, Tag, decode, encode, v2};

fn main() -> Result<(), note_core::Error> {
    let value = Record::new(Tag::Number, vec!["42".into()]);
    let binding = Record::new(
        Tag::Binding,
        vec![
            "answer".into(),
            Field::Absent,
            "number".into(),
            Field::List(vec![]),
            value.into(),
        ],
    );
    let root = Record::new(
        Tag::Document,
        vec![Field::Absent, Field::List(vec![binding.into()])],
    );
    let field = |name: &str, tag, text: &str| {
        let value = Record::new(tag, vec![text.into()]);
        Record::new(Tag::HeaderField, vec![name.into(), value.into()]).into()
    };
    let header = Record::new(
        Tag::Header,
        vec![Field::List(vec![
            field("title", Tag::String, " A"),
            field("body", v2::PROSE, "A\n  B"),
        ])],
    );
    let revised = Record::new(Tag::Document, vec![header.into(), Field::List(vec![])]);
    let limits = Limits::default();
    for profile in [Profile::Performance, Profile::Compact] {
        let bytes = encode(&root, profile, limits)?;
        let restored = decode(&bytes, limits)?;
        assert_eq!(restored.profile, profile);
        assert_eq!(restored.root, root);
        assert_eq!(v2::decode(&bytes, limits), Err(Error::Version));

        v2::validate(&revised, limits)?;
        let current = v2::encode(&revised, profile, limits)?;
        let restored = v2::decode(&current, limits)?;
        assert_eq!(restored.profile, profile);
        assert_eq!(restored.root, revised);
        assert_eq!(decode(&current, limits), Err(Error::Version));
        println!(
            "{profile:?} Note 1.0 {} bytes, Note 2.0 {} bytes",
            bytes.len(),
            current.len()
        );
    }
    Ok(())
}
