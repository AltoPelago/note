use super::*;
use aeon_core::{
    AttributeValue, Binding, NullLiteralMode, QualifierArgument, QualifierTerm, ReferenceSegment,
    SansaAddress, SansaRoot, SansaSelector as S, Value,
};
use base64::{
    Engine,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use std::collections::BTreeMap;

pub fn convert(bindings: &[Binding]) -> Result<Record> {
    let mut header = None;
    let mut body = vec![];
    for b in bindings {
        if !b.is_header {
            body.push(binding(b)?);
            continue;
        }
        let fields = header.get_or_insert_with(Vec::new);
        if REVISED {
            fields.push(header_field(&b.key, b)?);
        } else if b.key == "aeon:header" {
            if b.structural_id.is_some() || b.datatype.is_some() || !b.attributes.is_empty() {
                return Err(Error::Unsupported);
            }
            let Value::ObjectNode { bindings } = &b.value else {
                return Err(Error::Unsupported);
            };
            for item in bindings {
                fields.push(header_field(&item.key, item)?);
            }
        } else {
            fields.push(header_field(
                b.key.strip_prefix("aeon:").ok_or(Error::Unsupported)?,
                b,
            )?);
        }
    }
    let h = header.map_or(F::Absent, |fields| node(Tag::Header, vec![F::List(fields)]));
    Ok(Record::new(Tag::Document, vec![h, F::List(body)]))
}
fn header_field(key: &str, b: &Binding) -> Result<F> {
    let v = value(&b.value, b.datatype.as_deref())?;
    let v = if b.structural_id.is_some() || b.datatype.is_some() || !b.attributes.is_empty() {
        node(
            Tag::TypedValue,
            vec![
                opt(b.structural_id.as_deref()),
                opt(b.datatype.as_deref()),
                attrs(&b.attributes, &b.attribute_order)?,
                v,
            ],
        )
    } else {
        v
    };
    Ok(node(Tag::HeaderField, vec![key.into(), v]))
}

fn binding(b: &Binding) -> Result<F> {
    Ok(node(
        Tag::Binding,
        vec![
            b.key.as_str().into(),
            opt(b.structural_id.as_deref()),
            opt(b.datatype.as_deref()),
            attrs(&b.attributes, &b.attribute_order)?,
            value(&b.value, b.datatype.as_deref())?,
        ],
    ))
}
fn attrs(map: &BTreeMap<String, AttributeValue>, order: &[String]) -> Result<F> {
    if order.len() != map.len() {
        return Err(Error::Unsupported);
    }
    list(order, |key| {
        let a = map.get(key).ok_or(Error::Unsupported)?;
        let child = a
            .value
            .as_ref()
            .map(|v| value(v, a.datatype.as_deref()))
            .transpose()?
            .unwrap_or(F::Absent);
        let attr = node(
            Tag::Attribute,
            vec![
                opt(a.structural_id.as_deref()),
                opt(a.datatype.as_deref()),
                child,
                attrs(&a.nested_attrs, &a.nested_attr_order)?,
                attrs(&a.object_members, &a.object_member_order)?,
            ],
        );
        Ok(node(Tag::AttributeEntry, vec![key.as_str().into(), attr]))
    })
}
fn value(v: &Value, datatype: Option<&str>) -> Result<F> {
    use Value::*;
    Ok(match v {
        TypedValue {
            structural_id,
            datatype,
            attributes,
            attribute_order,
            value: inner,
        } => node(
            Tag::TypedValue,
            vec![
                opt(structural_id.as_deref()),
                opt(datatype.as_deref()),
                attrs(attributes, attribute_order)?,
                value(inner, datatype.as_deref())?,
            ],
        ),
        NumberLiteral { raw } => scalar(Tag::Number, raw),
        InfinityLiteral { raw, .. } => scalar(Tag::Infinity, raw),
        NaNLiteral { raw, .. } => scalar(Tag::Nan, raw),
        NullLiteral { mode, value, .. } => node(
            Tag::Null,
            vec![
                match mode {
                    NullLiteralMode::Reserved => "reserved",
                    NullLiteralMode::Reason => "reason",
                }
                .into(),
                value.as_str().into(),
            ],
        ),
        StringLiteral {
            value, trimticks, ..
        } => scalar(
            if trimticks.is_some() {
                Tag::Trimtick
            } else {
                Tag::String
            },
            value,
        ),
        SymbolicLiteral { value, .. } => scalar(Tag::Symbol, value),
        ToggleLiteral { raw } => scalar(Tag::Toggle, raw),
        BooleanLiteral { raw } => scalar(Tag::Boolean, raw),
        HexLiteral { raw, .. } => scalar(Tag::Hex, raw),
        SeparatorLiteral { raw } => scalar(Tag::Separator, raw),
        EncodingLiteral { raw } => encoding(raw, datatype)?,
        RadixLiteral { raw } => scalar(Tag::Radix, raw),
        DateLiteral { raw } => scalar(Tag::Date, raw),
        DateTimeLiteral { raw } => scalar(Tag::DateTime, raw),
        TimeLiteral { raw } => scalar(Tag::Time, raw),
        SansaAddressLiteral {
            address,
            raw,
            canonical,
        } => node(
            Tag::Address,
            vec![
                address_record(address)?,
                raw.as_str().into(),
                canonical.as_str().into(),
            ],
        ),
        NodeLiteral {
            tag,
            structural_id,
            attributes,
            attribute_order,
            datatype,
            children,
            ..
        } => {
            let mut rest = attribute_order.as_slice();
            let blocks = list(attributes, |block| {
                let (order, tail) = rest
                    .split_at_checked(block.len())
                    .ok_or(Error::Unsupported)?;
                rest = tail;
                attrs(block, order)
            })?;
            if !rest.is_empty() {
                return Err(Error::Unsupported);
            }
            node(
                Tag::Node,
                vec![
                    tag.as_str().into(),
                    opt(structural_id.as_deref()),
                    blocks,
                    opt(datatype.as_deref()),
                    list(children, |v| value(v, None))?,
                ],
            )
        }
        ListNode { items } | TupleLiteral { items } => node(
            if matches!(v, ListNode { .. }) {
                Tag::List
            } else {
                Tag::Tuple
            },
            vec![list(items, |v| value(v, None))?],
        ),
        ObjectNode { bindings } => node(Tag::Object, vec![list(bindings, binding)?]),
        CloneReference { segments, .. } | PointerReference { segments, .. } => node(
            Tag::Reference,
            vec![
                if matches!(v, CloneReference { .. }) {
                    "clone"
                } else {
                    "pointer"
                }
                .into(),
                list(segments, |s| {
                    Ok(match s {
                        ReferenceSegment::Key(k) => scalar(Tag::Key, k),
                        ReferenceSegment::Attr(k) => scalar(Tag::AttributeSegment, k),
                        ReferenceSegment::Index(i) => node(Tag::Index, vec![F::Index(*i as u64)]),
                    })
                })?,
            ],
        ),
        // The 1.0 provider's enum is exhaustive. Only the 2.0 provider
        // can supply the independent prose variant.
        #[allow(unreachable_patterns)]
        other => extension(other)?,
    })
}

fn encoding(raw: &str, dt: Option<&str>) -> Result<F> {
    let tag = match dt {
        Some("base64") => Tag::Base64,
        Some("inline") => Tag::Inline,
        Some("embed") => Tag::Embed,
        _ => return Ok(scalar(Tag::Encoding, raw)),
    };
    let data = raw.strip_prefix('&').ok_or(Error::Unsupported)?;
    match URL_SAFE
        .decode(data)
        .or_else(|_| URL_SAFE_NO_PAD.decode(data))
    {
        Ok(bytes) if !bytes.is_empty() => Ok(node(tag, vec![F::Bytes(bytes)])),
        _ if tag == Tag::Base64 => Err(Error::Unsupported),
        _ => Ok(scalar(Tag::Encoding, raw)),
    }
}

fn term(t: &QualifierTerm, depth: usize) -> Result<F> {
    if depth > 32 {
        return Err(Error::Limit);
    }
    let nested = |q: &QualifierTerm| term(q, depth + 1);
    Ok(node(
        Tag::Term,
        vec![
            t.name.as_str().into(),
            list(&t.parameters, nested)?,
            list(&t.parameter_groups, |group| list(group, nested))?,
            list(&t.arguments, |arg| {
                Ok(match arg {
                    QualifierArgument::Number(s) => scalar(Tag::Number, s),
                    QualifierArgument::Token(s) => scalar(Tag::Token, s),
                    QualifierArgument::Quoted(s) => scalar(Tag::Quoted, s),
                })
            })?,
        ],
    ))
}
fn address_record(a: &SansaAddress) -> Result<F> {
    let index = |i: usize| F::Index(i as u64);
    let selectors = list(&a.selectors, |s| {
        Ok(match s {
            S::Member { name, quoted } => {
                node(Tag::Member, vec![name.as_str().into(), F::Bool(*quoted)])
            }
            S::Position { index: i } => node(Tag::Position, vec![index(*i)]),
            S::PositionRange { start, end } => node(
                Tag::Range,
                vec![start.map_or(F::Absent, index), end.map_or(F::Absent, index)],
            ),
            S::Parent => node(Tag::Parent, vec![]),
            S::AttributeSpace => node(Tag::AttributeSpace, vec![]),
            S::LocalSpace { name } => scalar(Tag::LocalSpace, name),
            S::DirectExpansion => node(Tag::Direct, vec![]),
            S::DescendantExpansion => node(Tag::Descendant, vec![]),
            S::NamePattern { pattern } => scalar(Tag::Pattern, pattern),
            S::SemanticTypeFilter { name } => scalar(Tag::SemanticType, name),
            S::RepresentationKindFilter { name } => scalar(Tag::RepresentationKind, name),
            S::PropertyFilter { .. } | S::ChildIdentity { .. } => return Err(Error::Unsupported),
        })
    })?;
    let expr = if let Some(q) = &a.qualifier_expression {
        node(Tag::Expression, vec![list(&q.terms, |t| term(t, 0))?])
    } else {
        F::Absent
    };
    Ok(node(
        Tag::Sansa,
        vec![
            match a.root {
                SansaRoot::Absolute => "absolute",
                SansaRoot::Contextual => "contextual",
            }
            .into(),
            selectors,
            expr,
            F::Bool(a.is_exact),
            a.canonical.as_str().into(),
        ],
    ))
}
