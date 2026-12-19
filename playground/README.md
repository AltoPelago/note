# Note playground

[Open the hosted playground](https://altopelago.github.io/note/).

Edit AEON or Telex, paste Note or Film as hex, or open a local file with
one of those four extensions. Choose an output to convert. **Copy** uses
text or hexadecimal bytes. **Download** saves the full output, including
raw bytes for Note and Film. Tree is the SDK's positional JSON snapshot.
The numeric precision example demonstrates a refused lossy AES export.

The inspector describes a newly encoded Note file for the selected output
profile, even when viewing another format. A profile marked N/A could not be encoded. Its envelope fields stay blank
when selected, and other outputs remain independent. The input status shows the
original profile for opened Note files. The payload size excludes the
48-byte envelope and directory. Rewriting omits unknown optional sections.
Source layout and comments are outside document equality.

## Query a file with SANSA

Open [the query playground](https://altopelago.github.io/note/sansa.html)
from the converter. Download a Note file from the converter and choose
**Open .note**, or use the built-in catalog. Click a path or run a SANSA
address like `$.books[0].title`. Try changing the price in this query.

```
from $.books.*
where .price > 20
select .title
```

Each run decodes Performance or Compact bytes with Note WASM, then passes
an ordered view to the bundled SANSA library. The sample is encoded as
Compact before decoding. The root exposes body keys, objects expose
members and lists, tuples and node children use zero-based positions.
Numbers retain their spelling. Other literal forms can appear as text,
including binary hex. The view omits headers, IDs and attributes. It
does not dereference references, mutate files or implement composite
projections. Container matches show the child count.

The file limit is 64 KiB. A worker stops after ten seconds. The browser
lists the first 256 paths. Paths and queries are limited to 1,024 UTF-16
units each, with 524,288 units for combined paths and separately for
result addresses and values. Narrow a query to stay within 512 candidates
and 512 result rows. These are demo limits, independent of Note 1.0.
See [when to use Note](../choosing-note.md).

## Run locally

Use the [SDK build prerequisites](../implementations/typescript/README.md),
including the matching wasm-bindgen CLI. From the repository root run

```sh
cd implementations/typescript
npm ci
npm run playground
python3 -m http.server 8765 --bind 127.0.0.1 --directory ../../playground/dist
```

Visit [localhost](http://127.0.0.1:8765/). The generated
`playground/dist/` directory is static and works under a URL prefix.
Serve JavaScript modules and WASM with their correct MIME types over
localhost or HTTPS. Clipboard permissions may be required. The playground
uses a fresh module worker for each conversion and makes no document
uploads. Edits live in memory. Reset restores the first input example
and keeps the selected output and profile.

After building, run `npm run test:playground` from the SDK directory with
Chrome installed or set `CHROME_PATH` to a Chromium executable. The test
serves the build on a temporary loopback port and checks browser downloads
against the shared conformance examples.

## Limits

Inputs are limited to 64 KiB of UTF-8 or decoded binary, with at most
262,144 characters in the hex editor. Text files must be valid UTF-8.
Editing normalizes line endings to LF. The playground applies 8,192
records, 16,384 list items, 1 MiB each for Note file and payload, the
[SDK conversion limits](../specifications/interoperability.md) and a
10-second worker timeout. Larger inputs or outputs may fail. Text previews
show at most 32,768 UTF-16 code units and binary previews 4,096 bytes.
Copy and download include the entire result. The input limit may be smaller
than a generated file.

## GitHub Pages

The [Conformance workflow](../.github/workflows/conformance.yml) builds
the static site once in the SDK job. Chromium exercises the project URL
prefix `/note/` and the test checks the output file list before upload.
Pull requests in AltoPelago/note produce a preview artifact only. To inspect
it, download `github-pages` from the run and serve the extracted site locally.

After all conformance jobs pass on a push to `main`, the Pages job deploys
that run's tested artifact to the `github-pages` environment. It checks
the main branch tip before publishing to skip stale runs. To rebuild and
republish, run **Conformance** from the Actions tab with **main** selected.
Keep the Pages source set to **GitHub Actions** and restrict the deployment
environment to the `main` branch. No custom domain or repository secrets
are needed.

### Post-deployment verification

After a successful publish, the read-only **verify-pages** job downloads
the same run’s Pages artifact. It compares every file and the site root
with the live responses, retrying stale responses up to eight times at
15-second intervals. It then runs the Chromium suite against the public URL.
The [Pages workflow](../.github/workflows/pages.yml) holds one queue slot
through publication and verification. A stale run that skips publishing
also skips verification.

The job checks both published tags and commits, the Latest designation,
release-note destinations, linked qualification runs, and the rendered README, release
notes and playground links. It checks all four packages through registry APIs and
compares downloaded files with registry checksums. This avoids interactive
registry web challenges. It never installs the downloaded packages.
A failure marks Conformance red after publication. It does not roll back
the deployment. For transient failures, rerun failed jobs while that revision
is still live.

For a local rehearsal, extract the deployed run’s `artifact.tar` into an
empty `playground/dist/` and install the locked TypeScript dev dependencies.
Run these commands from the repository root with Node 24, Chrome and
an authenticated GitHub CLI.

```sh
node --test playground/verify.test.mjs
node playground/verify.mjs
npm --prefix implementations/typescript run test:playground -- --live
```

When announcing a new release, update the published version, commit and
evidence links in [checks.mjs](checks.mjs) alongside the README and playground.
Keep the published pins unchanged while preparing unreleased SDK builds.

### Scheduled and manual verification

[Verify live Note](https://github.com/AltoPelago/note/actions/workflows/verify-live.yml)
runs daily at 04:17 UTC. To check on demand, select **Run workflow** on
**main**. This workflow has read-only permissions and never deploys.
Running **Conformance** on main still rebuilds and publishes the site.

Two jobs run independently so a playground failure leaves the release and
package results available. The playground job shares the Pages queue and
checks out main when it starts. It compares the site root, both pages, styles, scripts
and the converter worker with the tracked files. It checks the generated JavaScript and
WASM responses and runs the full browser suite against the live site.
Only the post-deployment job compares generated files byte for byte with
the build artifact. If main has advanced ahead of Pages, check the current
deployment and repeat verification once it finishes.

The releases job runs the same README, release and registry checks against
the triggering main revision. To run both checks locally from the repository
root with Node 24, Chrome and an authenticated GitHub CLI, use a current
checkout of main. No Pages artifact or Rust build is required.

```sh
npm --prefix implementations/typescript ci --ignore-scripts
npm --prefix implementations/typescript run test:playground -- --standalone
node playground/verify.mjs
```
