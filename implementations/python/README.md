# Note for Python

`altopelago-note` exposes the Rust Note codec and interchange adapters
through PyO3. Import `altopelago.note`. This source package targets
standard CPython 3.12–3.14 with the stable ABI. No runtime Python
dependencies, WebAssembly or JavaScript are required.

## Install

```sh
python -m pip install altopelago-note==0.1.1
```

Check the installed release with
`python -c "from importlib.metadata import version; print(version('altopelago-note'))"`.
A compatible wheel needs no compiler. Building from the source distribution
requires stable Rust and a native build toolchain.

## Build from the repository

Use stable Rust and a virtual environment. From `implementations/python` run

```sh
python3 -m venv .venv
source .venv/bin/activate
python -m pip install maturin==1.16.0
maturin build --release --locked
python -m pip install target/wheels/altopelago_note-0.1.1-*.whl
python -m unittest discover -s tests -v
python examples/roundtrip.py
```

The wheel contains the native extension. The test suite uses the checkout's
shared conformance fixtures. No package registry release is required.

## Read, write and convert

```python
from altopelago.note import Note, NoteError, Limits, decode_wire

doc = Note.from_aeon('answer:number = 42')
data = doc.encode("compact")
loaded = Note.decode(data)
assert loaded.profile == "compact"
assert loaded == doc == Note.from_tree(doc.to_tree())
assert Note.from_telex(loaded.to_telex()) == doc
assert Note.from_film(loaded.to_film()) == doc
print(loaded.to_aeon())
```

- Pass `bytes` to `Note.decode` and `Note.from_film`, and `str` to
  `Note.from_aeon` and `Note.from_telex`. Outputs have the corresponding
  Python types. Conversion preserves retained content, excluding comments
  and layout. Unsupported or lossy projections raise an error.
- Construct documents with the static factories. Calling `Note()` directly raises `TypeError`.
- Documents own immutable Rust data and are released automatically.
  Equality compares retained content, ignoring the storage profile.
  `encode()` preserves the profile by default. New documents default to
  `"performance"`. Rewriting drops unknown optional sections.
- `to_tree()` returns a detached list in the repository's positional fixture
  representation. `from_tree()` copies and validates plain lists. Use
  built-in integers for tags, booleans for flags, `None` for absence,
  strings for text, lowercase hex for bytes and canonical unsigned
  decimal strings for u64. Keep input stable during conversion.
- `decode_wire(data)` returns `(profile, tree)` after syntax checks only.
  Use `Note.decode` to enforce document semantics.
- Catch `NoteError` (a `ValueError`) and inspect `.code`, for example
  `"limit"`, `"magic"` or `"lossy"`. Python argument type and integer
  range errors can raise standard Python exceptions.

## Limits

Pass `limits=Limits(...)` to any import or decode function. Defaults are
32 MiB each for `file_bytes` and `payload_bytes`, 250,000 `records`,
500,000 cumulative `list_items` and `depth=64` (hard ceiling, root zero).
Use nonnegative native-size integers. Limits apply per operation and stay
on the document for subsequent writes. File size is checked on Note file
reads and writes. Interchange also applies the adapter's 1 MiB cap and
provider limits. These checks do not bound total memory, temporary copies
or exported Python lists. See the [interchange profile](https://github.com/AltoPelago/note/blob/v1.0/specifications/interoperability.md).
