"""Copy script tests against a fake GitHub CLI. No network or design access."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parent / "copy-design.py"
COMMIT = "c" * 64
TAG_OBJECT = "d" * 64
# Serves one annotated tag, v1.2.3, from the directory in FAKE_DESIGN.
FAKE_GH = """#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
root = Path(os.environ["FAKE_DESIGN"])
args = [a for a in sys.argv[2:] if not a.startswith("Accept:") and a != "-H"]
path = args[0]
with open(root / "calls", "a") as calls:
    calls.write(path + "\\n")
prefix = "repos/upmaru/design/"
if path == prefix + "git/ref/tags/v1.2.3":
    print(json.dumps({"object": {"type": "tag", "sha": "%s"}}))
elif path == prefix + "git/tags/%s":
    print(json.dumps({"object": {"type": "commit", "sha": "%s"}}))
elif path.startswith(prefix + "contents/") and path.endswith("?ref=%s"):
    file = root / "repo" / path[len(prefix + "contents/"):].split("?")[0]
    if not file.is_file():
        sys.exit("gh: Not Found (HTTP 404)")
    sys.stdout.buffer.write(file.read_bytes())
else:
    sys.exit("gh: Not Found (HTTP 404)")
""" % (TAG_OBJECT, TAG_OBJECT, COMMIT, COMMIT)


class CopyDesign(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.root)
        (self.root / "scripts").mkdir()
        shutil.copy(SCRIPT, self.root / "scripts" / SCRIPT.name)
        self.assets = self.root / "crates" / "workspace-ui" / "assets"
        (self.assets / "fonts").mkdir(parents=True)
        (self.assets / "fonts" / "keep.ttf").write_bytes(b"font")
        bin_dir = self.root / "bin"
        bin_dir.mkdir()
        (bin_dir / "gh").write_text(FAKE_GH)
        (bin_dir / "gh").chmod(0o755)
        self.design = self.root / "design"
        repo = self.design / "repo"
        (repo / "gpui").mkdir(parents=True)
        (repo / "logo").mkdir()
        (repo / "gpui" / "upmaru.json").write_text('{"themes": []}\n')
        (repo / "tokens.json").write_text('{"color": {}}\n')
        (repo / "logo" / "mark.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg"/>\n')
        for pose in ("rest", "awake", "think"):
            (repo / "logo" / f"orb-{pose}.svg").write_text('<svg xmlns="http://www.w3.org/2000/svg"/>\n')
        self.env = {**os.environ, "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
                    "FAKE_DESIGN": str(self.design)}

    def run_copy(self, tag="v1.2.3"):
        return subprocess.run([sys.executable, "-B", str(self.root / "scripts" / SCRIPT.name), tag],
                              env=self.env, capture_output=True, text=True)

    def snapshot(self):
        return {p.relative_to(self.assets): (p.read_bytes(), p.stat().st_mtime_ns)
                for p in sorted(self.assets.rglob("*")) if p.is_file()}

    def test_copies_records_and_repeats_without_changes(self):
        result = self.run_copy()
        self.assertEqual(result.returncode, 0, result.stderr)
        record = json.loads((self.assets / "design.json").read_text())
        self.assertEqual(record["tag"], "v1.2.3")
        self.assertEqual(record["commit"], COMMIT)
        self.assertEqual(record["files"]["mark.svg"]["source"], "logo/mark.svg")
        self.assertEqual((self.assets / "tokens.json").read_text(), '{"color": {}}\n')
        self.assertEqual(sorted(p.name for p in self.assets.iterdir()),
                         ["design.json", "fonts", "mark.svg", "pictures", "tokens.json", "upmaru.json"])
        self.assertEqual(sorted(p.name for p in (self.assets / "pictures/source").iterdir()),
                         ["orb-awake.svg", "orb-rest.svg", "orb-think.svg"])
        # Files are read at the resolved commit, never at a moving name.
        calls = (self.design / "calls").read_text().splitlines()
        self.assertTrue(all(c.endswith(f"?ref={COMMIT}") for c in calls if "/contents/" in c))
        before = self.snapshot()
        again = self.run_copy()
        self.assertEqual(again.returncode, 0, again.stderr)
        self.assertIn("no changes", again.stdout)
        self.assertEqual(self.snapshot(), before)

    def test_accepts_a_declaration_and_comment_before_the_svg(self):
        mark = ('<?xml version="1.0" encoding="UTF-8"?>\n<!-- Upmaru -->\n'
                '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1 1"/>\n')
        (self.design / "repo" / "logo" / "mark.svg").write_text(mark)
        result = self.run_copy()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual((self.assets / "mark.svg").read_text(), mark)

    def test_failures_leave_the_files_alone(self):
        self.assertEqual(self.run_copy().returncode, 0)
        before = self.snapshot()
        for tag in ["v9.9.9", "main", "v1.2", "../v1.2.3"]:
            with self.subTest(tag=tag):
                self.assertNotEqual(self.run_copy(tag).returncode, 0)
                self.assertEqual(self.snapshot(), before)
        broken = {
            "gpui/upmaru.json": ["{"],
            "logo/mark.svg": [
                "<html/>",
                '<svg xmlns="http://www.w3.org/2000/svg"',
                "<svgfoo/>",
                "<svg/>",
            ],
        }
        for name, texts in broken.items():
            original = (self.design / "repo" / name).read_text()
            for text in texts:
                with self.subTest(file=name, text=text):
                    (self.design / "repo" / name).write_text(text)
                    self.assertNotEqual(self.run_copy().returncode, 0)
                    self.assertEqual(self.snapshot(), before)
            (self.design / "repo" / name).write_text(original)
        (self.design / "repo" / "tokens.json").unlink()
        self.assertNotEqual(self.run_copy().returncode, 0)
        self.assertEqual(self.snapshot(), before)


if __name__ == "__main__":
    unittest.main()
