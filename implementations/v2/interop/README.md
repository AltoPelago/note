# Note 2 source regeneration

[example.aeon](example.aeon) is the revised counterpart of the [interop source](../../../conformance/interop/example.aeon). It reissues the language version as `^1.0` and preserves the omitted version datatype, structural identity, attribute, node, reference and binary data.

[prose.aeon](prose.aeon) is a new control. The header contains declared prose. The body includes declared prose, undeclared prose and an ordinary string with identical text. Check that the two tag 30 values stay distinct from tag 12 and that the second binding remains untyped.

Build the matching [Note 2 Python binding](../README.md) and run from `implementations/v2`.

~~~sh
PYTHONPATH=target/python python3 -B interop/regenerate.py
~~~

Use `--write` to regenerate the checked files from the two AEON sources. Each run compares the ordered trees after source export and reimport, Telex 2, Film 2, performance and compact Note 2. It also checks repeatable output bytes. No Note 1 file is read or rewritten.
