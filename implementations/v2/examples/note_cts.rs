//! cts.protocol.v2 adapter using the matching AES development checkout.
mod streams {
    include!(env!("NOTE_CTS_STREAMS"));
}
use aes_telex::{
    film::FilmStream,
    v2::{self, Nodes},
};
use note_core::{self as note, Field, Limits, Profile, Record, Tag};
use note_interop as convert;
use serde_json::{Value, json};
use streams::*;

fn tree(v: &Value) -> Result<Record> {
    let tag =
        Tag::try_from(u8::try_from(v[0].as_u64().ok_or("document")?).map_err(|_| "document")?)
            .map_err(|_| "document")?;
    if v.as_array().ok_or("document")?.len() != tag.schema().split_whitespace().count() + 1 {
        return Err("document");
    }
    Ok(Record::new(
        tag,
        tag.schema()
            .split_whitespace()
            .enumerate()
            .map(|(i, k)| field_in(&v[i + 1], k))
            .collect::<Result<_>>()?,
    ))
}
fn field_in(v: &Value, k: &str) -> Result<Field> {
    match &k[..1] {
        "?" if v.is_null() => Ok(Field::Absent),
        "?" => field_in(v, &k[1..]),
        "*" => Ok(Field::List(
            v.as_array()
                .ok_or("document")?
                .iter()
                .map(|x| field_in(x, &k[1..]))
                .collect::<Result<_>>()?,
        )),
        "n" => Ok(tree(v)?.into()),
        "t" => Ok(Field::Text(v.as_str().ok_or("document")?.to_owned())),
        "x" => Ok(Field::Bytes(bytes(v))),
        "u" => Ok(Field::Index(
            v.as_str()
                .ok_or("document")?
                .parse()
                .map_err(|_| "document")?,
        )),
        "b" => Ok(Field::Bool(v.as_bool().ok_or("document")?)),
        _ => Err("document"),
    }
}
fn codec(e: note::Error) -> &'static str {
    match e {
        note::Error::Version => "version",
        _ => "document",
    }
}
fn input(f: &Value) -> Result<FilmStream> {
    let stream = match f["format"].as_str().unwrap_or("events") {
        "events" => from_json(&f["stream"])?,
        "telex" => v2::read_telex(
            std::str::from_utf8(&bytes(&f["bytes_hex"])).map_err(|_| "document")?,
            Nodes::Indexed,
            &Default::default(),
        )
        .map_err(|e| e.code())?,
        "film" => v2::read_film(
            &bytes(&f["bytes_hex"]),
            Nodes::Indexed,
            &Default::default(),
            &Default::default(),
        )
        .map_err(|e| e.code())?,
        _ => return Err("format"),
    };
    v2::validate(&stream, Nodes::Indexed, &Default::default()).map_err(|e| e.code())?;
    Ok(stream)
}
fn loss(_: convert::Error) -> &'static str {
    "unrepresentable"
}
fn run(op: &str, f: &Value) -> Result<Value> {
    let l = Limits::default();
    let profile = if f["profile"] == 2 {
        Profile::Compact
    } else {
        Profile::Performance
    };
    let decode = |v: &Value| note::decode(&bytes(v), l).map_err(codec);
    let encode = |root: &Record| {
        note::encode(root, profile, l)
            .map(|b| hex(&b))
            .map_err(codec)
    };
    match op {
        "equal" => return Ok(json!({"equal":decode(&f["left_hex"])?==decode(&f["right_hex"])?})),
        "read" | "cycle" => {
            let doc = decode(&f["bytes_hex"])?;
            let mut out = json!({"tree":project(&doc.root)});
            if op == "cycle" {
                out["bytes_hex"] = json!(encode(&doc.root)?);
            }
            return Ok(out);
        }
        "import" => {
            let root = if f["format"] == "aeon" {
                convert::from_aeon(f["source"].as_str().ok_or("source")?, l)
            } else {
                convert::from_events(&input(f)?, l)
            }
            .map_err(loss)?;
            return Ok(json!({"tree":project(&root)}));
        }
        "interchange" => {
            let mut s = input(f)?;
            let mut passes = vec![];
            for _ in 0..2 {
                let root = convert::from_events(&s, l).map_err(loss)?;
                s = convert::to_events(&root, true, l).map_err(loss)?;
                passes.push(json!({"tree":project(&root),"stream":to_json(&s)}));
            }
            return Ok(json!({"passes":passes}));
        }
        _ => {}
    }
    let root = tree(&f["tree"])?;
    note::validate(&root, l).map_err(codec)?;
    match op {
        "validate" => Ok(json!({"tree":project(&root)})),
        "write" => Ok(json!({"bytes_hex":encode(&root)?})),
        "recompile" => {
            let text = convert::to_aeon(&root, l).map_err(loss)?;
            let back = convert::from_aeon(&text, l).map_err(loss)?;
            Ok(json!({"tree":project(&back),"expanded":text.starts_with(":aeon = {")}))
        }
        "export" => {
            let s = convert::to_events(
                &root,
                f["projection"] == aes_telex::AEON_DOCUMENT_PROJECTION,
                l,
            )
            .map_err(loss)?;
            match f["format"].as_str() {
                Some("events") => Ok(json!({"stream":to_json(&s)})),
                Some("telex") => Ok(
                    json!({"bytes_hex":hex(v2::write_telex(&s,Nodes::Indexed,&Default::default()).map_err(|e|e.code())?.as_bytes())}),
                ),
                Some("film") => Ok(
                    json!({"bytes_hex":hex(&v2::write_film(&s,Nodes::Indexed,&Default::default(),&Default::default()).map_err(|e|e.code())?)}),
                ),
                _ => Err("format"),
            }
        }
        _ => Err("operation"),
    }
}
fn main() {
    let req: Value = serde_json::from_reader(std::io::stdin()).expect("request");
    assert_eq!(req["protocol"], "cts.protocol.v2");
    let result = run(
        req["operation"].as_str().expect("operation"),
        &req["fixture"],
    );
    let errors = result
        .as_ref()
        .err()
        .map(|e| vec![json!({"code":e})])
        .unwrap_or_default();
    println!(
        "{}",
        json!({"protocol":req["protocol"],"case_id":req["case_id"],"capability":req["capability"],"ok":errors.is_empty(),"errors":errors,"warnings":[],"result":result.unwrap_or(Value::Null)})
    );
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
