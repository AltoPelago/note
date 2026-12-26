"""Build Note 2 in isolation against explicitly selected I2 provider checkouts."""
from __future__ import annotations

import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
TARGET = ROOT / "target"
TS = ROOT.parent / "typescript"


def run(*command):
    subprocess.run(command, cwd=ROOT, check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("task", choices=["test", "adapter", "python", "typescript", "all"])
    parser.add_argument("--aeon", default=os.getenv("AEON_ROOT"), required=not os.getenv("AEON_ROOT"))
    parser.add_argument("--aes", default=os.getenv("AES_ROOT"), required=not os.getenv("AES_ROOT"))
    args = parser.parse_args()
    aeon = Path(args.aeon).resolve(strict=True) / "implementations/rust/crates"
    aes = Path(args.aes).resolve(strict=True) / "implementations/rust"
    os.environ["NOTE_CTS_STREAMS"] = str((aes / "examples/support/streams.rs").resolve(strict=True))
    os.environ["CARGO_TARGET_DIR"] = str(TARGET)
    cargo = ["cargo"]
    for package, path in (("altopelago-aeon-core", aeon / "aeon-core"),
                          ("aeon-canonical", aeon / "aeon-canonical"),
                          ("altopelago-aes-telex", aes)):
        cargo += ["--config", f"patch.crates-io.{package}.path={json.dumps(str(path), ensure_ascii=False)}"]
    if args.task in {"test", "all"}:
        run(*cargo, "test", "--locked")
    if args.task in {"adapter", "all"}:
        run(*cargo, "build", "--locked", "--example", "note_cts")
    if args.task in {"python", "all"}:
        run(*cargo, "build", "--locked", "-p", "note-python")
        package = TARGET / "python/altopelago/note"
        package.mkdir(parents=True, exist_ok=True)
        for name in ("__init__.py", "py.typed", "_native.pyi"):
            shutil.copyfile(ROOT.parent / "python/python/altopelago/note" / name, package / name)
        library = {"darwin": "lib_native.dylib", "win32": "_native.dll"}.get(sys.platform, "lib_native.so")
        shutil.copyfile(TARGET / "debug" / library, package / ("_native.pyd" if os.name == "nt" else "_native.so"))
    if args.task in {"typescript", "all"}:
        run(*cargo, "build", "--locked", "-p", "note-wasm", "--target", "wasm32-unknown-unknown")
        sdk = TARGET / "typescript"
        run("wasm-bindgen", "--target", "web", "--out-dir", sdk / "wasm", "--out-name", "note",
            TARGET / "wasm32-unknown-unknown/debug/note_wasm.wasm")
        (sdk / "package.json").write_text('{"type":"module"}\n')
        run("node", TS / "node_modules/typescript/bin/tsc", "-p", ROOT / "tsconfig.json")


if __name__ == "__main__":
    main()
