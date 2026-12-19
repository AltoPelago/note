# Note binary format • 1.0 working draft

This document defines the proposed wire syntax for a single `.note` file.
Version 1.0 identifies the proposed bytes. Publication and compatibility
commitments are pending. See the [compatibility review](compatibility.md)
for conformance classes and version handling. MUST and MUST NOT indicate requirements.

## Document and interoperability

A document has an optional header (tag 2) and an ordered body of bindings
(tag 4). Header fields (3) retain their own order. Keys, structural IDs,
datatype descriptors, attributes, intrinsic node tags and children remain
distinct. Object entries are bindings. References carry ordered key, index
or attribute segments (28, 29, 47). Do not flatten the tree into a JSON
object, coerce numeric text to floating point or resolve references on load.
Both profiles MUST recover the same tree, including absence versus presence,
list order, exact text, binary octets and literal tags.

Wire conformance covers the envelope, compact expansion and positional
syntax below. A syntax reader MUST consume exactly one tag 1 record and
enforce the header, body, header field, object and reference constraints
above. The [document contract](document.md) adds nested record roles,
metadata rules and writer conformance. Syntax acceptance alone does
not establish a valid AEON document.

AEON source and portable AES (Telex or Film) are separate import and export
boundaries. Neither transport is required to read the file. AEON round trips
target compiled semantics, excluding source positions, comments and formatting.
A lossless adapter MUST reject projections missing required document information
or unsupported selectors instead of fabricating defaults. A node whose binding
key differs from its intrinsic tag cannot be exported as an intrinsic AEON
binding. See the [adapter profile](interoperability.md) and
[qualification fixtures](../conformance/qualification).

## 1. Envelope

All fixed-width integers are unsigned and little-endian. Offsets are
zero-based from the first signature byte. The directory immediately follows
the 28-byte header. Section lengths and offsets count encoded bytes.

| Offset | Width | Field | Value or rule |
|---:|---:|---|---|
| 0 | 8 | magic | `4e 4f 54 45 0d 0a 1a 89` |
| 8 | 2 | major version | `1` |
| 10 | 2 | minor version | `0` |
| 12 | 1 | profile | `1` performance, `2` compact |
| 13 | 1 | envelope flags | `0` |
| 14 | 2 | feature declarations | `0` in 1.0 |
| 16 | 8 | total encoded length | exact file length supplied to the reader |
| 24 | 2 | section count | at least one |
| 26 | 2 | reserved | `0` |

Each directory entry is 20 bytes: `u16 section_id`, `u16 flags`, `u64 offset`,
and `u64 length`. Entries use strictly increasing identifiers. Section ranges
begin at `28 + section_count * 20`, collectively cover every remaining byte,
stay within the declared file, and do not overlap or leave gaps. Directory
order is by section identifier; physical section order is determined by the
offsets. Padding or other unassigned bytes are forbidden. Section identifier
`1` is the document and MUST carry the required flag `1`. Unknown sections
with flags `0` are validated and skipped; unknown required sections are
rejected as unsupported features. A reader consumes exactly one file: a caller
handling concatenated or framed transport MUST slice the input to the declared
total length before invoking the Note reader.

Readers MUST compare all eight signature bytes (ASCII NOTE, CR, LF, SUB,
0x89), reject unsupported version pairs, profiles and nonzero reserved
fields, and reject section flags other than 0 and 1. Sort ranges by start
then end and require each start to equal the preceding end, beginning at
the payload boundary. Check arithmetic before indexing. Implementations
MUST bound decoded size, record count and recursion before allocating or
descending. Local resource refusal is distinct from malformed input.

The only defined section ID is 1. Every other u16, including 0 and 65535,
follows the unknown-section rules. Validate its directory entry and coverage,
then skip optional contents as opaque bytes even in a compact file.
A zero-length range is legal at a section boundary (including the start
or end of the payload), never inside a nonempty section. It cannot satisfy
the requirement for a document record.

## 2. Positional records

Profile 1 stores the positional bytes directly. Each record begins with
one unsigned byte identifying its tag. Lengths MUST fit unsigned 64 bits.
List lengths count elements. Text preserves all Unicode scalar values,
including an initial U+FEFF. Binary fields MUST be nonempty.

Readers MUST reject tag zero and reserved tags 52 through 255.
There is no record length that would allow an unknown tag to be skipped.

Text byte lengths, binary byte lengths and list element counts MUST use
shortest-form unsigned LEB128. Positional indexes use
fixed little-endian `u64`. Optional presence and booleans use one byte and only
values zero and one are valid. Zero means absent or false, one means
present or true. An absent field contributes no bytes after its presence
byte. Each list in a nested list has its own count. UTF-8 MUST be well
formed. Empty text and U+0000 are permitted. No terminator is stored.

The schema notation below uses `t` for UTF-8 text prefixed by its byte length,
`x` for an uninterpreted byte string prefixed by its byte length,
`u` for fixed `u64`, `b` for a boolean byte, `n` for a recursively encoded
record, `?` before a type for optional presence, and brackets around a type for a
length-prefixed ordered list. Fields are encoded in the listed order with no
field identifiers or padding.

