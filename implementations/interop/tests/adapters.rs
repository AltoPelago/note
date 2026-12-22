use aes_cutover::header_cutover;
use note_core::{Limits, Profile, decode, encode};
use note_interop::*;

const SOURCE: &str = include_str!("../../../conformance/interop/example.aeon");
const LEGACY_TELEX: &str = include_str!("../../../conformance/interop/example.telex");
const FILM: &str = include_str!("../../../conformance/interop/example.canonical.film.hex");

#[test]
fn partial_streams_cannot_become_complete_documents() {
    let limits = Limits::default();
    let film = b"O__\xff\x01\x01\x0eaes.partial.v1\x08\x00\x02\x03$.a\x011";
    let telex = "telex.aes=1\nprofile=aes.partial.v1\nprojection=aeon.document.v1\n\npath=$.a\nkind=NumberLiteral\nvalue=1\n";
    assert!(matches!(from_film(film, limits), Err(Error::Unsupported)));
    assert!(matches!(from_telex(telex, limits), Err(Error::Unsupported)));
}

#[test]
fn shared_vectors() {
    let l = Limits::default();
    let tree = from_aeon(SOURCE, l).unwrap();
    let canonical = LEGACY_TELEX.replace("header=$.[\"aeon:version\"]", "header=$.version");
    assert_eq!(to_telex(&tree, l).unwrap(), canonical);
    assert_eq!(from_telex(&canonical, l).unwrap(), tree);
    let film = to_film(&tree, l).unwrap();
    assert_eq!(
        film.iter().map(|x| format!("{x:02x}")).collect::<String>(),
        FILM.trim()
    );
    assert_eq!(from_film(&film, l).unwrap(), tree);
    assert!(from_film(&film[..film.len() - 1], l).is_err());
}

#[test]
fn canonical_header_telex_read_is_default_and_lossless() {
    let limits = Limits::default();
    let context = HeaderMappingContext {
        input_mapping_revision: Some(CANONICAL_HEADER_MAPPING_REVISION),
        route_mapping_revision: Some(CANONICAL_HEADER_MAPPING_REVISION),
        require_document_projection: true,
    };
    let legacy = aes_cutover::parse_telex(LEGACY_TELEX).unwrap();
    let canonical = header_cutover::reproject_records(
        &legacy.records,
        &header_cutover::ReprojectionContext {
            source_mapping_revision: Some(header_cutover::LEGACY_HEADER_MAPPING_REVISION),
            target_mapping_revision: Some(CANONICAL_HEADER_MAPPING_REVISION),
        },
        &legacy.profile,
        legacy.projection.as_deref(),
        &[],
        &Default::default(),
    )
    .unwrap();
    let wire =
        aes_cutover::encode_telex_with_projection(&canonical, None, legacy.projection.as_deref())
            .unwrap();
    assert!(wire.contains("header=$.version\n"));
    assert_eq!(
        from_telex_canonical(&wire, &context, limits).unwrap(),
        from_aeon(SOURCE, limits).unwrap()
    );
    assert_eq!(
        from_telex(&wire, limits).unwrap(),
        from_aeon(SOURCE, limits).unwrap()
    );
    for bad in [
        HeaderMappingContext {
            input_mapping_revision: None,
            ..context
        },
        HeaderMappingContext {
            route_mapping_revision: Some(header_cutover::LEGACY_HEADER_MAPPING_REVISION),
            ..context
        },
        HeaderMappingContext {
            require_document_projection: false,
            ..context
        },
    ] {
        assert_eq!(
            from_telex_canonical(&wire, &bad, limits),
            Err(Error::Unsupported)
        );
    }
    // The old address is also a valid canonical literal member. The trusted
    // route pin, rather than the bytes, determines its meaning.
    assert_ne!(
        from_telex_canonical(LEGACY_TELEX, &context, limits).unwrap(),
        from_telex(&wire, limits).unwrap()
    );
}

#[test]
fn canonical_header_literal_and_body_collision_stay_distinct() {
    let limits = Limits::default();
    let source = "aeon:header={\"aeon:poem\"=\"h\"}\n\"aeon:poem\"=\"b\"";
    let expected = from_aeon(source, limits).unwrap();
    let wire = to_telex(&expected, limits).unwrap();
    assert!(wire.contains("header=$.[\"aeon:poem\"]\n"));
    assert!(wire.contains("path=$.[\"aeon:poem\"]\n"));
    let context = HeaderMappingContext {
        input_mapping_revision: Some(CANONICAL_HEADER_MAPPING_REVISION),
        route_mapping_revision: Some(CANONICAL_HEADER_MAPPING_REVISION),
        require_document_projection: true,
    };
    assert_eq!(
        from_telex_canonical(&wire, &context, limits).unwrap(),
        expected
    );
    assert_eq!(from_telex(&wire, limits).unwrap(), expected);
    let film = to_film(&expected, limits).unwrap();
    assert_eq!(from_film(&film, limits).unwrap(), expected);
    assert_eq!(aes_cutover::film::film_to_telex(&film, &[]).unwrap(), wire);
}

