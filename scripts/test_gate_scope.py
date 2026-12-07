"""Tests for scripts/gate_scope.py: python3 -I scripts/test_gate_scope.py"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gate_scope  # noqa: E402

FOLDERS = {
    "jev-router": "",
    "jev-shared": "crates/shared/",
    "jev-turn": "crates/turn/",
    "jev-embed": "crates/embed/",
    "jev-chat-core": "dashboard/crates/chat-core/",
    "jev-chat-io": "dashboard/crates/chat-io/",
    "jev-dashboard": "dashboard/src-tauri/",
}
DEPENDENTS = {
    "jev-router": set(),
    "jev-shared": {"jev-turn", "jev-router"},
    "jev-turn": {"jev-embed", "jev-router"},
    "jev-embed": {"jev-chat-io", "jev-router"},
    "jev-chat-core": {"jev-chat-io", "jev-dashboard"},
    "jev-chat-io": {"jev-dashboard"},
    "jev-dashboard": set(),
}


def run(*files):
    return gate_scope.scope(list(files), FOLDERS, DEPENDENTS)


class Scope(unittest.TestCase):
    def test_nothing_changed_runs_everything(self):
        self.assertEqual(run(), {"full": "1"})

    def test_the_gate_or_the_root_package_runs_everything(self):
        for path in ("scripts/check.sh", "Cargo.lock", "src/bin/code.rs", "tests/architecture.rs"):
            self.assertEqual(run(path), {"full": "1"}, path)

    def test_docs_only_run_no_build(self):
        got = run("docs/guide.md", "CHANGELOG.md")
        self.assertEqual((got["engine"], got["flashboard"], got["ui"], got["pty"]), ("", "", "0", "0"))

    def test_an_engine_crate_brings_its_dependents(self):
        got = run("crates/turn/src/lib.rs")
        self.assertEqual(got["engine"], "jev-embed jev-router jev-turn")
        self.assertEqual(got["flashboard"], "jev-chat-io jev-dashboard")
        self.assertEqual(got["pty"], "1")

    def test_a_flashboard_crate_skips_the_engine_and_pty(self):
        got = run("dashboard/crates/chat-core/src/lib.rs")
        self.assertEqual(got["engine"], "")
        self.assertEqual(got["flashboard"], "jev-chat-core jev-chat-io jev-dashboard")
        self.assertEqual(got["pty"], "0")

    def test_ui_files_pick_their_specs(self):
        got = run("dashboard/src/lib/components/chat/Composer.svelte")
        self.assertEqual((got["ui"], got["specs"], got["engine"]), ("1", "chat.spec.ts", ""))

    def test_shared_ui_runs_every_spec(self):
        self.assertEqual(run("dashboard/src/lib/design/base.css")["specs"], "all")

    def test_unit_tests_and_snapshots(self):
        got = run("dashboard/src/screens/Chat.test.ts",
                  "dashboard/e2e/screens/settings.spec.ts-snapshots/a-chromium-linux.png")
        self.assertEqual(got["specs"], "settings.spec.ts")


if __name__ == "__main__":
    unittest.main()
