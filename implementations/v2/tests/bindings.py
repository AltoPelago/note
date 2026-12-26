"""Pass actual 2.0 writer output to each reader, using both storage profiles."""
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "target/python"))
from altopelago.note import Note, NoteError


def native(operation, item):
    try:
        if operation == "write":
            return Note.from_tree(item["tree"]).encode("performance" if item["profile"] == 1 else "compact").hex()
        if operation == "source":
            doc = Note.from_aeon(item["source"])
            return dict(tree=doc.to_tree(), telex=doc.to_telex().encode().hex(), film=doc.to_film().hex())
        data = bytes.fromhex(item["bytes_hex"])
        if operation == "telex":
            return Note.from_telex(data.decode()).to_tree()
        if operation == "film":
            return Note.from_film(data).to_tree()
        return Note.decode(data).to_tree()
    except NoteError as error:
        return {"error": error.code}


def wasm(batch):
    return json.loads(subprocess.check_output(["node", ROOT / "tests/bindings.mjs"], input=json.dumps(batch).encode()))


def rust(operation, fixture):
    request = dict(protocol="cts.protocol.v2", case_id="interop", capability=f"note.{operation}",
                   lane="note", operation=operation, fixture=fixture)
    response = json.loads(subprocess.check_output([ROOT / "target/debug/examples/note_cts"],
                                                input=json.dumps(request).encode()))
    if not response["ok"]:
        return {"error": response["errors"][0]["code"]}
    return response["result"]["tree" if operation == "read" else "bytes_hex"]


def compare(actual, expected, label):
    if actual != expected:
        raise AssertionError((label, actual, expected))


def main():
    tests = json.loads((Path(os.environ["AEONITE_CTS_ROOT"]) / "header-prose/downstream/suites/note.json").read_text())
    cases = [t for t in tests if t["operation"] in ("write", "read")]
    readers = []
    for t, js in zip(cases, wasm(cases), strict=True):
        op, item, expected = t["operation"], t["input"], t["expected"]
        result = expected["result"]
        want = (result["tree" if op == "read" else "bytes_hex"] if expected["ok"]
                else {"error": expected["errors"][0]["code"]})
        for producer, output in (("wasm", js), ("python", native(op, item)), ("rust", rust(op, item))):
            compare(output, want, t["id"])
            if op == "write" and expected["ok"]:
                readers.append(dict(operation="read", input=dict(profile=item["profile"], bytes_hex=output),
                                    producer=producer, tree=item["tree"]))
    for request, js in zip(readers, wasm(readers), strict=True):
        for consumer, value in (("wasm", js), ("python", native("read", request["input"])),
                                ("rust", rust("read", request["input"]))):
            compare(value, request["tree"], (request["producer"], consumer))
    sources = [dict(operation="source", input=t["input"], tree=t["expected"]["result"]["tree"])
               for t in tests if t["operation"] == "import" and t["input"]["format"] == "aeon"]
    streams = []
    for t, js in zip(sources, wasm(sources), strict=True):
        py = native("source", t["input"])
        compare(js, py, t)
        compare(js["tree"], t["tree"], t)
        for lane in ("telex", "film"):
            for output in (py, js):
                streams.append(dict(operation=lane, input=dict(bytes_hex=output[lane]), tree=t["tree"]))
    for t, js in zip(streams, wasm(streams), strict=True):
        compare(js, t["tree"], t)
        compare(native(t["operation"], t["input"]), t["tree"], t)
    print(f"{len(cases)} wire cases per binding, {len(readers) * 3} Note reads, {len(streams) * 2} carrier reads")


if __name__ == "__main__":
    main()