#[test]
fn retained_roundtrips() {
    let l = Limits::default();
    for source in [
        "",
        SOURCE,
        r#"a={b=1,c=true}
r=~a.b"#,
        r#"a@{f={x=1}}=1
b=~>a.@.f.x"#,
        r#"a=[!none,!"foo",true,false,|symbol|,1.2]
b=(:number=2,:string="str")"#,
        r#"aeon:header={version="1",foo:number=2}
<entry\id\@{role="primary"}:node("first")>"#,
        r#"a:embed=&_w==
b:base64=&AQI=
s=$.a"#,
        r#""a.b"="hi\n世界"
separator=^---
hex=#ab"#,
    ] {
        let tree = from_aeon(source, l).unwrap();
        for p in [Profile::Compact, Profile::Performance] {
            let doc = decode(&encode(&tree, p, l).unwrap(), l).unwrap();
            assert_eq!(from_aeon(&to_aeon(&doc.root, l).unwrap(), l).unwrap(), tree);
            assert_eq!(
                from_telex(&to_telex(&doc.root, l).unwrap(), l).unwrap(),
                tree
            );
            assert_eq!(from_film(&to_film(&doc.root, l).unwrap(), l).unwrap(), tree);
        }
    }
}

#[test]
fn refuse_unrepresentable_trees() {
    let l = Limits::default();
    for s in ["a=1.00", "aeon:header={}\nx=42", "a:trimtick=>`hello`"] {
        let tree = from_aeon(s, l).unwrap();
        assert_eq!(from_aeon(&to_aeon(&tree, l).unwrap(), l).unwrap(), tree);
        assert!(to_telex(&tree, l).is_err());
        assert!(to_film(&tree, l).is_err());
    }
    assert!(from_aeon("a=~missing", l).is_err());
    assert!(from_aeon("a=", l).is_err());
}

#[test]
fn invalid_transports() {
    let l = Limits::default();
    assert_eq!(
        from_telex("telex.aes=1\nprofile=aes.partial.v1\n", l),
        Err(Error::Unsupported)
    );
    let canonical = to_telex(&from_aeon(SOURCE, l).unwrap(), l).unwrap();
    assert_eq!(
        from_telex(&canonical.replace("aeon.document.v1", "unknown"), l),
        Err(Error::Unsupported)
    );
    for bad in [
        canonical.replace("item[0]\nkind", "item[9]\nkind"),
        canonical.replace("value=42", "value=42\nsource=test"),
        SOURCE.to_owned(),
    ] {
        assert!(from_telex(&bad, l).is_err(), "{bad}");
    }
    assert!(from_film(LEGACY_TELEX.as_bytes(), l).is_err());
}

#[test]
fn limits() {
    let l = Limits::default();
    assert_eq!(from_aeon(&" ".repeat(MAX_BYTES + 1), l), Err(Error::Limit));
    assert_eq!(from_film(&vec![0; MAX_BYTES + 1], l), Err(Error::Limit));
    let low = Limits { records: 1, ..l };
    let tree = from_aeon(SOURCE, l).unwrap();
    assert_eq!(
        from_telex(&to_telex(&tree, l).unwrap(), low),
        Err(Error::Limit)
    );
    assert_eq!(to_aeon(&tree, low), Err(Error::Limit));
    assert_eq!(
        from_film(&to_film(&tree, l).unwrap(), low),
        Err(Error::Limit)
    );
}

#[test]
fn intrinsic_nodes_and_empty_blocks() {
    let l = Limits::default();
    for s in [
        r#"a@{<tag()>}=1"#,
        r#"a@{nested={<tag()>}}=1"#,
        r#"a@{<tag\id\("abc")>}=1"#,
        r#"aeon:header={<tag("abc")>}"#,
        r#"aeon:header={nested={<tag()>}}"#,
    ] {
        let tree = from_aeon(s, l).unwrap();
        assert_eq!(from_aeon(&to_aeon(&tree, l).unwrap(), l).unwrap(), tree);
        let text = aeon_core::compile_to_telex(
            s,
            aeon_core::CompileToTelexOptions {
                telex: aeon_core::ExportTelexOptions {
                    include_headers: s.starts_with("aeon:"),
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .telex
        .unwrap();
        let canonical = to_telex(&tree, l).unwrap();
        assert_eq!(from_telex(&canonical, l).unwrap(), tree);
        if !s.starts_with("aeon:") {
            assert_eq!(
                to_film(&tree, l).unwrap(),
                aes_cutover::film::telex_to_film(&text, &[]).unwrap()
            );
            assert_eq!(
                canonical,
                text.replacen(
                    "telex.aes=1\n",
                    "telex.aes=1\nprojection=aeon.document.v1\n",
                    1
                )
            );
        }
        assert_eq!(from_film(&to_film(&tree, l).unwrap(), l).unwrap(), tree);
    }
    let tree = from_aeon("<tag@{}()>", l).unwrap();
    assert_ne!(tree, from_aeon("<tag()>", l).unwrap());
    assert_eq!(from_aeon(&to_aeon(&tree, l).unwrap(), l).unwrap(), tree);
    assert_eq!(to_telex(&tree, l), Err(Error::Lossy));
}

#[test]
fn expansion_guard() {
    let l = Limits::default();
    let prefix = format!("\"{}\"={{", "中".repeat(1000)).repeat(8);
    let values = "0,".repeat(127) + "0";
    let s = format!("{prefix}a=[{values}],b=[{values}]{}", "}".repeat(8));
    assert_eq!(from_aeon(&s, l), Err(Error::Limit));
    assert!(from_aeon(&format!("a=[{values}],b=[{values}]"), l).is_ok());
    assert!(from_aeon(&format!("{prefix}a=[0]{}", "}".repeat(8)), l).is_ok());
}
