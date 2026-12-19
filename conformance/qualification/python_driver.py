"""Installed wheel driver for trusted qualification requests on standard input."""

import json
import sys

sys.path.insert(0, sys.argv[1])
from altopelago.note import Limits, Note, NoteError, decode_wire


def capture(fn):
    try:
        return fn()
    except NoteError as exc:
        return {"error": exc.code}


def run(q):
    fmt, value = q["format"], q["input"]
    if fmt in ("note", "wire", "film"):
        value = bytes.fromhex(value)
    limits = Limits(records=0) if q.get("limited") else None
    profiles = {"performance": 1, "compact": 2}
    if fmt == "wire":
        profile, tree = decode_wire(value, limits=limits)
        return {"profile": profiles[profile], "tree": tree}

    readers = {"note": Note.decode, "aeon": Note.from_aeon,
               "telex": Note.from_telex, "film": Note.from_film}
    doc = readers[fmt](value, limits=limits)
    if q.get("readOnly"):
        return {"accepted": True}
    result = {"profile": profiles[doc.profile], "tree": doc.to_tree()}
    for profile in profiles:
        result[profile] = doc.encode(profile).hex()
    if q.get("export"):
        result.update(aeon=capture(doc.to_aeon), telex=capture(doc.to_telex),
                      film=capture(lambda: doc.to_film().hex()))
    return result


json.dump([capture(lambda: run(q)) for q in json.load(sys.stdin)], sys.stdout)
