//! Private ABI for the TypeScript SDK. Documents own all retained Rust data.
use js_sys::{Array, JsString};
use note_core::{Document, Error, Field, Limits, Profile, Record, Tag};
use wasm_bindgen::prelude::*;

fn error(e: Error) -> JsValue {
    JsValue::from_str(&format!("{e:?}").to_ascii_lowercase())
}

fn limits(values: &[u32]) -> Result<Limits, JsValue> {
    let &[file, payload, records, items, depth] = values else {
        return Err(error(Error::Shape));
    };
    Ok(Limits {
        file_bytes: file as usize,
        payload_bytes: payload as usize,
        records: records as usize,
        list_items: items as usize,
        depth: depth as usize,
    })
}

fn profile(p: u8) -> Result<Profile, JsValue> {
    match p {
        1 => Ok(Profile::Performance),
        2 => Ok(Profile::Compact),
        _ => Err(error(Error::Profile)),
    }
}

fn interchange(e: note_interop::Error) -> JsValue {
    match e {
        note_interop::Error::Note(inner) => error(inner),
        _ => JsValue::from_str(&format!("{e:?}").to_ascii_lowercase()),
    }
}

fn imported(root: Result<Record, note_interop::Error>, limits: Limits) -> Result<Handle, JsValue> {
    Ok(Handle {
        doc: Document {
            profile: Profile::Performance,
            root: root.map_err(interchange)?,
        },
        limits,
    })
}

#[wasm_bindgen]
pub struct Handle {
    doc: Document,
    limits: Limits,
}

#[wasm_bindgen]
impl Handle {
    pub fn open(bytes: &[u8], budgets: &[u32]) -> Result<Handle, JsValue> {
        let limits = limits(budgets)?;
        let doc = note_core::decode(bytes, limits).map_err(error)?;
        Ok(Self { doc, limits })
    }

    pub fn create(tree: JsValue, budgets: &[u32]) -> Result<Handle, JsValue> {
        let limits = limits(budgets)?;
        let root = TreeReader(limits).record(tree, 0).map_err(error)?;
        // Validate the model through the same core path as native writes.
        // No file is requested yet, so only the positional budget applies.
        note_core::encode(
            &root,
            Profile::Performance,
            Limits {
                file_bytes: usize::MAX,
                ..limits
            },
        )
        .map_err(error)?;
        Ok(Self {
            doc: Document {
                profile: Profile::Performance,
                root,
            },
            limits,
        })
    }

    pub fn from_aeon(input: &str, budgets: &[u32]) -> Result<Handle, JsValue> {
        let limits = limits(budgets)?;
        imported(note_interop::from_aeon(input, limits), limits)
    }

    pub fn to_aeon(&self) -> Result<String, JsValue> {
        note_interop::to_aeon(&self.doc.root, self.limits).map_err(interchange)
    }

    pub fn from_telex(input: &str, budgets: &[u32]) -> Result<Handle, JsValue> {
        let limits = limits(budgets)?;
        imported(note_interop::from_telex(input, limits), limits)
    }

    pub fn to_telex(&self) -> Result<String, JsValue> {
        note_interop::to_telex(&self.doc.root, self.limits).map_err(interchange)
    }

    pub fn from_film(input: &[u8], budgets: &[u32]) -> Result<Handle, JsValue> {
        let limits = limits(budgets)?;
        imported(note_interop::from_film(input, limits), limits)
    }

    pub fn to_film(&self) -> Result<Vec<u8>, JsValue> {
        note_interop::to_film(&self.doc.root, self.limits).map_err(interchange)
    }

    pub fn profile(&self) -> u8 {
        self.doc.profile as u8
    }
    pub fn encode(&self, p: u8) -> Result<Vec<u8>, JsValue> {
        note_core::encode(&self.doc.root, profile(p)?, self.limits).map_err(error)
    }
    pub fn tree(&self) -> JsValue {
        project(&self.doc.root)
    }
    pub fn equals(&self, other: &Handle) -> bool {
        self.doc == other.doc
    }
}

#[wasm_bindgen]
pub fn wire_tree(bytes: &[u8], budgets: &[u32]) -> Result<JsValue, JsValue> {
    Ok(project(
        &note_core::decode_wire(bytes, limits(budgets)?)
            .map_err(error)?
            .root,
    ))
}

