"""Rebuild or verify the Note 2 interop examples from revised AEON sources."""
import argparse
import json
from pathlib import Path

from altopelago.note import Note

HERE = Path(__file__).resolve().parent


def check(actual, expected, label):
    if actual != expected:
        raise ValueError(f"{label} differs")


def generate(source):
    doc = Note.from_aeon(source.read_text(encoding="utf-8"))
    tree = doc.to_tree()
    rendered = doc.to_aeon()
    telex = doc.to_telex()
    film = doc.to_film()
    for name, recovered in [
        ("AEON", Note.from_aeon(rendered)),
        ("Telex 2", Note.from_telex(telex)),
        ("Film 2", Note.from_film(film)),
    ]:
        check(recovered.to_tree(), tree, name)
    if source.stem == "prose":
        text = "First line\n  Second line"
        check(tree[1][1][1][-1], [7, None, "prose", [], [30, "Field notes"]], "header prose")
        check([row[-1] for row in tree[2]], [[30, text], [30, text], [12, text]], "literal families")
        check(tree[2][1][3], None, "omitted declaration")
    else:
        check(tree[1], [2, [[3, "version", [16, "^1.0"]]]], "authored version")
    result = {"tree.json": json.dumps(tree, ensure_ascii=False, indent=2)+"\n",
              "rendered.aeon": rendered, "telex": telex, "film.hex": film.hex()+"\n"}
    for profile in ("performance", "compact"):
        wire = doc.encode(profile)
        recovered = Note.decode(wire)
        check(recovered.profile, profile, "profile")
        check(recovered.to_tree(), tree, profile)
        check(recovered.encode(profile), wire, "wire replay")
        result[profile+".note.hex"] = wire.hex()+"\n"
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="regenerate the example derivatives")
    args = parser.parse_args()
    for name in ("example", "prose"):
        source = HERE/(name+".aeon")
        generated = generate(source)
        check(generate(source), generated, "repeat generation")
        for extension, content in generated.items():
            path = HERE/(name+"."+extension)
            data = content.encode("utf-8")
            if args.write:
                path.write_bytes(data)
            check(path.read_bytes(), data, path.name)
        print(f"{name} passed both profiles, AEON, Telex 2 and Film 2")


if __name__ == "__main__":
    main()
