# Note 1.0 document semantics and base writer • standard

This contract applies after [wire syntax](note.md) validation. A document
reader MUST reject a syntactically readable tree that violates any rule
below. A base writer MUST validate the tree before emitting a file. Neither
operation needs AES, source parsing, query execution or a runtime namespace.

## Equivalence

Two documents are equal exactly when their tag 1 trees agree recursively.
Compare tags, presence, field order, list order, booleans, unsigned integers,
octets and Unicode scalar sequences exactly. Preserve empty headers, empty
strings, empty lists and absent optional values as distinct wherever the
schema permits. No sorting, Unicode normalization, numeric conversion,
reference substitution or stripping typed wrappers. Profile, compact token
partition and unknown optional sections do not affect this comparison.
A base rewrite discards unknown optional sections. It cannot promise to
preserve extension data.

## Record roles

The root MUST be a document. Each nested record MUST occupy a role assigned
below. Value tags are 7–27, 30 and 48–51, subject to binary ownership below.
All numeric tags and field orders refer to section 2 of the wire specification.

| Owner | Allowed children |
| --- | --- |
| Document 1 | Optional header 2 and body bindings 4 |
| Header 2 | Fields 3 |
| Field 3 | One value, including a typed wrapper for field metadata |
| Binding 4 and typed value 7 | Attributes 5 and one value |
| Attribute entry 5 | One attribute 6 |
| Attribute 6 | Optional value, nested entries 5 and object member entries 5 |
| Address 22 | One SANSA record 31 |
| Node 23 | Blocks of entries 5 and ordered child values |
| List 24 and tuple 25 | Values |
| Object 26 | Bindings 4 |
| Reference 27 | Key 28, index 29 or attribute segment 47 |
| SANSA 31 | Selectors 32–42 and optional qualifier expression 43 |
| Expression 43 | Terms 44 |
| Term 44 | Parameters and grouped parameters are terms 44. Arguments are numbers 8, tokens 45 or quoted text 46 |

Each header, body, object and attribute map MUST have unique keys by exact
text equality. A node's attribute blocks share a single key space while
retaining block boundaries. The nested and object member maps on an
attribute are separate, as are header and body. Node tags are metadata,
not implicit children. Repeated node tags in child lists are allowed.
Structural IDs and datatype descriptors remain exact optional text on
their respective records. No metadata is inherited through a wrapper.
A present empty key is text and participates in the same uniqueness check.
These are structural rules. No nonempty list requirement is implied, even
for reference segments or qualifier terms.

## Values and addresses

- Preserve numeric, temporal, encoded and other raw text as supplied,
  including distinctions such as negative zero. Ordinary and trimtick text
  store logical strings with different tags. Null mode is exactly
  `reserved` or `reason` and its value remains text.
- Binary 49, 50 and 51 require a direct owner (4, 6 or 7) with the exact
  datatype `base64`, `inline` or `embed`, respectively. When an immediate value
  is present under `base64` it MUST be 49. Tag 6 still permits absence. Unconverted encodings use 17. For example,
  `inline["base58"]` cannot own 50. For a binary list element use wrapper 7.
  This structural rule checks ownership. The source adapter selects decoded
  versus textual form according to section 2.
- Reference kind is exactly `clone` or `pointer`. Keep segments ordered
  and preserve the full unsigned 64-bit range. A reference is data on load.
- Address root is exactly `absolute` or `contextual`. Both stored canonical
  strings (22 and 31) MUST agree. Preserve the raw spelling, selector tree,
  qualifier grouping, exactness and canonical text separately. Navigation
  uses structural selectors. No evaluation occurs during validation.

This is a retained document contract. It makes no claim that a tree can
be compiled from source. Scalar grammar, datatype interpretation, structural
ID resolution, intrinsic binding compatibility, reference targets, and
recomputing SANSA spellings and exactness belong to adapters. An adapter
claiming lossless export MUST reject any unsupported or inconsistent input.
The selector coverage fixture deliberately combines record roles without
asserting a valid SANSA expression.

## Conformance

A base writer MUST emit exactly the single-section file defined by sections
1–4 for the requested profile. Unsupported profiles and invalid documents
MUST fail. A conforming document reader accepts all legal compact partitions.
It MUST produce the same tree from either profile.

[Document cases](../conformance/documents.json) use the JSON representation
in the README. For each positive case compare the full output bytes to
`performance` and `compact`, then decode each and compare the complete tree.
For negatives, `wire` is syntax-valid profile 1 matching `tree`. Reject it
at document validation and reject both writer requests. Error labels are
test-local. Production implementations may distinguish resource refusals.
The in-repository helpers are for small trusted fixtures, with a reader cap
of 65,536 bytes each for file and decoded payload, and a maximum record
depth of 64 (root zero). They are not general-purpose SDK entry points.
