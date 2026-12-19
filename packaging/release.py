"""Resolve the two main push checks and immutable distribution IDs for a dispatch."""
import json
import os
import re
import subprocess

REPO = "AltoPelago/note"
PYTHON = ("sdist", "wheel-ubuntu-22.04", "wheel-macos-15", "wheel-windows-2022")


def manifest(target):
    if target == "core":
        return "implementations/rust/Cargo.toml"
    if target == "interop":
        return "implementations/interop/Cargo.toml"
    if target in ("check", "npm", "pypi"):
        return ""
    raise ValueError("Unknown release target")


def api(path):
    return json.loads(subprocess.check_output(["gh", "api", f"repos/{REPO}/{path}"]))


def resolve(sha, expected, get=api):
    if not re.fullmatch("[0-9a-f]{40}", sha) or expected != sha:
        raise ValueError("Confirm the full main dispatch SHA")
    for workflow in ("conformance.yml", "packages.yml"):
        query = f"branch=main&event=push&head_sha={sha}&per_page=1"
        runs = get(f"actions/workflows/{workflow}/runs?{query}")["workflow_runs"]
        if not runs or any(runs[0][key] != value for key, value in {
            "head_sha": sha, "head_branch": "main", "event": "push",
            "status": "completed", "conclusion": "success",
            "path": f".github/workflows/{workflow}",
        }.items()):
            raise ValueError(f"Need successful main push for {workflow} on {sha}")
        run = runs[0]["id"]
        print(f"https://github.com/{REPO}/actions/runs/{run}")

    # Only the Package checks run supplies archives. Never accept caller-provided IDs.
    items = get(f"actions/runs/{run}/artifacts")["artifacts"]
    ids = {}
    for item in items:
        name = item["name"]
        if name in ids or item["expired"] or not 0 < item["size_in_bytes"] <= 32 * 1024**2:
            raise ValueError(f"Invalid or unavailable artifact: {name}")
        ids[name] = str(item["id"])
    if set(ids) != {"npm", *PYTHON}:
        raise ValueError("Expected one npm tarball, one sdist and three wheel artifacts")
    return {"run": run, "npm": ids["npm"], "python": ",".join(ids[k] for k in PYTHON)}


if __name__ == "__main__":
    crate = manifest(os.environ["TARGET"])
    result = resolve(os.environ["GITHUB_SHA"], os.environ["EXPECTED_SHA"])
    result["manifest"] = crate
    with open(os.environ["GITHUB_OUTPUT"], "a") as output:
        for key, value in result.items():
            print(f"{key}={value}", file=output)
