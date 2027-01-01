#!/usr/bin/env bash
# Run after both locked Rust test suites have populated the Cargo cache.
set -euo pipefail
cd -P "$(dirname "$0")/../implementations"
stage=$(mktemp -d)
trap 'rm -rf -- "$stage"' EXIT
export CARGO_TARGET_DIR="$stage/target"
export CARGO_NET_OFFLINE=true

cargo package --locked --manifest-path rust/Cargo.toml
cargo package --locked --manifest-path interop/Cargo.toml

# Use independent consumers. The Note 1.0 adapter pins published core 0.1.1.
check_example() {
  local crate="altopelago-note-$1-$2" example="$3"
  cd -P "$stage"
  tar -xzf "target/package/$crate.crate"
  test -s "$crate/LICENSE"
  test -s "$crate/README.md"
  mkdir -p "$1/src"
  cp "$crate/examples/$example.rs" "$1/src/main.rs"
  cat > "$1/Cargo.toml" <<TOML
[package]
name = "note-$1-consumer"
version = "0.0.0"
edition = "2024"
publish = false

[dependencies]
altopelago-note-$1 = { version = "=$2", path = "../$crate" }
TOML
  if [[ "$1" == interop ]]; then
    echo 'altopelago-note-core = "=0.1.1"' >> "$1/Cargo.toml"
  fi
  cargo run --manifest-path "$1/Cargo.toml"
}

check_example core 0.2.0-rc.1 roundtrip
check_example interop 0.1.1 interchange
