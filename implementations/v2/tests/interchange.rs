use note_core::{Field, Limits, Profile, Record, Tag, decode, encode};
use note_interop::*;

#[test]
fn retain_planes_metadata_and_indexed_heads() {
    let l = Limits::default();
    for text in [
        "",
        ":n=[:n=3]",
        ":\"aeon:extra\"=>`Hello`\nx=\" Hello\"",
        ":profile=\"core\"\n:summary:prose=>`A\\n  B`\nsummary=>``",
        ":<extra(>`Hi`)>",
        "<x(>`Hello`)>",
        "z=1,a=~z",
        ":x@{lang=\"en\"}=>`A`",
    ] {
        let root = from_aeon(text, l).unwrap();
        let source = to_aeon(&root, l).unwrap();
        assert_eq!(source.starts_with(":aeon = {"), text.starts_with(':'));
        let wire = to_telex(&root, l).unwrap();
        assert!(wire.starts_with("telex.aes=2\n"));
        if text.contains('<') {
            assert!(wire.contains("kind=NodeHead"));
        }
        assert_eq!(from_telex(&wire, l).unwrap(), root);
        assert_eq!(from_film(&to_film(&root, l).unwrap(), l).unwrap(), root);
        assert_eq!(to_events(&root, false, l).is_err(), text.starts_with(':'));
        let mut encoded = encode(&root, Profile::Compact, l).unwrap();
        let other = encode(&root, Profile::Performance, l).unwrap();
        assert_eq!(decode(&encoded, l).unwrap(), decode(&other, l).unwrap());
        encoded[8] = 1;
        assert!(decode(&encoded, l).is_err());
    }
    assert_eq!(
        from_aeon(":profile=\"core\"", l).unwrap(),
        from_aeon(":aeon={profile:string=\"core\"}", l).unwrap()
    );
    assert_ne!(
        from_aeon(":profile=\"core\"", l).unwrap(),
        from_aeon(":aeon={profile=\"core\"}", l).unwrap()
    );
    assert_ne!(
        from_aeon("s=\"Hello\"", l).unwrap(),
        from_aeon("s=>`Hello`", l).unwrap()
    );
}

#[test]
fn reject_before_export() {
    let l = Limits::default();
    let empty = Field::List(vec![]);
    let header = Record::new(Tag::Header, vec![empty.clone()]);
    let root = Record::new(Tag::Document, vec![header.into(), empty]);
    assert!(to_aeon(&root, l).is_err());
    assert!(to_telex(&root, l).is_err());
    assert!(to_film(&root, l).is_err());
    assert!(
        from_telex(
            "telex.aes=2\n\npath=$.x\nkind=ProseLiteral\nvalue= bad\n",
            l
        )
        .is_err()
    );
    assert!(from_telex("telex.aes=2\n\npath=$.x\nkind=NodeLiteral\n", l).is_err());
    assert!(from_aeon(":mode=|strict|\nx=1", l).is_err());
}

#[test]
fn tagged_aeon_carriers_remain_distinct_from_indexed_note() {
    use aeon_core::header_prose::{inspect, tagged_document};
    use aes_telex::v2::{self, Nodes};
    let doc = inspect(":<extra(>`Hi`)>\nx=>`A\\n  B`", Default::default());
    let stream = doc.tagged_stream(true).unwrap();
    let text = v2::write_telex(&stream, Nodes::Tagged, &Default::default()).unwrap();
    let stream = v2::read_telex(&text, Nodes::Tagged, &Default::default()).unwrap();
    let bytes = v2::write_film(
        &stream,
        Nodes::Tagged,
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    let back = v2::read_film(
        &bytes,
        Nodes::Tagged,
        &Default::default(),
        &Default::default(),
    )
    .unwrap();
    assert_eq!(
        tagged_document(&back).unwrap(),
        doc.project_document().unwrap()
    );
    assert!(from_events(&back, Limits::default()).is_err());
}

#[test]
fn indexed_reference_targets_follow_body_occurrences_only() {
    let l = Limits::default();
    for (text, target) in [
        ("<a(1,2)>, b=~a[0]", "$.a[0][0]"),
        ("<a(1,2)>, b=~>a[1]", "$.a[0][1]"),
        ("<a(<z(1)>)>, b=~a[0][0]", "$.a[0][0][0][0]"),
        ("<a(1)>, b=~a", "$.a"),
        ("a=[1], b=~a[0]", "$.a[0]"),
    ] {
        let root = from_aeon(text, l).unwrap();
        let events = to_events(&root, true, l).unwrap();
        assert_eq!(events.records.last().unwrap().get("value"), Some(target));
        assert_eq!(from_film(&to_film(&root, l).unwrap(), l).unwrap(), root);
        let wire = to_telex(&root, l).unwrap();
        assert_eq!(from_telex(&wire, l).unwrap(), root);
        if target == "$.a[0][0]" {
            let invalid = wire.replace("value=$.a[0][0]", "value=$.a[0]");
            assert_ne!(invalid, wire);
            assert!(from_telex(&invalid, l).is_err());
        }
    }
}

#[test]
fn generated_sources_obey_the_same_expansion_budget_before_inspection() {
    use aes_telex::v2::{self, Nodes};
    let limits = Limits::default();
    for count in [32, 54] {
        let source = (0..count)
            .map(|i| format!("\"{}{:03}\" = 1", "x".repeat(897), i))
            .collect::<Vec<_>>()
            .join(", ");
        let s = aeon_core::header_prose::inspect(&source, Default::default())
            .tagged_stream(false)
            .unwrap();
        let text = v2::write_telex(&s, Nodes::Indexed, &Default::default()).unwrap();
        let bytes =
            v2::write_film(&s, Nodes::Indexed, &Default::default(), &Default::default()).unwrap();
        let expected = from_aeon(&source, limits);
        assert_eq!(expected.is_ok(), count == 32);
        assert_eq!(from_events(&s, limits), expected);
        assert_eq!(from_telex(&text, limits), expected);
        assert_eq!(from_film(&bytes, limits), expected);
    }
}

#[test]
fn retain_source_hex_spelling() {
    let limits = Limits::default();
    let root = from_aeon("x=#Ca_Fe", limits).unwrap();
    assert_ne!(root, from_aeon("x=#CaFe", limits).unwrap());
    assert!(to_aeon(&root, limits).unwrap().contains("#Ca_Fe"));
}
