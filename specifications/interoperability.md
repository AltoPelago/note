# Note 1.0 interchange • optional profile

This adapter profile targets altopelago-aeon-core 0.21.0 and
altopelago-aes-telex 0.5.0. It leaves the Note wire format and dependency-free
Rust core unchanged. In Rust, pass a string or Film byte slice and
`note_core::Limits` to `note_interop::from_aeon`, `from_telex` or `from_film`.
Pass a Document root record and limits to `to_aeon`, `to_telex` or `to_film`.
The [TypeScript](../implementations/typescript/README.md) and
[Python](../implementations/python/README.md) bindings use the same code.
The profile is separate from [file conformance](compatibility.md).

## Conversion rules

1. Compile AEON before retaining the ordered parser bindings. Combine
   header declarations into one ordered header. Store header field metadata
   in typed wrappers. Preserve identities, exact datatypes, attribute order,
   node attribute blocks, children, positional wrappers and reference segments.
   Keep raw literal spelling where the [document](document.md) requires it.
   Decode binary according to [section 2](note.md). Do not evaluate queries
   or substitute references. Reject unrepresented constructs such as SANSA
   property filters and child identity selectors.
2. Validate the Note tree before export. Render quoted names, escaped text,
   a grouped header and padded Base64URL where applicable. Recompile and
   compare the full retained tree. Fail if the source cannot represent it.
   Whitespace, comments and source layout are outside document equality.
3. Telex and Film carry complete AES (`aes.complete.v1`) in compiler order.
   Support body events and the released `aeon.document.v1` projection with
   flat header paths. No header events means absent header. Use document
   projection on export when a header is present. Reject partial streams,
   unsupported projections, extra event fields and non-reconstructible
   layouts. Validate the stream, group descendants and attributes by path,
   rebuild source, then require the retained document to reproduce the
   canonical event records under the input projection. Transport framing
   and explicit default profile declarations need not survive conversion.
4. Require exact [document equality](document.md) on AES export and reimport.
   For example, reject a changed number spelling such as `1.00`, a collapsed
   trimtick or a lost empty header. A valid Note or AEON input need not be
   exportable to every target. An AES input cannot recover distinctions
   lost before import. Film uses the same event mapping through the AES codec.

## Implementation limits and conformance

Each external input, generated source or transport and retained positional
payload is limited to 1 MiB. Provider checks include 8,192 events, value
nesting 24 and path depth 48. Before compiler path expansion, limit source
to 32,768 lexer tokens and a conservative work estimate of 8,388,608.
Multiply token count by 32 plus the sum of the 48 largest candidate name
lengths in UTF-8 bytes (identifiers and potential quoted keys or tags).
This can reject otherwise valid wide documents even when the large names
are unrelated. The source adapter counts qualifier term nesting from zero and
rejects depths above 32. Provider position and range indices use the target
word size, which is 32 bits on wasm32. File indices remain u64. Further
provider grammar and resource limits apply. Caller record, list, depth and payload budgets apply to Note validation.
File size applies when reading or writing a .note file. These are per-operation
admission checks, not a total memory or execution time guarantee. Parsing,
temporary projections and copies may precede rejection.

The shared [example](../conformance/interop) pins source, Telex and Film
(lowercase hex) from the released codecs. Check each import against the
[shared positional tree](../conformance/interop/example.tree.json), both Note storage profiles,
exact transport outputs and equivalent regenerated source. Rust tests also
cover body-only streams, nested attributes and references, malformed input,
resource refusals and lossy exports. The [qualification suite](../conformance/qualification)
checks exchanges across all four runtime targets.
