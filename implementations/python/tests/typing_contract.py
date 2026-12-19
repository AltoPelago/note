"""Static checks for the installed wheel. Run with mypy --strict."""

from typing import TYPE_CHECKING, assert_type

from altopelago.note import Limits, Note, NoteError, decode_wire

if TYPE_CHECKING:
    # Strict mode rejects an unused ignore if the stub permits direct construction.
    Note()  # type: ignore[call-arg]
    doc = Note.from_aeon("x=1", limits=Limits(depth=8))
    assert_type(doc, Note)
    data = assert_type(doc.encode("compact"), bytes)
    loaded = assert_type(Note.decode(data), Note)
    profile, tree = decode_wire(data)
    assert_type(Note.from_tree(tree).encode(profile), bytes)
    assert_type(Note.from_film(loaded.to_film()).to_aeon(), str)
    assert_type(Note.from_telex(doc.to_telex()).to_film(), bytes)
    try:
        Note.decode(b"")
    except NoteError as error:
        assert_type(error.code, str)
