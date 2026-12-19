"""Convert an AEON document through a Compact file and both AES transports."""

from pathlib import Path
from tempfile import TemporaryDirectory

from altopelago.note import Note


def main():
    original = Note.from_aeon('name = "Cape Aurora"\nreading:number = 42')
    with TemporaryDirectory() as folder:
        path = Path(folder) / "station.note"
        path.write_bytes(original.encode("compact"))
        doc = Note.decode(path.read_bytes())

    assert doc.profile == "compact"
    assert doc == original == Note.from_tree(doc.to_tree())
    assert Note.from_telex(doc.to_telex()) == Note.from_film(doc.to_film()) == original
    print(doc.to_aeon())


if __name__ == "__main__":
    main()
