# Current Telex adapter mapping

The frozen [Note 1.0 interchange profile](interoperability.md) records the
historical Telex and Film mapping. Current Note adapters retain the same Note
file format and supported document subset. Their default Telex read and write
paths use the canonical AES header mapping from provider revision
`71b551d932d8dc49db7aeefc58ed9334b6536cb5`. Film read and write paths
retain the historical mapping.

| AEON binding | Telex event address |
| --- | --- |
| `aeon:version = 1` | `header=$.version` |
| `aeon:header = {"aeon:version" = 1}` | `header=$.["aeon:version"]` |
| `"aeon:version" = 1` | `path=$.["aeon:version"]` |

Telex export includes `projection=aeon.document.v1` even when the document has
no header. Telex import requires this projection and treats every header address
under the canonical mapping. The historical bytes
`header=$.["aeon:version"]` now name a literal quoted header member, so callers
must not infer the old shorthand meaning from those bytes. The independent
canonical [Telex example](../conformance/interop/example.canonical.telex) is the
current adapter fixture. The frozen [legacy Telex fixture](../conformance/interop/example.telex)
and [Film fixture](../conformance/interop/example.film.hex) remain for historical
conformance and Film regression checks.

The Git-pinned AES provider is not yet a published crate release. The adapter
cannot be published until the provider is released and the dependency pin is
updated.
