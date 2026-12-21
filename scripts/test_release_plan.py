"""Offline release tests: python3 -B -m unittest discover -s scripts."""

import subprocess
import unittest
from unittest.mock import patch

import release_plan as rp


def metadata():
    packages = []
    for name, dependencies in rp.CRATES.items():
        packages.append(
            {
                "name": name,
                "version": "0.2.0",
                "publish": None,
                "manifest_path": f"/crates/{name}/Cargo.toml",
                "dependencies": [
                    {
                        "name": dep,
                        "req": "^0.2.0",
                        "kind": None,
                        "path": f"/crates/{dep}",
                    }
                    for dep in dependencies
                ],
            }
        )
    return {"packages": packages, "workspace_members": list(rp.CRATES)}


class SourceTests(unittest.TestCase):
    def test_matching_stable_tag_or_manual_run(self):
        for tag in (None, "v0.2.0"):
            self.assertEqual(rp.workspace_version(metadata(), tag), "0.2.0")
        for tag in ("0.2.0", "v0.1.0", "v0.2.0-rc.1", "v0.2.0+build", "v0.2.0\n"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                rp.workspace_version(metadata(), tag)

    def test_unexpected_members_or_versions(self):
        for change in (
            {"name": "desktop-engine"},
            {"publish": []},
            {"version": "0.1.0"},
        ):
            data = metadata()
            data["packages"][0].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                rp.workspace_version(data, None)

    def test_wrong_internal_dependency(self):
        for change in (
            {"req": "*"},
            {"req": "^0.1.0"},
            {"path": "/other"},
            {"registry": "private"},
        ):
            data = metadata()
            data["packages"][1]["dependencies"][0].update(change)
            with self.subTest(change=change), self.assertRaises(ValueError):
                rp.workspace_version(data, None)

    def test_off_branch_or_moved_tag(self):
        with (
            patch.object(
                rp.subprocess,
                "run",
                side_effect=subprocess.CalledProcessError(1, "git"),
            ),
            self.assertRaises(subprocess.CalledProcessError),
        ):
            rp.check_source("v0.2.0")
        with (
            patch.object(rp.subprocess, "run"),
            patch.object(
                rp.subprocess, "check_output", side_effect=[b"head", b"other"]
            ),
            self.assertRaises(ValueError),
        ):
            rp.check_source("v0.2.0")


class RegistryTests(unittest.TestCase):
    def plan(self, complete):
        def read(name):
            version = "0.2.0" if name in complete else "0.1.0"
            return [{"name": name, "vers": version, "yanked": False}]

        with (
            patch.object(rp, "read_index", side_effect=read),
            patch.object(rp.time, "sleep"),
        ):
            return rp.make_plan("0.2.0")

    def test_all_interruption_points_and_complete_release(self):
        order = ["nsh-panel", "nsh-layout", "nsh-dock", "nsh-float", "nsh-workspace"]
        for count in range(len(order) + 1):
            with self.subTest(count=count):
                self.assertEqual(self.plan(order[:count]), order[count:])
        self.assertEqual(
            self.plan(["nsh-panel", "nsh-layout", "nsh-float"]),
            ["nsh-dock", "nsh-workspace"],
        )

    def test_out_of_order_publication(self):
        with self.assertRaises(ValueError):
            self.plan(["nsh-layout"])

    def test_yanked_newer_or_ambiguous_versions(self):
        record = {"name": "nsh-panel", "vers": "0.2.0", "yanked": False}
        for change in (
            {"yanked": True},
            {"name": "other"},
            {"vers": "0.10.0"},
            {"vers": "0.2.1-rc.1"},
            {"vers": "0.2.0+build"},
        ):
            with self.subTest(change=change), self.assertRaises(ValueError):
                rp.published("nsh-panel", "0.2.0", [record | change])
        self.assertFalse(
            rp.published("nsh-panel", "0.2.0", [record | {"vers": "0.2.0-rc.1"}])
        )

    def test_unavailable_or_invalid_index_stops_the_run(self):
        with (
            patch.object(rp, "urlopen", side_effect=OSError("unavailable")),
            self.assertRaises(OSError),
        ):
            rp.make_plan("0.2.0")
        for records in (
            [],
            [{}],
            [{"name": "nsh-panel", "vers": "invalid", "yanked": False}],
        ):
            with (
                self.subTest(records=records),
                self.assertRaises((ValueError, KeyError)),
            ):
                rp.published("nsh-panel", "0.2.0", records)
