"""Verify that the release packages only outputs of the current web sources."""
from pathlib import Path
import tempfile
import unittest

from package import web_artifacts


class WebArtifacts(unittest.TestCase):
    def test_only_current_outputs_are_packaged(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            web, dist = root / "web", root / "dist"
            web.mkdir()
            dist.mkdir()
            for name in ("app.ts", "board.ts", "ambient.d.ts"):
                (web / name).touch()
            expected = ["app.js", "board.js", "index.html", "mark.svg", "style.css"]
            for name in (*expected, "stale-debug.js", "local-notes.txt"):
                (dist / name).write_text("fixture", encoding="utf-8")
            self.assertEqual([p.name for p in web_artifacts(root)], expected)
            (dist / "app.js").unlink()
            with self.assertRaisesRegex(ValueError, "missing compiled web asset: app.js"):
                web_artifacts(root)


if __name__ == "__main__":
    unittest.main()
