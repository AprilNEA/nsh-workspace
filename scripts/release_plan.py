"""Print a JSON list of unpublished crates. No tag means a read-only rehearsal."""

import argparse
import json
import re
import subprocess
import time
from http.client import HTTPException
from pathlib import Path
from urllib.request import Request, urlopen

# Dependency order also defines the complete allowlist for publication.
CRATES = {
    "nsh-panel": set(),
    "nsh-layout": {"nsh-panel"},
    "nsh-dock": {"nsh-layout"},
    "nsh-float": {"nsh-layout"},
    "nsh-workspace": {"nsh-panel", "nsh-layout", "nsh-dock", "nsh-float"},
}
USER_AGENT = "nsh-workspace-release (https://github.com/AprilNEA/nsh-workspace)"
STABLE = r"(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}"


def workspace_version(metadata, tag):
    packages = {p["name"]: p for p in metadata["packages"]}
    if packages.keys() != CRATES.keys() or len(metadata["workspace_members"]) != len(
        CRATES
    ):
        raise ValueError("Expected exactly the five workspace crates")
    version = packages["nsh-workspace"]["version"]
    if not re.fullmatch(STABLE, version) or (tag is not None and tag != f"v{version}"):
        raise ValueError(
            f"Expected a stable vX.Y.Z tag matching workspace version {version}"
        )
    for name, package in packages.items():
        if package["version"] != version:
            raise ValueError(f"{name}: expected version {version}")
        if package["publish"] is not None and "crates-io" not in package["publish"]:
            raise ValueError(f"{name}: publishing to crates.io is disabled")
        internal = set()
        for dep in package["dependencies"]:
            target = dep["name"]
            if target not in CRATES and not dep.get("path"):
                continue
            if (
                target not in CRATES
                or not dep.get("path")
                or Path(dep["path"]) != Path(packages[target]["manifest_path"]).parent
                or dep["req"] != f"^{version}"
                or dep.get("registry") is not None
                or dep["kind"] is not None
            ):
                raise ValueError(f"{name}: check path and version of {target}")
            internal.add(target)
        if internal != CRATES[name]:
            raise ValueError(f"{name}: unexpected workspace dependencies: {internal}")
    return version


def check_source(tag):
    # The workflow fetches all refs but checks out the immutable event SHA.
    subprocess.run(
        ["git", "merge-base", "--is-ancestor", "HEAD", "refs/remotes/origin/master"],
        check=True,
    )
    head = subprocess.check_output(["git", "rev-parse", "HEAD"])
    tagged = subprocess.check_output(
        ["git", "rev-parse", "--verify", f"refs/tags/{tag}^{{commit}}"]
    )
    if head != tagged:
        raise ValueError(f"{tag} no longer points to the triggering commit")


def read_index(name):
    # All five crates already exist. Even a 404 is an error, not an empty plan.
    url = f"https://index.crates.io/{name[:2]}/{name[2:4]}/{name}"
    with urlopen(
        Request(url, headers={"User-Agent": USER_AGENT}), timeout=30
    ) as response:
        if response.status != 200:
            raise ValueError(f"{name}: unexpected index response {response.status}")
        return [json.loads(line) for line in response]


def published(name, version, records):
    if not records:
        raise ValueError(f"{name}: empty index")
    target = tuple(map(int, version.split(".")))
    found = False
    for entry in records:
        if entry["name"] != name or not isinstance(entry["yanked"], bool):
            raise ValueError(f"{name}: invalid index record")
        current = entry["vers"]
        # Compare against a stable target, not two arbitrary prereleases.
        match = re.fullmatch(
            rf"({STABLE})(-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?", current
        )
        if not match:
            raise ValueError(f"{name}: invalid version {current}")
        core = tuple(map(int, match[1].split(".")))
        if core > target or (core == target and not match[2] and current != version):
            raise ValueError(f"{name}: conflicting or newer version {current}")
        if current == version:
            if found or entry["yanked"]:
                raise ValueError(f"{name}: duplicate or yanked version {version}")
            found = True
    return found


def make_plan(version):
    complete = set()
    for name, dependencies in CRATES.items():
        if name != "nsh-panel":
            time.sleep(1)
        if published(name, version, read_index(name)):
            if not dependencies <= complete:
                raise ValueError(
                    f"{name}: missing published dependencies {dependencies - complete}"
                )
            complete.add(name)
    return [name for name in CRATES if name not in complete]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", nargs="?")
    args = parser.parse_args()
    try:
        metadata = subprocess.check_output(
            [
                "cargo",
                "metadata",
                "--offline",
                "--locked",
                "--no-deps",
                "--format-version=1",
            ]
        )
        version = workspace_version(json.loads(metadata), args.tag)
        if args.tag is not None:
            check_source(args.tag)
        print(json.dumps(make_plan(version), separators=(",", ":")))
    except (
        ValueError,
        KeyError,
        TypeError,
        OSError,
        HTTPException,
        subprocess.CalledProcessError,
    ) as error:
        parser.exit(1, f"Release preflight failed: {error}\n")
