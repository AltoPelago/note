"""Run against an installed wheel, from the Note source checkout."""

import json
from pathlib import Path
import unittest

from altopelago.note import Limits, Note, NoteError, decode_wire

DATA = Path(__file__).resolve().parents[3] / "conformance"
EXAMPLE = DATA / "interop"
PROFILES = ("performance", "compact")


def document(value):
    return [1, None, [[4, "x", None, None, [], value]]]


class Conformance(unittest.TestCase):
    def same_tree(self, actual, expected):
        # Python equality alone would accept True in place of 1.
        self.assertEqual(json.dumps(actual), json.dumps(expected))

    def rejects(self, code, fn, *args, **kwargs):
        with self.assertRaises(NoteError) as caught:
            fn(*args, **kwargs)
        self.assertEqual(caught.exception.code, code)

    def test_wire(self):
        vectors = json.loads((DATA / "vectors.json").read_bytes())
        self.assertTrue(vectors)
        for v in vectors:
            with self.subTest(case=v["id"]):
                data = bytes.fromhex(v["hex"])
                if "error" in v:
                    self.rejects(v["error"], decode_wire, data)
                    self.rejects(v["error"], Note.decode, data)
                else:
                    self.assertIn(v["profile"], (1, 2))
                    profile, tree = decode_wire(data)
                    self.assertEqual(profile, PROFILES[v["profile"] - 1])
                    self.same_tree(tree, v["tree"])

    def test_documents(self):
        cases = json.loads((DATA / "documents.json").read_bytes())
        self.assertTrue(cases)
        for v in cases:
            with self.subTest(case=v["id"]):
                tree = v["tree"]
                if "error" in v:
                    data = bytes.fromhex(v["wire"])
                    profile, raw = decode_wire(data)
                    self.assertEqual(profile, "performance")
                    self.same_tree(raw, tree)
                    self.rejects(v["error"], Note.decode, data)
                    self.rejects(v["error"], Note.from_tree, tree)
                    continue
                created = Note.from_tree(tree)
                self.same_tree(created.to_tree(), tree)
                self.assertEqual(created.profile, "performance")
                for profile in PROFILES:
                    data = bytes.fromhex(v[profile])
                    loaded = Note.decode(data)
                    self.assertEqual(loaded.profile, profile)
                    self.assertEqual(loaded, created)
                    self.same_tree(loaded.to_tree(), tree)
                    self.assertIsInstance(loaded.encode(), bytes)
                    self.assertEqual(loaded.encode(), data)
                    self.assertEqual(created.encode(profile), data)
                    for other in PROFILES:
                        self.assertEqual(loaded.encode(other), bytes.fromhex(v[other]))

    def test_interchange(self):
        source = (EXAMPLE / "example.aeon").read_text(encoding="utf8")
        telex = (EXAMPLE / "example.telex").read_text(encoding="utf8")
        film = bytes.fromhex((EXAMPLE / "example.film.hex").read_text(encoding="ascii"))
        expected = [1, [2, [[3, "version", [12, "1"]]]], [
            [4, "answer", "id", "number", [[5, "unit", [6, None, None, [12, "m"], [], []]]], [8, "42"]],
            [4, "item", None, None, [], [23, "item", None, [], None, [[12, "café"], [14, "true"]]]],
            [4, "copy", None, None, [], [27, "pointer", [[28, "item"], [29, "0"]]]],
            [4, "data", None, "base64", [], [49, "0102"]],
        ]]
        for doc in [Note.from_aeon(source), Note.from_telex(telex), Note.from_film(film)]:
            self.same_tree(doc.to_tree(), expected)
            for profile in PROFILES:
                copy = Note.decode(doc.encode(profile))
                self.assertEqual(copy.to_telex(), telex)
                self.assertEqual(copy.to_film(), film)
                self.assertIsInstance(copy.to_film(), bytes)
                self.assertEqual(Note.from_aeon(copy.to_aeon()), doc)
        self.rejects("film", Note.from_film, film[:-1])
        self.rejects("telex", Note.from_telex, source)
        self.rejects("aeon", Note.from_aeon, "x=")
        self.rejects("lossy", Note.from_aeon("x=1.00").to_telex)
        self.rejects("lossy", Note.from_aeon("x=1.00").to_film)

    def test_ownership(self):
        with self.assertRaises(TypeError):
            Note()
        tree = document([12, "🌊"])
        doc = Note.from_tree(tree)
        tree[2].clear()
        doc.to_tree()[2].clear()
        self.assertEqual(doc.to_tree(), document([12, "🌊"]))
        self.assertNotEqual(doc, Note.from_tree(document([30, "🌊"])))
        self.assertNotEqual(doc, None)
        with self.assertRaises(AttributeError):
            doc.profile = "compact"
        self.rejects("profile", doc.encode, "other")

    def test_strict_fields(self):
        self.rejects("tag", Note.from_tree, [True, None, []])
        self.rejects("shape", Note.from_tree, (1, None, []))
        self.rejects("utf8", Note.from_tree, document([12, "\ud800"]))
        self.rejects("utf8", Note.from_aeon, "\udfff")
        for text in ["", "AA", "a", "z0"]:
            self.rejects("binary", Note.from_tree, [1, None, [[4, "x", None, "base64", [], [49, text]]]])
        for n in ["01", "+1", str(2**64), 1, False]:
            self.rejects("shape", Note.from_tree, document([27, "pointer", [[29, n]]]))
        with self.assertRaises(TypeError):
            Note.decode("text")
        with self.assertRaises(TypeError):
            Note.from_film([1, 2])

    def test_limits(self):
        limits = Limits(file_bytes=0)
        doc = Note.from_aeon('x="🌊"', limits=limits)
        self.assertEqual(doc.to_tree(), document([12, "🌊"]))
        self.rejects("limit", doc.encode)
        self.rejects("limit", Note.from_tree(doc.to_tree(), limits=limits).encode)
        data = Note.from_tree(doc.to_tree()).encode()
        self.rejects("limit", Note.decode, data, limits=limits)
        self.rejects("limit", decode_wire, data, limits=limits)
        for cap in [Limits(depth=1), Limits(records=2), Limits(payload_bytes=4), Limits(list_items=0)]:
            self.rejects("limit", Note.from_tree, doc.to_tree(), limits=cap)
            self.rejects("limit", Note.decode, data, limits=cap)
            self.rejects("limit", Note.from_telex, doc.to_telex(), limits=cap)
            self.rejects("limit", Note.from_film, doc.to_film(), limits=cap)
        self.rejects("limit", Note.from_aeon, " " * (2**20 + 1))
        self.rejects("limit", Note.from_film, bytes(2**20 + 1))
        cycle = [24, []]
        cycle[1].append(cycle)
        self.rejects("limit", Note.from_tree, document(cycle), limits=Limits(depth=999))
        with self.assertRaises(OverflowError):
            Limits(depth=-1)
