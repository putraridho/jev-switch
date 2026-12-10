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
}
DEPENDENTS = {
    "jev-router": set(),
    "jev-shared": {"jev-turn", "jev-router"},
    "jev-turn": {"jev-embed", "jev-router"},
    "jev-embed": {"jev-chat-io", "jev-router"},
    "jev-chat-core": {"jev-chat-io"},
    "jev-chat-io": set(),
}


def run(*files):
    return gate_scope.scope(list(files), FOLDERS, DEPENDENTS)


class Scope(unittest.TestCase):
    def test_nothing_changed_runs_everything(self):
        self.assertEqual(run(), {"full": "1"})

    def test_the_gate_or_the_root_package_runs_everything(self):
        for path in ("scripts/check.sh", "Cargo.lock", "src/bin/code.rs", "tests/architecture.rs"):
            self.assertEqual(run(path), {"full": "1"}, path)

    def test_what_ships_runs_everything(self):
        for path in (".github/workflows/release-flashboard.yml", ".github/workflows/release.yml",
                     "dashboard/packaging/dmg/background.svg"):
            self.assertEqual(run(path), {"full": "1"}, path)

    def test_docs_only_run_no_build(self):
        got = run("docs/guide.md", "CHANGELOG.md")
        self.assertEqual((got["engine"], got["flashboard"], got["native"], got["pty"]), ("", "", "0", "0"))

    def test_an_engine_crate_brings_its_dependents(self):
        got = run("crates/turn/src/lib.rs")
        self.assertEqual(got["engine"], "jev-embed jev-router jev-turn")
        self.assertEqual(got["flashboard"], "jev-chat-io")
        self.assertEqual(got["pty"], "1")

    def test_a_flashboard_crate_skips_the_engine_and_pty(self):
        got = run("dashboard/crates/chat-core/src/lib.rs")
        self.assertEqual(got["engine"], "")
        self.assertEqual(got["flashboard"], "jev-chat-core jev-chat-io")
        self.assertEqual(got["pty"], "0")
        self.assertEqual(got["native"], "1", "the native app builds on the same crates")

    def test_the_native_app_runs_only_its_own_step(self):
        got = run("dashboard/native/crates/agents/src/interface/chat.rs")
        self.assertEqual((got["native"], got["engine"], got["flashboard"], got["pty"]), ("1", "", "", "0"))
        self.assertEqual(run("docs/guide.md")["native"], "0")

    def test_the_smoke_test_belongs_to_the_native_app(self):
        got = run("dashboard/e2e/smoke/smoke.sh", "dashboard/scripts/measure-idle.sh")
        self.assertEqual((got["native"], got["flashboard"]), ("1", ""))

    def test_the_fixtures_run_every_flashboard_crate(self):
        got = run("dashboard/fixtures/claude-gateway/sample.jsonl")
        self.assertEqual((got["flashboard"], got["native"], got["engine"]),
                         (" ".join(sorted(gate_scope.FLASHBOARD)), "1", ""))

    def test_other_dashboard_files_run_no_build(self):
        got = run("dashboard/README.md", "dashboard/CHANGELOG.md")
        self.assertEqual((got["native"], got["flashboard"], got["engine"]), ("0", "", ""))


class CiScope(unittest.TestCase):
    def ci(self, *files):
        return gate_scope.ci_scope(run(*files))

    def test_everything_or_an_engine_crate_runs_the_whole_gate(self):
        for files in ((), ("Cargo.toml",), ("crates/turn/src/lib.rs",)):
            self.assertEqual(self.ci(*files), {"full": "1"}, files)

    def test_docs_only_run_nothing_heavy(self):
        got = self.ci("docs/guide.md", "README.md")
        self.assertEqual((got["full"], got["engine"], got["flashboard"], got["native"], got["pty"]),
                         ("0", "", "", "0", "0"))

    def test_a_flashboard_crate_runs_every_flashboard_crate(self):
        got = self.ci("dashboard/crates/chat-core/src/lib.rs")
        self.assertEqual(got["flashboard"], " ".join(sorted(gate_scope.FLASHBOARD)))
        self.assertEqual(got["engine"], "")


if __name__ == "__main__":
    unittest.main()
