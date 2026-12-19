// Only called after core shape and role validation. Recompile before returning text.
use super::*;
use base64::{Engine, engine::general_purpose::URL_SAFE};
use std::fmt::Write;

fn record(f: &F) -> &Record {
    let F::Node(n) = f else {
        unreachable!("validated node")
    };
    n
}
fn items(f: &F) -> &[F] {
    let F::List(v) = f else {
        unreachable!("validated list")
    };
    v
}
fn text(f: &F) -> &str {
    let F::Text(s) = f else {
        unreachable!("validated text")
    };
    s
}
pub fn quote(s: &str, delimiter: char) -> String {
    let mut out = String::new();
    out.push(delimiter);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            c if c == delimiter => {
                out.push('\\');
                out.push(c);
            }
            c if c.is_control() => write!(out, "\\u{{{:x}}}", c as u32).unwrap(),
            c => out.push(c),
        }
    }
    out.push(delimiter);
    out
}
pub fn name(s: &str) -> String {
    quote(s, '"')
}
pub fn metadata(id: Option<&str>, attrs: &str, dt: Option<&str>) -> String {
    let mut out = String::new();
    if let Some(s) = id {
        write!(out, "\\{s}\\").unwrap();
    }
    out.push_str(attrs);
    if let Some(s) = dt {
        out.push(':');
        out.push_str(s);
    }
    out
}
fn optional(f: &F) -> Option<&str> {
    if let F::Text(s) = f { Some(s) } else { None }
}
fn join(entries: &F, convert: fn(&Record) -> Result<String>) -> Result<String> {
    Ok(items(entries)
        .iter()
        .map(|x| convert(record(x)))
        .collect::<Result<Vec<_>>>()?
        .join(", "))
}
fn attrs(a: &F) -> Result<String> {
    if items(a).is_empty() {
        Ok(String::new())
    } else {
        Ok(format!("@{{{}}}", join(a, attribute)?))
    }
}
fn attribute(r: &Record) -> Result<String> {
    let f = &record(&r.fields[1]).fields;
    if let F::Node(child) = &f[2]
        && child.tag == Tag::Node
    {
        // A node declares its own attribute key. The full tree check also
        // rejects mismatched keys and unrepresentable outer metadata.
        return value(child);
    }
    let meta = metadata(optional(&f[0]), &attrs(&f[3])?, optional(&f[1]));
    let rhs = if f[2] == F::Absent {
        format!("{{{}}}", join(&f[4], attribute)?)
    } else {
        value(record(&f[2]))?
    };
    Ok(format!("{}{meta} = {rhs}", name(text(&r.fields[0]))))
}
fn binding(r: &Record) -> Result<String> {
    let f = &r.fields;
    let key = text(&f[0]);
    let v = record(f.last().unwrap());
    if v.tag == Tag::Node {
        if key != text(&v.fields[0]) {
            return Err(Error::Lossy);
        }
        return value(v);
    }
    let meta = if r.tag == Tag::Binding {
        metadata(optional(&f[1]), &attrs(&f[3])?, optional(&f[2]))
    } else {
        String::new()
    };
    if r.tag == Tag::HeaderField && v.tag == Tag::TypedValue {
        return Ok(format!("{}{}", name(key), value(v)?));
    }
    Ok(format!("{}{meta} = {}", name(key), value(v)?))
}
fn value(v: &Record) -> Result<String> {
    let f = &v.fields;
    Ok(match v.tag {
        Tag::TypedValue => format!(
            "{} = {}",
            metadata(optional(&f[0]), &attrs(&f[2])?, optional(&f[1])),
            value(record(&f[3]))?
        ),
        Tag::String => name(text(&f[0])),
        Tag::Trimtick => format!(">{}", quote(text(&f[0]), '`')),
        Tag::Symbol => quote(text(&f[0]), '|'),
        Tag::Null => format!(
            "!{}",
            if text(&f[0]) == "reason" {
                name(text(&f[1]))
            } else {
                text(&f[1]).into()
            }
        ),
        Tag::List => format!("[{}]", join(&f[0], value)?),
        Tag::Tuple => format!("({})", join(&f[0], value)?),
        Tag::Object => format!("{{{}}}", join(&f[0], binding)?),
        Tag::Node => {
            let mut blocks = String::new();
            for block in items(&f[2]) {
                write!(blocks, "@{{{}}}", join(block, attribute)?).unwrap();
            }
            let meta = metadata(optional(&f[1]), &blocks, optional(&f[3]));
            format!("<{}{meta}({})>", name(text(&f[0])), join(&f[4], value)?)
        }
        Tag::Reference => {
            let mut s = String::from(if text(&f[0]) == "clone" { "~" } else { "~>" });
            for (i, part) in items(&f[1]).iter().enumerate() {
                let seg = record(part);
                match &seg.fields[0] {
                    F::Index(n) => write!(s, "[{n}]").unwrap(),
                    F::Text(k) => {
                        if seg.tag == Tag::AttributeSegment {
                            s.push_str(".@.");
                        } else if i != 0 {
                            s.push('.');
                        }
                        write!(s, "[{}]", name(k)).unwrap();
                    }
                    _ => return Err(Error::Unsupported),
                }
            }
            s
        }
        Tag::Base64 | Tag::Inline | Tag::Embed => {
            let F::Bytes(data) = &f[0] else {
                return Err(Error::Unsupported);
            };
            format!("&{}", URL_SAFE.encode(data))
        }
        Tag::Address => text(&f[1]).into(),
        _ => text(&f[0]).into(),
    })
}
pub fn source(root: &Record) -> Result<String> {
    let mut result = String::new();
    if let F::Node(h) = &root.fields[0] {
        writeln!(result, "aeon:header = {{{}}}", join(&h.fields[0], binding)?).unwrap();
    }
    for item in items(&root.fields[1]) {
        writeln!(result, "{}", binding(record(item))?).unwrap();
    }
    Ok(result)
}
