use crate::{Error, Field, Limits, Record, Result, Tag, roles};

fn charge(budget: &mut usize, n: usize) -> Result<()> {
    *budget = budget.checked_sub(n).ok_or(Error::Limit)?;
    Ok(())
}
fn enter(budget: &mut Limits, depth: usize) -> Result<()> {
    if depth > budget.depth.min(64) {
        return Err(Error::Limit);
    }
    charge(&mut budget.records, 1)
}

struct Reader<'a> {
    data: &'a [u8],
    budget: Limits,
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (value, tail) = self.data.split_at_checked(n).ok_or(Error::Truncated)?;
        self.data = tail;
        Ok(value)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn flag(&mut self) -> Result<bool> {
        match self.byte()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(Error::Flag),
        }
    }
    fn length(&mut self) -> Result<usize> {
        let mut value = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            if (shift == 63 && b > 1) || (shift > 0 && b == 0) {
                return Err(Error::Varint);
            }
            value |= ((b & 127) as u64) << shift;
            if b < 128 {
                if value > self.data.len() as u64 {
                    return Err(Error::Truncated);
                }
                return Ok(value as usize);
            }
        }
        Err(Error::Varint)
    }
    fn field(&mut self, code: &[u8], depth: usize) -> Result<Field> {
        Ok(match code[0] {
            b'?' => {
                if self.flag()? {
                    self.field(&code[1..], depth)?
                } else {
                    Field::Absent
                }
            }
            b'*' => {
                let n = self.length()?;
                charge(&mut self.budget.list_items, n)?;
                let mut fields = Vec::new();
                for _ in 0..n {
                    fields.push(self.field(&code[1..], depth)?);
                }
                Field::List(fields)
            }
            b'n' => self.record(depth + 1)?.into(),
            b'b' => Field::Bool(self.flag()?),
            b'u' => Field::Index(u64::from_le_bytes(self.take(8)?.try_into().unwrap())),
            b't' => {
                let n = self.length()?;
                Field::Text(
                    std::str::from_utf8(self.take(n)?)
                        .map_err(|_| Error::Utf8)?
                        .to_owned(),
                )
            }
            b'x' => {
                let n = self.length()?;
                if n == 0 {
                    return Err(Error::Binary);
                }
                Field::Bytes(self.take(n)?.to_vec())
            }
            _ => unreachable!("internal schema"),
        })
    }
    fn record(&mut self, depth: usize) -> Result<Record> {
        enter(&mut self.budget, depth)?;
        let tag = Tag::try_from(self.byte()?)?;
        let mut fields = Vec::new();
        for code in tag.schema().split_ascii_whitespace() {
            fields.push(self.field(code.as_bytes(), depth)?);
        }
        let record = Record::new(tag, fields);
        roles::syntax(&record)?;
        Ok(record)
    }
}

pub fn parse(data: &[u8], budget: Limits) -> Result<Record> {
    let mut input = Reader { data, budget };
    let root = input.record(0)?;
    if root.tag != Tag::Document {
        return Err(Error::Document);
    }
    if !input.data.is_empty() {
        return Err(Error::Trailing);
    }
    Ok(root)
}

struct Writer {
    raw: Vec<u8>,
    budget: Limits,
}
impl Writer {
    fn put(&mut self, bytes: &[u8]) -> Result<()> {
        charge(&mut self.budget.payload_bytes, bytes.len())?;
        self.raw.extend_from_slice(bytes);
        Ok(())
    }
    fn length(&mut self, mut n: usize) -> Result<()> {
        while n >= 128 {
            self.put(&[n as u8 | 128])?;
            n >>= 7;
        }
        self.put(&[n as u8])
    }
    fn field(&mut self, code: &[u8], field: &Field, depth: usize) -> Result<()> {
        match (code[0], field) {
            (b'?', Field::Absent) => self.put(&[0]),
            (b'?', _) => {
                self.put(&[1])?;
                self.field(&code[1..], field, depth)
            }
            (b'*', Field::List(items)) => {
                charge(&mut self.budget.list_items, items.len())?;
                self.length(items.len())?;
                for item in items {
                    self.field(&code[1..], item, depth)?;
                }
                Ok(())
            }
            (b'n', Field::Node(child)) => self.record(child, depth + 1),
            (b'b', Field::Bool(b)) => self.put(&[u8::from(*b)]),
            (b'u', Field::Index(i)) => self.put(&i.to_le_bytes()),
            (b't', Field::Text(s)) => {
                self.length(s.len())?;
                self.put(s.as_bytes())
            }
            (b'x', Field::Bytes(b)) => {
                if b.is_empty() {
                    return Err(Error::Binary);
                }
                self.length(b.len())?;
                self.put(b)
            }
            _ => Err(Error::Shape),
        }
    }
    fn record(&mut self, r: &Record, depth: usize) -> Result<()> {
        enter(&mut self.budget, depth)?;
        self.put(&[r.tag as u8])?;
        let mut fields = r.fields.iter();
        for code in r.tag.schema().split_ascii_whitespace() {
            self.field(code.as_bytes(), fields.next().ok_or(Error::Shape)?, depth)?;
        }
        if fields.next().is_some() {
            return Err(Error::Shape);
        }
        roles::syntax(r)
    }
}
pub fn serialize(root: &Record, budget: Limits) -> Result<Vec<u8>> {
    if root.tag != Tag::Document {
        return Err(Error::Document);
    }
    let mut writer = Writer {
        raw: Vec::new(),
        budget,
    };
    writer.record(root, 0)?;
    Ok(writer.raw)
}
