use note_core::{Limits, Profile, decode, encode};
use note_interop::*;

const SOURCE: &str = include_str!("../../../conformance/interop/example.aeon");
const TELEX: &str = include_str!("../../../conformance/interop/example.telex");
const FILM: &str = include_str!("../../../conformance/interop/example.film.hex");

#[test]
fn shared_vectors() {
    let l = Limits::default();
    let tree = from_aeon(SOURCE, l).unwrap();
    assert_eq!(to_telex(&tree, l).unwrap(), TELEX);
    assert_eq!(from_telex(TELEX, l).unwrap(), tree);
    let film = to_film(&tree, l).unwrap();
    assert_eq!(
        film.iter().map(|x| format!("{x:02x}")).collect::<String>(),
        FILM.trim()
    );
    assert_eq!(from_film(&film, l).unwrap(), tree);
    assert!(from_film(&film[..film.len() - 1], l).is_err());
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
    for bad in [
        TELEX.replace("aeon.document.v1", "unknown"),
        TELEX.replace("item[0]\nkind", "item[9]\nkind"),
        TELEX.replace("value=42", "value=42\nsource=test"),
        "telex.aes=1\nprofile=aes.partial.v1\n".to_owned(),
        SOURCE.to_owned(),
    ] {
        assert!(from_telex(&bad, l).is_err(), "{bad}");
    }
    assert!(from_film(TELEX.as_bytes(), l).is_err());
}

#[test]
fn limits() {
    let l = Limits::default();
    assert_eq!(from_aeon(&" ".repeat(MAX_BYTES + 1), l), Err(Error::Limit));
    assert_eq!(from_film(&vec![0; MAX_BYTES + 1], l), Err(Error::Limit));
    let low = Limits { records: 1, ..l };
    let tree = from_aeon(SOURCE, l).unwrap();
    assert_eq!(from_telex(TELEX, low), Err(Error::Limit));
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
        assert_eq!(from_telex(&text, l).unwrap(), tree);
        assert_eq!(to_telex(&tree, l).unwrap(), text);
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
