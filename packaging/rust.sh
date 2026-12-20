#!/usr/bin/env bash
# Run after both locked Rust test suites have populated the Cargo cache.
set -euo pipefail
cd -P "$(dirname "$0")/../implementations"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
export CARGO_TARGET_DIR="$stage/target"
export CARGO_NET_OFFLINE=true

cargo package --locked --manifest-path rust/Cargo.toml
# A Git-pinned AES provider cannot be substituted from crates.io in a packaged
# interop crate. Keep the core package gate active during the read proof.
if grep -Eq '^aes-cutover = .*git = ' interop/Cargo.toml; then
  cd -P "$stage"
  tar -xzf target/package/altopelago-note-core-0.1.1.crate
  test -s altopelago-note-core-0.1.1/LICENSE
  test -s altopelago-note-core-0.1.1/README.md
  mkdir -p src/bin
  cp altopelago-note-core-0.1.1/examples/roundtrip.rs src/bin/
  cat > Cargo.toml <<'TOML'
[package]
name = "note-core-consumer"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
altopelago-note-core = "=0.1.1"

[patch.crates-io]
altopelago-note-core = { path = "altopelago-note-core-0.1.1" }
TOML
  cargo run --bin roundtrip
  echo 'Interop package rehearsal deferred until the AES provider is published.'
  exit 0
fi
# Only for rehearsal before the core exists on crates.io.
cargo package --locked --manifest-path interop/Cargo.toml \
  --config "patch.crates-io.altopelago-note-core.path='$PWD/rust'"

cd -P "$stage"
for name in core interop; do
  tar -xzf "target/package/altopelago-note-$name-0.1.1.crate"
  test -s "altopelago-note-$name-0.1.1/LICENSE"
  test -s "altopelago-note-$name-0.1.1/README.md"
done
# Exercise only the unpacked crates, including the shipped examples.
mkdir -p src/bin
cp altopelago-note-core-0.1.1/examples/roundtrip.rs src/bin/
cp altopelago-note-interop-0.1.1/examples/interchange.rs src/bin/
cat > Cargo.toml <<'TOML'
[package]
name = "note-consumer"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
altopelago-note-core = "=0.1.1"
altopelago-note-interop = "=0.1.1"

[patch.crates-io]
altopelago-note-core = { path = "altopelago-note-core-0.1.1" }
altopelago-note-interop = { path = "altopelago-note-interop-0.1.1" }
TOML
cargo run --bin roundtrip
cargo run --locked --bin interchange
