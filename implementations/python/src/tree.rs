//! Conversion uses the core's positional schema. Only plain Python data is admitted.
use super::{Budget, Record, codec, failure};
use note_core::{Field, Tag};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes, PyInt, PyList, PyString};

pub fn project<'py>(py: Python<'py>, node: &Record) -> PyResult<Bound<'py, PyList>> {
    let result = PyList::empty(py);
    result.append(node.tag as u8)?;
    append(&result, &node.fields)?;
    Ok(result)
}

fn append(list: &Bound<'_, PyList>, fields: &[Field]) -> PyResult<()> {
    let py = list.py();
    for f in fields {
        match f {
            Field::Absent => list.append(py.None())?,
            Field::Bool(b) => list.append(*b)?,
            Field::Text(s) => list.append(s)?,
            Field::Index(i) => list.append(i.to_string())?,
            Field::Bytes(data) => list.append(PyBytes::new(py, data).call_method0("hex")?)?,
            Field::Node(n) => list.append(project(py, n)?)?,
            Field::List(items) => {
                let inner = PyList::empty(py);
                append(&inner, items)?;
                list.append(inner)?;
            }
        }
    }
    Ok(())
}

fn charge(remaining: &mut usize, amount: usize) -> PyResult<()> {
    *remaining = remaining
        .checked_sub(amount)
        .ok_or_else(|| failure("limit"))?;
    Ok(())
}

pub fn read(tree: &Bound<'_, PyAny>, mut limits: Budget) -> PyResult<Record> {
    record(tree, 0, &mut limits)
}

fn record(x: &Bound<'_, PyAny>, depth: usize, left: &mut Budget) -> PyResult<Record> {
    if depth > left.depth.min(64) {
        return Err(failure("limit"));
    }
    charge(&mut left.records, 1)?;
    let a = x.cast_exact::<PyList>().map_err(|_| failure("shape"))?;
    let id = a.get_item(0).map_err(|_| failure("tag"))?;
    let id = id
        .cast_exact::<PyInt>()
        .map_err(|_| failure("tag"))?
        .extract::<u8>()
        .map_err(|_| failure("tag"))?;
    let tag = Tag::try_from(id).map_err(codec)?;
    let schema = tag.schema().split_ascii_whitespace();
    if a.len() != 1 + schema.clone().count() {
        return Err(failure("shape"));
    }
    let mut fields = Vec::new();
    for (i, ty) in schema.enumerate() {
        fields.push(field(&a.get_item(i + 1)?, ty.as_bytes(), depth, left)?);
    }
    Ok(Record::new(tag, fields))
}

fn field(x: &Bound<'_, PyAny>, ty: &[u8], depth: usize, left: &mut Budget) -> PyResult<Field> {
    Ok(match ty[0] {
        b'?' if x.is_none() => Field::Absent,
        b'?' => field(x, &ty[1..], depth, left)?,
        b'n' => record(x, depth + 1, left)?.into(),
        b'*' => {
            let list = x.cast_exact::<PyList>().map_err(|_| failure("shape"))?;
            let count = list.len();
            charge(&mut left.list_items, count)?;
            let mut items = Vec::new();
            for i in 0..count {
                items.push(field(&list.get_item(i)?, &ty[1..], depth, left)?);
            }
            Field::List(items)
        }
        b'b' => Field::Bool(
            x.cast_exact::<PyBool>()
                .map_err(|_| failure("shape"))?
                .is_true(),
        ),
        kind => {
            let s = x.cast_exact::<PyString>().map_err(|_| failure("shape"))?;
            let len = s.len()?;
            match kind {
                b'u' if len > 20 => return Err(failure("shape")),
                b'x' => charge(&mut left.payload_bytes, len / 2)?,
                b't' if len > left.payload_bytes => return Err(failure("limit")),
                _ => {}
            }
            let text = s.to_str().map_err(|_| failure("utf8"))?;
            match kind {
                b'u' => {
                    let n = text.parse::<u64>().map_err(|_| failure("shape"))?;
                    if n.to_string() != text {
                        return Err(failure("shape"));
                    }
                    Field::Index(n)
                }
                b'x' => {
                    if text.is_empty()
                        || !text.len().is_multiple_of(2)
                        || !text
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                    {
                        return Err(failure("binary"));
                    }
                    let mut data = Vec::new();
                    for i in (0..text.len()).step_by(2) {
                        data.push(
                            u8::from_str_radix(&text[i..i + 2], 16)
                                .map_err(|_| failure("binary"))?,
                        );
                    }
                    Field::Bytes(data)
                }
                _ => {
                    charge(&mut left.payload_bytes, text.len())?;
                    Field::Text(text.to_owned())
                }
            }
        }
    })
}
