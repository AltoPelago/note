# Current Telex and Film adapter mapping

The frozen [Note 1.0 interchange profile](interoperability.md) records the
historical Telex and Film mapping. Current Note adapters retain the same Note
file format and supported document subset. Their Telex and Film readers and
writers use the canonical AES header mapping
`08397dcbd5a77ab3357906befac4757b9c07496e`. Film uses the tagged layout.

Current adapters use `altopelago-aeon-core` 0.21.0 and
`altopelago-aes-telex` 0.5.0. The compiler emits canonical header
addresses directly. The provider versions recorded in the frozen profile
apply to the historical fixtures.

| AEON binding | Telex and Film logical address |
| --- | --- |
| `aeon:version = 1` | `header=$.version` |
| `aeon:header = {"aeon:version" = 1}` | `header=$.["aeon:version"]` |
| `"aeon:version" = 1` | `path=$.["aeon:version"]` |

Telex requires `aeon.document.v1` even for documents without headers.
Film selects this projection for documents with headers and preserves
body-only framing otherwise. A historical address such as `header=$.["aeon:version"]` names a
literal member today. Use trusted provenance to migrate historical streams
before import. There is no automatic prefix removal.

The current [Telex fixture](../conformance/interop/example.canonical.telex)
and [Film fixture](../conformance/interop/example.canonical.film.hex) encode
the same document. The frozen [Telex](../conformance/interop/example.telex)
and [Film](../conformance/interop/example.film.hex) bytes remain available
for historical conformance.
