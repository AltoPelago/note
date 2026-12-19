# Note 1.0 compatibility review • working draft

**Recommendation** — Retain the proposed 1.0 bytes and document semantics.
No incompatible change was identified in the reviewed corpus. This review
does not freeze the format, assign a new version or publish an SDK release.

## What a conformance claim covers

The [wire specification](note.md) defines file syntax and deterministic
encoding. The [document specification](document.md) adds retained semantics.
Both apply to a complete Note implementation. The [interchange profile](interoperability.md)
is optional and versioned by its provider pins. Examples, fixture error
names and SDK APIs do not override these contracts.

| Claim | Required behavior within declared resource limits | Evidence |
| --- | --- | --- |
| Syntax reader | Read either profile, consume exactly one file, recover profile and positional tree, reject malformed or unsupported input | [Wire vectors](../conformance/vectors.json) |
| Document reader | Also enforce roles, map uniqueness, ownership and metadata rules. Compare retained trees exactly | [Document cases](../conformance/documents.json) |
| Base writer | Validate the complete document, emit the specified bytes for each requested profile, reject invalid trees and unsupported profiles | Both golden encodings per valid document and negative writer cases |
| Lossless adapter | State the supported directions and provider versions. Preserve the retained distinctions required by the projection or refuse conversion | [Published example](../conformance/interop) and [exchange matrix](../conformance/qualification) |

A syntax-only read is insufficient for a document claim. For example,
`unsigned` retains a full-width index on the wire but has an invalid reference
kind. A document reader rejects it. A valid document can still be impossible
to express as AEON or complete AES. A local limit refusal leaves validity
undetermined. Implementations should document their budgets and keep limit
failures distinct from format errors. No diagnostic ordering for multiple
simultaneous violations is specified.

## Compatibility decisions

- **Identification.** The eight magic bytes identify the family. The next
  two u16 fields select exactly (1, 0). Reject other pairs, including future
  minor versions, even for a familiar profile. Never infer the version from
  the filename, SDK version or payload. Reject unknown profiles, nonzero
  envelope flags, feature declarations and reserved fields. BAEON v0.1
  needs a separate reader and semantic migration. Changing a suffix or
  patching a signature is not a supported conversion.
- **Extensions.** Only unknown optional sections can be skipped. They must
  pass directory validation and cannot change the meaning of the base tree.
  Unknown required sections, unknown record tags and unassigned flag bits
  fail closed. A base rewrite drops optional data. Preserve the original
  bytes separately if that data or the exact input representation matters.
- **Identity.** Both profiles preserve the same tree. Compact partition,
  physical section order and optional sections can differ. Rewriting in
  the same profile guarantees identical bytes for deterministic base output.
  Other valid inputs can normalize. For example, `literal-129-reader`
  rewrites to `literal-129-writer` in compact mode. The 130-byte match in
  `max-match` expands by copying from distance one.
- **Evolution.** A clarification for this version must preserve valid trees,
  accepted files and deterministic output. Changes to those guarantees,
  including new positional tags or a different greedy writer, require a
  separately specified version and compatibility review. No automatic
  downgrade or future reader behavior is promised.
- **Scope.** A file needs no external compiler, stream, query engine or
  namespace. Raw scalar spelling, Unicode sequences, u64 indices, missing
  fields and list order survive file conversion. Source comments and layout
  are outside tree identity. Adapter provider limits, SDK object lifetimes,
  exception names, package versions and ABI stability are separate concerns.

## Review evidence and limits

The comparison baseline is [PR #9 merged](https://github.com/AltoPelago/note/commit/1078e5bd029290b9fdaee2bba5266902705c1964).
The original 49 wire cases from PR #1, 23 document cases from PR #2 and
source, Telex and Film example files from PR #5 remain intact. This review
adds four accepted and ten rejected wire cases. The first Rust core and
the JavaScript helpers from PR #3 passed with the expanded vectors.
To repeat that comparison from the repository root with full Git history,
Node 24 and stable Rust, use a fresh temporary directory.

```sh
baseline=$(mktemp -d)
git archive 085e9ce26378a2cf349b028a5ecc1256643a6314 implementations/rust conformance |
  tar -xf - -C "$baseline"
cp conformance/vectors.json "$baseline/conformance/"
(cd "$baseline" && node --test conformance/*.test.mjs &&
  cargo test --locked --manifest-path implementations/rust/Cargo.toml)
```

Before freezing, rerun the [repository suites](../README.md) and
[qualification](../conformance/qualification/README.md) at the exact
proposed release revision. Require unchanged historical cases and golden
bytes, successful positive and negative checks and no unresolved differences
between the specifications and the implementations. Review any provider
upgrade separately. A freeze decision must identify the normative documents,
fixture revision and supported adapter pins explicitly.

The historical replay covers the core and fixture helpers. The current
matrix exercises bindings built on shared Rust code, with separate JavaScript
checks on small files. It does not demonstrate compatibility with every
earlier SDK build, independent third-party codecs, arbitrary source grammar
or every resource budget.