fn project(record: &Record) -> JsValue {
    let a = Array::new();
    a.push(&JsValue::from(record.tag as u8));
    for field in &record.fields {
        a.push(&output(field));
    }
    a.into()
}
fn output(field: &Field) -> JsValue {
    match field {
        Field::Absent => JsValue::NULL,
        Field::Bool(b) => JsValue::from(*b),
        Field::Text(s) => JsValue::from_str(s),
        Field::Bytes(data) => {
            JsValue::from_str(&data.iter().map(|v| format!("{v:02x}")).collect::<String>())
        }
        Field::Index(i) => JsValue::from_str(&i.to_string()),
        Field::Node(n) => project(n),
        Field::List(items) => items.iter().map(output).collect::<Array>().into(),
    }
}

struct TreeReader(Limits);

fn array(x: JsValue) -> Result<Array, Error> {
    if !Array::is_array(&x) {
        return Err(Error::Shape);
    }
    Ok(x.unchecked_into())
}

fn charge(left: &mut usize, n: usize) -> Result<(), Error> {
    *left = left.checked_sub(n).ok_or(Error::Limit)?;
    Ok(())
}

impl TreeReader {
    fn record(&mut self, x: JsValue, depth: usize) -> Result<Record, Error> {
        if depth > self.0.depth.min(64) {
            return Err(Error::Limit);
        }
        charge(&mut self.0.records, 1)?;
        let a = array(x)?;
        let id = a.get(0).as_f64().ok_or(Error::Tag)?;
        if id != f64::from(id as u8) {
            return Err(Error::Tag);
        }
        let tag = Tag::try_from(id as u8)?;
        let types = tag.schema().split_ascii_whitespace();
        if a.length() as usize != types.clone().count() + 1 {
            return Err(Error::Shape);
        }
        let mut fields = Vec::new();
        for (i, t) in types.enumerate() {
            fields.push(self.field(a.get(i as u32 + 1), t.as_bytes(), depth)?);
        }
        Ok(Record::new(tag, fields))
    }

    fn field(&mut self, x: JsValue, t: &[u8], depth: usize) -> Result<Field, Error> {
        match t[0] {
            b'?' if x.is_null() => Ok(Field::Absent),
            b'?' => self.field(x, &t[1..], depth),
            b'n' => Ok(self.record(x, depth + 1)?.into()),
            b'*' => {
                let list = array(x)?;
                let len = list.length();
                charge(&mut self.0.list_items, len as usize)?;
                let mut items = Vec::new();
                for i in 0..len {
                    items.push(self.field(list.get(i), &t[1..], depth)?);
                }
                Ok(Field::List(items))
            }
            b'b' => x.as_bool().map(Field::Bool).ok_or(Error::Shape),
            b't' | b'x' | b'u' => {
                if !x.is_string() {
                    return Err(Error::Shape);
                }
                let s: JsString = x.unchecked_into();
                let len = s.length() as usize;
                match t[0] {
                    b'u' if len > 20 => return Err(Error::Shape),
                    b'x' => charge(&mut self.0.payload_bytes, len / 2)?,
                    b't' if len > self.0.payload_bytes => return Err(Error::Limit),
                    _ => {}
                }
                if !s.is_well_formed() {
                    return Err(Error::Utf8);
                }
                let text = String::from(s);
                match t[0] {
                    b'u' => {
                        let i = text.parse::<u64>().map_err(|_| Error::Shape)?;
                        if i.to_string() != text {
                            return Err(Error::Shape);
                        }
                        Ok(Field::Index(i))
                    }
                    b'x' => {
                        if text.is_empty()
                            || !text.len().is_multiple_of(2)
                            || !text
                                .bytes()
                                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                        {
                            return Err(Error::Binary);
                        }
                        let bytes = (0..text.len())
                            .step_by(2)
                            .map(|i| {
                                u8::from_str_radix(&text[i..i + 2], 16).map_err(|_| Error::Binary)
                            })
                            .collect::<Result<Vec<_>, _>>()?;
                        Ok(Field::Bytes(bytes))
                    }
                    _ => {
                        charge(&mut self.0.payload_bytes, text.len())?;
                        Ok(Field::Text(text))
                    }
                }
            }
            _ => Err(Error::Shape),
        }
    }
}
