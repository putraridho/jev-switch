#!/usr/bin/env python3
"""Tests for `scripts/comment_policy.py`: doc comments and `// SAFETY:` are allowed, a bare
`//` line is not.

Run:  python3 -I scripts/test_comment_policy.py
"""

import subprocess
import sys
import tempfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "comment_policy.py"


def run(root):
    return subprocess.run(["python3", "-I", str(SCRIPT), str(root)], capture_output=True, text=True)


def main():
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        crates = root / "crates"
        crates.mkdir()
        file = crates / "a.rs"

        file.write_text("//! module doc\n/// fn doc\nfn f() {\n    // SAFETY: x\n    // bad\n}\n")
        r = run(root)
        assert r.returncode == 1, r.stdout + r.stderr
        assert "// bad" in r.stdout, r.stdout

        file.write_text("//! module doc\n/// fn doc\nfn f() {\n    // SAFETY: x\n}\n")
        r = run(root)
        assert r.returncode == 0, r.stdout + r.stderr

        # A `//` inside a string is not a comment at line start.
        file.write_text('fn f() {\n    let url = "http://example.com";\n}\n')
        r = run(root)
        assert r.returncode == 0, r.stdout + r.stderr

    print("test_comment_policy.py ok")
    return 0


if __name__ == "__main__":
    sys.exit(main())
