import unittest

from release import PYTHON, manifest, resolve


class Release(unittest.TestCase):
    sha = "a" * 40

    def setUp(self):
        self.runs = [
            dict(id=i, head_sha=self.sha, head_branch="main", event="push",
                 status="completed", conclusion="success", path=f".github/workflows/{name}.yml")
            for i, name in enumerate(("conformance", "packages"), 1)
        ]
        self.items = [dict(id=i, name=name, expired=False, size_in_bytes=100)
                      for i, name in enumerate(("npm", *PYTHON), 10)]

    def get(self, path):
        if path == "actions/runs/2/artifacts":
            return {"artifacts": self.items}
        self.assertIn(f"branch=main&event=push&head_sha={self.sha}&", path)
        return {"workflow_runs": [r for r in self.runs if r["path"].split("/")[-1] in path]}

    def test_targets(self):
        self.assertEqual(manifest("core"), "implementations/rust/Cargo.toml")
        self.assertEqual(manifest("interop"), "implementations/interop/Cargo.toml")
        for target in ("check", "npm", "pypi"):
            self.assertEqual(manifest(target), "")
        for target in ("INTEROP", "", "rust", "core "):
            with self.assertRaises(ValueError):
                manifest(target)

    def test_selection(self):
        self.items.reverse()
        self.assertEqual(resolve(self.sha, self.sha, self.get),
                         {"run": 2, "npm": "10", "python": "11,12,13,14"})

    def test_confirmation(self):
        with self.assertRaises(ValueError):
            resolve(self.sha, "b" * 40, lambda _: self.fail("unconfirmed request"))

    def test_checks(self):
        for i in (0, 1):
            for key, value in (("conclusion", "failure"), ("status", "in_progress"),
                               ("head_sha", "b" * 40), ("head_branch", "other"),
                               ("event", "pull_request"), ("path", "wrong")):
                self.setUp()
                self.runs[i][key] = value
                with self.subTest(i=i, key=key), self.assertRaises(ValueError):
                    resolve(self.sha, self.sha, self.get)

    def test_artifacts(self):
        for change in ({"expired": True}, {"name": "npm"}, {"name": "other"},
                       {"size_in_bytes": 0}, {"size_in_bytes": 33 * 1024**2}):
            self.setUp()
            self.items[-1].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                resolve(self.sha, self.sha, self.get)
        self.items.pop()
        with self.assertRaises(ValueError):
            resolve(self.sha, self.sha, self.get)


if __name__ == "__main__":
    unittest.main()