| Tag | Kind | Positional fields |
|---:|---|---|
| 1 | document | `?n header, [n] body` |
| 2 | header | `[n] fields` |
| 3 | header field | `t key, n value` |
| 4 | binding | `t key, ?t structural_id, ?t datatype, [n] attributes, n value` |
| 5 | attribute entry | `t key, n value` |
| 6 | attribute | `?t structural_id, ?t datatype, ?n value, [n] nested_attributes, [n] object_members` |
| 7 | typed value | `?t structural_id, ?t datatype, [n] attributes, n value` |
| 8 | number | `t raw` |
| 9 | infinity | `t raw` |
| 10 | NaN | `t raw` |
| 11 | null | `t mode, t value` |
| 12 | ordinary string | `t value` |
| 13 | toggle | `t raw` |
| 14 | boolean literal | `t raw` |
| 15 | hexadecimal | `t raw` |
| 16 | separator | `t raw` |
| 17 | encoding | `t raw` |
| 18 | radix | `t raw` |
| 19 | date | `t raw` |
| 20 | date-time | `t raw` |
| 21 | time | `t raw` |
| 22 | SANSA address value | `n address, t raw, t canonical` |
| 23 | node | `t tag, ?t structural_id, [[n]] attribute_blocks, ?t datatype, [n] children` |
| 24 | list | `[n] items` |
| 25 | tuple | `[n] items` |
| 26 | object | `[n] bindings` |
| 27 | reference | `t kind, [n] segments` |
| 28 | key segment | `t raw` |
| 29 | index segment | `u value` |
| 30 | trimtick string | `t value` |
| 31 | SANSA | `t root, [n] selectors, ?n qualifier_expression, b is_exact, t canonical` |
| 32 | member selector | `t name, b quoted` |
| 33 | position selector | `u index` |
| 34 | position range | `?u start, ?u end` |
| 35 | parent | no fields |
| 36 | attribute space | no fields |
| 37 | local space | `t raw` |
| 38 | direct expansion | no fields |
| 39 | descendant expansion | no fields |
| 40 | name pattern | `t raw` |
| 41 | semantic type filter | `t raw` |
| 42 | representation kind filter | `t raw` |
| 43 | qualifier expression | `[n] terms` |
| 44 | qualifier term | `t name, [n] parameters, [[n]] parameter_groups, [n] arguments` |
| 45 | token | `t raw` |
| 46 | quoted | `t raw` |
| 47 | attribute reference segment | `t raw` |
| 48 | symbolic value | `t value` |
| 49 | Base64 bytes | `x raw` |
| 50 | inline bytes | `x raw` |
| 51 | embedded bytes | `x raw` |

Tag 14 stores literal text, distinct from the boolean byte used by tags
31 and 32. The field labels describe the retained data. In particular
the selector text for tags 37 and 40–42 is the local name, pattern,
semantic type name or representation kind name respectively.

Tag 47 is the structural representation of the attribute segments described
in the document model. Its internal model kind may share the name `attribute` with Tag 6, but
the distinct tag and one-field schema make the two record families
unambiguous. Tags 12 and 30 both contain logical text in UTF-8 without Unicode normalization, but preserve
AEON's ordinary-string versus trimtick literal-family boundary without storing
source spelling or indentation.

Tags 49, 50, and 51 are emitted when the direct owning datatype is
respectively `base64`, `inline`, or `embed` and the value has been decoded as
Base64URL. Their payload is the decoded octet sequence, not Base64 text.
Malformed `base64` is rejected by AEON validation. An `inline` or `embed` value
that is not valid Base64URL, or explicitly claims another encoding, uses textual
Tag 17 instead. Readers reconstruct canonical padded Base64URL when a textual
AEON or AES projection is requested.

## 3. Compact payload

A compact document section starts with the decoded positional byte length as a
little-endian `u64`. Tokens `0x00` through `0x7f` encode 1 through 128 literal
bytes (token + 1). Tokens `0x80` through `0xff` encode matches of 3 through 130 bytes
(length = (token & 0x7f) + 3) and are followed by a little-endian nonzero `u16` backward distance. Distance may
not exceed the bytes already decoded; the maximum is 65,535. Match length three
is legal, although the deterministic writer begins at four because shorter
matches are not profitable. Overlapping matches are explicitly legal when the
match length exceeds the backward distance. Readers MUST copy these matches
incrementally from the growing decoded output, one byte at a time; a bulk copy
with non-overlap semantics is not conforming.

The reader MUST consume every token and produce exactly the declared number
of bytes without exceeding that length at any step. Truncated tokens are invalid.

## 4. Deterministic profile writers

The performance writer emits the positional document directly after the
document-section directory entry. It uses the shortest length encodings and
the exact field order in section 2. No optional index or extension section is emitted
by the base writer.

Both base writers emit only the required document section. For every literal
run, the compact writer MUST emit as many full 128-byte chunks as possible
from the start, then one chunk for any nonempty remainder. This rule applies
both before a match and at end of input. For example, 129 unmatched bytes
use chunks of 128 and 1. Readers MUST also accept a 127 and 2 split.

The compact writer prefixes the decoded positional length and uses the
following deterministic greedy match selection:

1. Maintain 65,536 previous-position slots, initially absent.
2. At every position with at least four bytes remaining, read the next four
   bytes as little-endian `u32`, multiply modulo `2^32` by `2654435761`, shift
   right 16 bits, and use the low 16 bits as the slot.
3. Read the previous candidate from that slot, then replace the slot with the
   current position.
4. Compare only that candidate. It is eligible when its nonzero backward
   distance is at most 65,535. Extend the match byte-for-byte to at most 130
   bytes.
5. Emit a match only when its length is at least four. Otherwise advance one
   byte.
6. Before a match, emit pending literals in consecutive chunks of at most 128
   bytes. Then visit every consumed source position in increasing order,
   beginning with the byte after the match start. Before searching at the next
   post-match position, update the slot for each visited position that still
   has four bytes remaining. Later updates in the same match replace earlier
   updates to the same slot.
7. After the scan, emit remaining literals in chunks of at most 128 bytes.

This algorithm, the positional schema, and semantic ordering together define
byte-exact base-writer output. Readers accept every valid token stream described
by section 3; they do not require input to have been produced by the deterministic
writer.
