import hashlib
from pathlib import Path
import unittest

from generate import render
from release import notes, prepare

DATA = (Path(__file__).resolve().parents[1] / "course/labs/openapi-mini.json").read_bytes()


class DeliveryTests(unittest.TestCase):
    def test_update_and_check(self):
        pin = {"revision": "a" * 40, "sha256": "0" * 64}
        with self.assertRaises(ValueError):
            render(DATA, pin)
        source, count, updated = render(DATA, pin, "b" * 40)
        self.assertEqual(updated, {"revision": "b" * 40, "sha256": hashlib.sha256(DATA).hexdigest()})
        self.assertEqual(render(DATA, updated), (source, count, updated))
        # Upstream commits that leave the spec unchanged should not create PRs.
        self.assertEqual(render(DATA, updated, "c" * 40)[2], updated)

    def test_release(self):
        manifest = '[package]\nversion = "1.2.3"\n'
        changelog = "# Changes\n## 1.2.3\n\n- Release note\n\n## 1.2.2\nOld"
        self.assertEqual(notes("v1.2.3", manifest, changelog), "- Release note")
        for tag in ("v1.2.2", "1.2.3", "v1.2.3-test"):
            with self.assertRaises(ValueError):
                notes(tag, manifest, changelog)
        with self.assertRaises(ValueError):
            notes("v1.2.3", manifest, "# Changes\n## 1.2.3\n")

    def test_prepare(self):
        manifest = 'version = "0.1.0"'
        changes = "# Changes\n## Unreleased\n\n- Added sites\n\n## 0.1.0\nInitial"
        updated = prepare("0.2.0", manifest, changes)
        self.assertEqual(notes("v0.2.0", *updated), "- Added sites")
        for version in ("0.1.0", "0.0.1", "0.03.0"):
            with self.assertRaises(ValueError):
                prepare(version, manifest, changes)
        with self.assertRaises(ValueError):
            prepare("0.2.1", *updated)
