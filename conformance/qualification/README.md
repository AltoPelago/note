# Cross-runtime qualification

This suite qualifies implementations against [Note 1.0](../../specifications/1.0.md). It tests native
Rust, the installed Python wheel, and the TypeScript SDK in Node and Chromium.
All four use the Rust core. Agreement checks binding, packaging, target and
transport behavior. A defect common to the shared implementation can still pass.

## Run locally

Use stable Rust with the wasm32-unknown-unknown target, wasm-bindgen-cli
0.2.130, Node 24, Chrome and an active CPython 3.14 virtual environment
with pip. Set CHROME_PATH to use another Chromium executable. From the repo root run

```sh
python -m pip install maturin==1.16.0
cd implementations/typescript
npm ci
npm run qualify
```

This rebuilds the WASM SDK, runs the native Rust example and builds a release
wheel from this checkout. Python loads the temporary installation in isolation.
Playwright serves the browser build from disk via intercepted requests.
CI reuses the SDK built by npm test in the same job and runs qualification
before packaging the playground. Missing runtimes, incomplete batches,
unexpected fixture counts and mismatches fail the run. The success table
appears in the log and GitHub Actions summary. Errors identify the reader
and case, including the writer and format for an exchange.

## Evidence required for a pass

Each runtime handles 183 requests before exchange.

- Read all 63 wire vectors as syntax and again as documents. Preserve the
  profile and tree and check both canonical encodings for accepted documents.
  Physical reordering and alternative compact encodings can normalize.
  The unsigned vector passes syntax and fails document validation.
- Check 11 document trees against both golden encodings. For each of 12
  invalid documents check its syntax tree and its exact document error.
- Import 12 AEON sources, including the [published example](../interop).
  Compare the retained positional tree, both file profiles and regenerated
  source. Exact rendering pins this implementation for regression testing.
  The [adapter contract](../../specifications/interoperability.md) compares
  semantics and permits other layouts.
- Check six failed imports and four zero-record refusals. Rejection must
  occur during import. Four valid sources also require explicit refusal
  on both AES exports to prevent lossy round trips.

Each writer sends 23 performance files, 23 compact files, 12 AEON sources,
eight Telex strings and eight Film byte streams to **every** reader.
The 16 ordered pairs include four self-checks and 12 cross-runtime pairs
(1,184 exchanges, 888 across runtimes). Readers compare against the original
expectations and re-encode both profiles. Adapter cases also repeat all
three exports, including expected refusals. Hex carries bytes through the
trusted JSON batch drivers. Indices stay decimal strings.

The JavaScript fixture writer and reader independently check Note bytes.
For the eight representable sources the pinned AEON compiler and AES codec
produce reference streams directly from the input, bypassing Note. They
share provider code with the adapters. The published example additionally
pins exact Telex and Film fixtures. Review source, tree, rendering, error
and inventory changes together when extending the corpus.

This gate supplements the per-runtime suites. It samples adapter grammar,
errors and limits on one Python version and one browser engine. It does
not establish exhaustive coverage, independent provider compatibility,
performance budgets or SDK compatibility across releases.
