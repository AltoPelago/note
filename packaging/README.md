# Prepare Note packages

The file standard is [Note 1.0](https://github.com/AltoPelago/note/tree/v1.0).
The initial library versions are 0.1.0. The standard tag predates these
packaging changes. Select a reviewed package commit on main and record its
full SHA. Require successful **Conformance** and **Package checks** runs
on that SHA. A PR run may use a synthetic merge. Use the main run for
distribution artifacts.

[Package checks](../.github/workflows/packages.yml) needs read access only.
There is no registry upload, publishing credential or release trigger.
Verify the intended accounts, npm scope access, names, versions, licenses
and archive contents before the first publication. A missing registry
entry does not reserve a name.

## crates.io

From a clean checkout with current stable Rust, run

```sh
cargo fetch --locked --manifest-path implementations/rust/Cargo.toml
cargo fetch --locked --manifest-path implementations/interop/Cargo.toml
bash packaging/rust.sh
cargo publish --dry-run --locked --manifest-path implementations/rust/Cargo.toml
```

The rehearsal packages both crates offline, temporarily supplying the
unpublished core via a Cargo patch. A fresh consumer runs the shipped
examples against both unpacked crates. Cargo may report skipped fixtures,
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
`npm publish --dry-run --access public ./altopelago-note-0.1.0.tgz`.
Use this same tarball for the approved upload. The browser entry requires
the sibling WASM asset. The raw Rust bridge is internal.

## PyPI

Use standard CPython 3.14 with stable Rust. From the root, in an active
virtual environment, run

```sh
python -m pip install maturin==1.16.0 twine==6.2.0
(cd implementations/python && maturin sdist -o target/sdist)
python -m twine check --strict implementations/python/target/sdist/*.tar.gz
python packaging/wheel.py implementations/python/target/sdist/altopelago_note-0.1.0.tar.gz implementations/python/target/wheels-checked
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
