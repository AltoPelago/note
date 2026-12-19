use note_core::{Field, Limits, Profile, Record, Tag, decode, encode};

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
    let limits = Limits::default();
    for profile in [Profile::Performance, Profile::Compact] {
        let bytes = encode(&root, profile, limits)?;
        let restored = decode(&bytes, limits)?;
        assert_eq!(restored.profile, profile);
        assert_eq!(restored.root, root);
        println!("{profile:?} encoded {} bytes", bytes.len());
    }
    Ok(())
}
