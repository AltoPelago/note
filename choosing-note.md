# When to use Note

Start with what the next reader needs.

| If the reader needs… | Choose | Example |
| --- | --- | --- |
| Editable source, comments and readable diffs | UTF-8 AEON | A small configuration file in Git |
| Text with attached binary payloads in one container | [NEON (draft)](https://github.com/aeonite-org/aeonite-specs/blob/main/sources/neon/v1/neon-v1-design.aeon) | Send a document with its original images |
| A binary AES event stream to replay | Film | Feed an event consumer or capture its input |
| An ordered, typed document to reopen and inspect | Note | Build a catalog once, then load it in multiple applications |

For example, keep the catalog source in AEON. Generate a Note file at build
time if downstream readers keep parsing that source to obtain the same tree.
Opening Note decodes the retained document, including types, attributes,
literal forms and references. Source formatting and comments are lost.
The [SANSA playground](https://altopelago.github.io/note/sansa.html)
queries a view of this tree. It decodes the file in full on each run.
Note 1.0 provides no query index or guarantee of faster queries.

## Does binary save space?

The 48-byte envelope alone exceeds many small AEON files. Performance
stores positional records directly. Compact can reuse repeated byte
sequences but also needs compression metadata. Both decode to the same
tree. Here are complete file sizes in bytes for minified UTF-8 inputs.

| Workload | AEON | Note Performance | Note Compact | Film |
| --- | ---: | ---: | ---: | ---: |
| `answer=42` | 9 | 66 | 75 | 21 |
| 1 row | 43 | 112 | 121 | 105 |
| 10 rows | 367 | 553 | 169 | 897 |
| 100 rows | 3,697 | 5,053 | 629 | 9,267 |
| 500 rows | 18,897 | 25,454 | 2,737 | 48,467 |
| 1,000 varying integers | 6,891 | 7,948 | 7,277 | 23,791 |

Rows repeat the same city, field names and boolean with a different ID.
Compact wins by ten rows in this example. Even the much longer integer
list is smaller as text. There is no general file-size threshold. Try
both profiles on representative data. These figures exclude transport
compression and NEON packaging.

## What about processing cost?

Median microseconds per in-memory operation from one local Apple silicon
run (arm64, rustc 1.93.1, release build), rounded.

| Workload | AEON compile | AEON → Note tree | Performance → tree | Compact → tree |
| --- | ---: | ---: | ---: | ---: |
| Scalar | 3.09 | 6.60 | 0.99 | 0.89 |
| 500 rows | 2,749 | 5,769 | 763 | 764 |
| 1,000 integers | 727 | 1,519 | 141 | 150 |

Compare the last three columns for the same result. The import adapter
includes AEON compilation. Compilation alone produces a different result
and is shown for context. The initial import and encoding cost matters
for a one-off read. For repeated loads, compare that upfront cost with
the savings per load. If you can reuse the tree in memory, skip reloading.

Run from the repository root with the locked Rust dependencies.

```sh
cargo run --release --locked --manifest-path implementations/interop/Cargo.toml --example measure
```

The [example](implementations/interop/examples/measure.rs) checks that both
profiles and the Film adapter recover the original tree. It warms each
operation once, measures seven batches of at least 25 ms and reports the
median batch average including result destruction. Timings exclude file
I/O, encoding, network, WASM startup and queries. Measure those separately
for your application.
