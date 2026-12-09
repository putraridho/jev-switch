"""Tests for scripts/check_dmg.py: python3 -I scripts/test_check_dmg.py"""

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_dmg  # noqa: E402

ROOT = Path(__file__).resolve().parent.parent
CONF = ROOT / "dashboard/src-tauri/tauri.conf.json"


class Expected(unittest.TestCase):
    def test_reads_the_places_from_the_real_config(self):
        dmg = json.loads(CONF.read_text())["bundle"]["macOS"]["dmg"]
        want = check_dmg.expected(CONF)
        self.assertEqual(want["Flashboard.app"], (dmg["appPosition"]["x"], dmg["appPosition"]["y"]))
        self.assertIn("Applications", want)


class Problems(unittest.TestCase):
    def test_an_image_laid_out_without_finder_is_caught(self):
        with tempfile.TemporaryDirectory() as tmp:
            mount = Path(tmp)
            (mount / "Flashboard.app").mkdir()
            (mount / "Applications").symlink_to("/Applications")
            found = check_dmg.problems(mount, CONF)
        self.assertTrue(any(".background" in p for p in found), found)
        self.assertTrue(any(".DS_Store" in p for p in found), found)

    def test_a_missing_app_is_named(self):
        with tempfile.TemporaryDirectory() as tmp:
            found = check_dmg.problems(Path(tmp), CONF)
        self.assertTrue(any(p.startswith("Flashboard.app is missing") for p in found), found)


if __name__ == "__main__":
    unittest.main()
