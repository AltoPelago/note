"""Build and test one wheel from this run's trusted sdist with CPython 3.14."""

import shutil
import subprocess
import sys
import tarfile
import tempfile
from pathlib import Path
from zipfile import ZipFile


def run(*args, cwd):
    subprocess.run(args, cwd=cwd, check=True)


def check(source, output):
    tests = Path(__file__).resolve().parents[1] / "implementations" / "python"
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        with tarfile.open(source) as archive:
            archive.extractall(root, filter="data")
        project = root / "altopelago_note-0.1.1"
        run("maturin", "build", "--release", "--locked", "--compatibility", "pypi",
            "--interpreter", sys.executable, "--out", root, cwd=project)
        wheel, = root.glob("altopelago_note-0.1.1-cp312-abi3-*.whl")
        with ZipFile(wheel) as package:
            for name in ("__init__.py", "_native.pyi", "py.typed"):
                if package.read("altopelago/note/" + name) != (
                    project / "python" / "altopelago" / "note" / name
                ).read_bytes():
                    raise ValueError(f"Wheel changed {name}")
            if package.read("altopelago_note-0.1.1.dist-info/licenses/LICENSE") != (
                project / "LICENSE"
            ).read_bytes():
                raise ValueError("Incorrect license")
        run(sys.executable, "-m", "twine", "check", "--strict", wheel, cwd=root)
        run(sys.executable, "-m", "venv", root / "env", cwd=root)
        python = root / "env" / ("Scripts/python.exe" if sys.platform == "win32" else "bin/python")
        run(python, "-I", "-m", "pip", "install", "--no-index", "--no-deps", wheel, cwd=root)
        run(python, "-I", "-c",
            "from importlib.metadata import version; "
            "assert version('altopelago-note') == '0.1.1'", cwd=root)
        run(python, "-I", "-m", "unittest", "discover", "-s", tests / "tests", "-v", cwd=root)
        run(python, "-I", tests / "examples" / "roundtrip.py", cwd=root)
        output.mkdir(exist_ok=True)
        shutil.copyfile(wheel, output / wheel.name)


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]))
