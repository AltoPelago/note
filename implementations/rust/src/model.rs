use crate::{Error, Result};

/// Positional fields. Present optional values use the underlying field directly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Field {
    Absent,
    Text(String),
    Bytes(Vec<u8>),
    Index(u64),
    Bool(bool),
    Node(Box<Record>),
    List(Vec<Field>),
}
impl From<Record> for Field {
    fn from(value: Record) -> Self {
        Self::Node(Box::new(value))
    }
}
impl From<&str> for Field {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

/// A record's field order follows the positional table in section 2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub tag: Tag,
    pub fields: Vec<Field>,
}
impl Record {
    pub fn new(tag: Tag, fields: Vec<Field>) -> Self {
        Self { tag, fields }
    }
}

// Prefix '?' means optional, '*' means list. Other codes follow wire section 2.
macro_rules! tags {
    ($($id:literal $tag:ident $schema:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Tag { $($tag = $id),+ }
        impl TryFrom<u8> for Tag {
            type Error = Error;
            fn try_from(id: u8) -> Result<Self> {
                match id { $($id => Ok(Self::$tag),)+ _ => Err(Error::Tag) }
            }
        }
        impl Tag {
            /// Field grammar for language bindings. See the Note positional table.
            pub fn schema(self) -> &'static str {
                match self { $(Self::$tag => $schema),+ }
            }
        }
    };
}
tags! {
  1 Document "?n *n", 2 Header "*n", 3 HeaderField "t n",
  4 Binding "t ?t ?t *n n", 5 AttributeEntry "t n", 6 Attribute "?t ?t ?n *n *n",
  7 TypedValue "?t ?t *n n", 8 Number "t", 9 Infinity "t", 10 Nan "t",
  11 Null "t t", 12 String "t", 13 Toggle "t", 14 Boolean "t", 15 Hex "t",
  16 Separator "t", 17 Encoding "t", 18 Radix "t", 19 Date "t", 20 DateTime "t",
  21 Time "t", 22 Address "n t t", 23 Node "t ?t **n ?t *n", 24 List "*n",
  25 Tuple "*n", 26 Object "*n", 27 Reference "t *n", 28 Key "t", 29 Index "u",
  30 Trimtick "t", 31 Sansa "t *n ?n b t", 32 Member "t b", 33 Position "u",
  34 Range "?u ?u", 35 Parent "", 36 AttributeSpace "", 37 LocalSpace "t",
  38 Direct "", 39 Descendant "", 40 Pattern "t", 41 SemanticType "t",
  42 RepresentationKind "t", 43 Expression "*n", 44 Term "t *n **n *n",
  45 Token "t", 46 Quoted "t", 47 AttributeSegment "t", 48 Symbol "t",
  49 Base64 "x", 50 Inline "x", 51 Embed "x",
}
