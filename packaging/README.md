# Prepare Note packages

## Storage candidate

Only `altopelago-note-core` is staged at `0.2.0-rc.1`. Run the Rust
rehearsal below to exercise the unpacked candidate, including Note 2.0,
and the separate Note 1.0 interop example. The historical adapters,
Python extension and WASM bridge resolve the published 0.1.1 core
independently. Do not dispatch interop, npm or PyPI for this candidate.
The private 2.0 adapter requires an unpublished canonical dependency.

## Published SDK

The file standard is [Note 1.0](https://github.com/AltoPelago/note/tree/v1.0).
The SDK version is 0.1.1. The standard tag predates these
packaging changes. Select a reviewed package commit on main and record its
full SHA. Require successful **Conformance** and **Package checks** runs
on that SHA. A PR run may use a synthetic merge. Use the main run for
distribution artifacts.

[Package checks](../.github/workflows/packages.yml) needs read access only.
Only [Publish packages](../.github/workflows/publish.yml) can request
registry credentials. It runs manually on GitHub-hosted runners. A merge,
tag or release never uploads a package.

## Configure trusted publishing

Use GitHub Actions, owner `AltoPelago`, repository `note`, workflow filename
`publish.yml` and the **exact** environment below. Configure each existing
package separately. A matching GitHub environment alone cannot authorize
a registry upload.

| Package | Environment | Dispatch target |
| --- | --- | --- |
| [altopelago-note-core](https://crates.io/crates/altopelago-note-core/settings) | `crates-io` | `core` |
| [altopelago-note-interop](https://crates.io/crates/altopelago-note-interop/settings) | `crates-io` | `interop` |
| [@altopelago/note](https://www.npmjs.com/package/@altopelago/note/access) | `npm` | `npm` |
| [altopelago-note](https://pypi.org/manage/project/altopelago-note/settings/publishing/) | `pypi` | `pypi` |

In repository Settings → Environments, restrict each environment to the
`main` branch only and require maintainer review. The dispatching maintainer
may approve their own deployment. Protect these settings and review any
workflow change before merging. Use [crates.io trusted publishing](https://crates.io/docs/trusted-publishing),
[npm trusted publishers](https://docs.npmjs.com/trusted-publishers/) with
direct publish permission, and [PyPI publishing](https://docs.pypi.org/trusted-publishers/adding-a-publisher/).
No long-lived registry secret is required. Keep build and test jobs without
OIDC access. Only the selected publishing job requests an identity token.

## Release one package

1. Prepare new package versions in a reviewed PR. Update manifests, locks,
   exact dependency pins, versioned paths, package tests and examples together.
   The published 0.1.0 files cannot be reused for another upload.
2. Wait for both main push workflows above. In Actions → Publish packages →
   Run workflow select branch `main`, paste the full commit SHA and choose
   `check` first. This checks both runs and inspects all five artifacts,
   prints SHA-256 hashes and inspects the tarball with `npm pack --offline --dry-run` without registry authorization.
   It does not test live OIDC or upload anything. Only run the publishing
   workflow after it has landed on main.
3. Compare the hashes to the inspected files from that Package checks run.
   If artifacts expire or a run fails, correct the problem and obtain
   successful main checks with a complete artifact set before continuing.
   Dispatch again for **one** target at a time with the same SHA. Review the
   SHA, target, run links and hashes on each dispatch before approval. A
   queued dispatch may replace an older pending one. Wait for each to finish.
4. For Rust, publish core before interop when both change. Wait for the exact
   dependency to resolve. Each Rust target performs an unpatched locked Cargo
   dry run before approval. Cargo packages the same commit again for upload
   without running build verification under the publishing identity.
   npm and PyPI download by the immutable IDs selected before approval.
5. Verify public checksums and clean installs after each upload. If an upload
   fails, inspect the registry before retrying. Never overwrite a version or
   blindly rerun a partial PyPI upload. Reconcile already published files
   against the hashes before planning recovery. Skip successful targets.

The examples below cover the storage candidate and SDK 0.1.1. Use current filenames
when preparing another version.

## crates.io

From a clean checkout with current stable Rust, run

```sh
cargo fetch --locked --manifest-path implementations/rust/Cargo.toml
cargo fetch --locked --manifest-path implementations/interop/Cargo.toml
bash packaging/rust.sh
cargo publish --dry-run --locked --manifest-path implementations/rust/Cargo.toml
```

The rehearsal packages both crates offline. Separate consumers run the
shipped examples against each unpacked crate with its own core version. Cargo may report skipped fixtures,
tests and the qualification driver because they are checkout-only targets.

When publication is authorized, publish **altopelago-note-core** first.
Once crates.io resolves that exact version, run the following without
any local patch before publishing **altopelago-note-interop**.

```sh
cargo publish --dry-run --locked --manifest-path implementations/interop/Cargo.toml
```

Use the corresponding manifest and locked build for each approved upload.
Check both examples in a fresh registry consumer afterwards. Keep the
WASM and Python bridge crates private.

## npm

Use Node 24 and the [SDK build prerequisites](../implementations/typescript).
In `implementations/typescript`, run `npm ci` then `npm run test:package`.
The prepack hook rebuilds JS, declarations and WASM. The test installs the
tarball offline in a temporary consumer, type-checks both examples, runs
them in Node and serves the installed assets in Chromium.

CI retains the tested tarball in the **npm** artifact. Extract that
artifact, inspect its file list and run
`npm pack --offline --ignore-scripts --dry-run ./altopelago-note-0.1.1.tgz`.
Use this same tarball for the approved upload. The browser entry requires
the sibling WASM asset. The raw Rust bridge is internal.

## PyPI

Use standard CPython 3.14 with stable Rust. From the root, in an active
virtual environment, run

```sh
python -m pip install maturin==1.16.0 twine==6.2.0
(cd implementations/python && maturin sdist -o target/sdist)
python -m twine check --strict implementations/python/target/sdist/*.tar.gz
python packaging/wheel.py implementations/python/target/sdist/altopelago_note-0.1.1.tar.gz implementations/python/target/wheels-checked
```

Use an empty output directory. CI builds one **sdist** and uses that
archive to produce **wheel-ubuntu-22.04**, **wheel-macos-15** and
**wheel-windows-2022**. Each job checks the platform tag with maturin,
validates metadata with Twine, checks typing files and the license,
and runs the fixture suite and example from an isolated installation.
The wheels use the CPython 3.12 stable ABI. The supported range is
standard CPython 3.12–3.14. Check actual wheel filenames for supported
platforms. Other systems may need to compile the sdist.

Collect the single sdist and the three wheels from the same successful
main run into an empty directory. Record filenames and SHA-256 hashes,
run `python -m twine check --strict` on all four files and use only these
verified files for an authorized upload. Confirm clean installs and
round trips from each registry after publication.
