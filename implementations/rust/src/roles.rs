// Called only after positional shape checks. Child roles are checked before
// dereferencing their positional fields.
use crate::{Error, Field, Record, Result, Tag};
use std::collections::HashSet;

impl Field {
    fn node(&self) -> Result<&Record> {
        if let Self::Node(n) = self {
            Ok(n)
        } else {
            Err(Error::Role)
        }
    }
    fn list(&self) -> Result<&[Self]> {
        if let Self::List(v) = self {
            Ok(v)
        } else {
            Err(Error::Role)
        }
    }
    fn text(&self) -> Option<&str> {
        if let Self::Text(s) = self {
            Some(s)
        } else {
            None
        }
    }
    fn absent(&self) -> bool {
        matches!(self, Self::Absent)
    }
    fn expect(&self, tag: Tag) -> Result<&Record> {
        let r = self.node()?;
        if r.tag != tag {
            return Err(Error::Role);
        }
        Ok(r)
    }
    fn each(&self, allowed: impl Fn(Tag) -> bool) -> Result<()> {
        for child in self.list()? {
            if !allowed(child.node()?.tag) {
                return Err(Error::Role);
            }
        }
        Ok(())
    }
    fn value(&self, datatype: Option<&str>) -> Result<()> {
        let tag = self.node()?.tag;
        if !matches!(tag as u8,7..=27|30|48..=51) {
            return Err(Error::Role);
        }
        match (tag, datatype) {
            (Tag::Base64, Some("base64"))
            | (Tag::Inline, Some("inline"))
            | (Tag::Embed, Some("embed")) => Ok(()),
            (Tag::Base64 | Tag::Inline | Tag::Embed, _) | (_, Some("base64")) => {
                Err(Error::Datatype)
            }
            _ => Ok(()),
        }
    }
}

pub fn syntax(record: &Record) -> Result<()> {
    let f = &record.fields;
    match record.tag {
        Tag::Document => {
            if !f[0].absent() {
                f[0].expect(Tag::Header).map_err(|_| Error::Document)?;
            }
            f[1].each(|t| t == Tag::Binding)
                .map_err(|_| Error::Document)
        }
        Tag::Header => f[0]
            .each(|t| t == Tag::HeaderField)
            .map_err(|_| Error::Header),
        Tag::Object => f[0].each(|t| t == Tag::Binding).map_err(|_| Error::Object),
        Tag::Reference => f[1]
            .each(|t| matches!(t, Tag::Key | Tag::Index | Tag::AttributeSegment))
            .map_err(|_| Error::Reference),
        _ => Ok(()),
    }
}

fn unique<'a>(items: &'a Field, tag: Tag, keys: &mut HashSet<&'a str>) -> Result<()> {
    for item in items.list()? {
        let key = item.expect(tag)?.fields[0].text().ok_or(Error::Shape)?;
        if !keys.insert(key) {
            return Err(Error::Duplicate);
        }
    }
    Ok(())
}
fn map(items: &Field, tag: Tag) -> Result<()> {
    unique(items, tag, &mut HashSet::new())
}

fn descend(field: &Field) -> Result<()> {
    match field {
        Field::Node(child) => validate(child),
        Field::List(items) => {
            for item in items {
                descend(item)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}
pub fn validate(record: &Record) -> Result<()> {
    use Tag::*;
    let f = &record.fields;
    for field in f {
        descend(field)?;
    }
    match record.tag {
        Document => map(&f[1], Binding)?,
        Header => map(&f[0], HeaderField)?,
        HeaderField => f[1].value(None)?,
        Binding => {
            map(&f[3], AttributeEntry)?;
            f[4].value(f[2].text())?;
        }
        AttributeEntry => {
            f[1].expect(Attribute)?;
        }
        Attribute => {
            if !f[2].absent() {
                f[2].value(f[1].text())?;
            }
            map(&f[3], AttributeEntry)?;
            map(&f[4], AttributeEntry)?;
        }
        TypedValue => {
            map(&f[2], AttributeEntry)?;
            f[3].value(f[1].text())?;
        }
        Null if !matches!(f[0].text(), Some("reserved" | "reason")) => return Err(Error::Mode),
        Address => {
            if f[0].expect(Sansa)?.fields[4] != f[2] {
                return Err(Error::Canonical);
            }
        }
        Node => {
            let mut keys = HashSet::new();
            for block in f[2].list()? {
                unique(block, AttributeEntry, &mut keys)?;
            }
            for child in f[4].list()? {
                child.value(None)?;
            }
        }
        List | Tuple => {
            for item in f[0].list()? {
                item.value(None)?;
            }
        }
        Object => map(&f[0], Binding)?,
        Reference if !matches!(f[0].text(), Some("clone" | "pointer")) => return Err(Error::Kind),
        Sansa => {
            if !matches!(f[0].text(), Some("absolute" | "contextual")) {
                return Err(Error::Root);
            }
            f[1].each(|t| matches!(t as u8, 32..=42))?;
            if !f[2].absent() {
                f[2].expect(Expression)?;
            }
        }
        Expression => f[0].each(|t| t == Term)?,
        Term => {
            f[1].each(|t| t == Term)?;
            for group in f[2].list()? {
                group.each(|t| t == Term)?;
            }
            f[3].each(|t| matches!(t, Number | Token | Quoted))?;
        }
        _ => {}
    }
    Ok(())
}
