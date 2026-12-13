"""Regression tests for the generated landing page and versioned docs chrome."""

import importlib.util
import json
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location(
    "update_versions", Path(__file__).with_name("update-versions.py")
)
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


class PublicationTests(unittest.TestCase):
    def test_all_versions_and_landing(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            original = (
                '<html data-accent-color="blue"><title>presentlib documentation documentation</title>'
                '<nav class="sy-head-links"></nav>'
                '<img class="light-logo" src="_static/logo.svg">'
                '<img class="dark-logo" src="_static/logo.svg">'
                '<article>Release-specific content.</article></html>'
            )
            for version in ("dev", "v0.1.0", "v0.4.0"):
                folder = site / version
                (folder / "_static").mkdir(parents=True)
                (folder / "_static" / "shibuya.css").write_text("theme")
                (folder / "index.html").write_text(original)
                (folder / "guide").mkdir()
                (folder / "guide" / "01-getting-started.html").write_text(
                    original.replace('src="_static/', 'src="../_static/')
                )
                (folder / "api").mkdir()
                (folder / "api" / "index.html").write_text(original)
            for version in ("v0.1.0", "v0.4.0", "dev"):
                self.assertEqual(module.main(["update", str(site), version]), 0)
            manifest = json.loads((site / "versions.json").read_text())
            self.assertEqual(manifest["latest"], "v0.4.0")
            self.assertEqual(manifest["versions"], ["dev", "v0.4.0", "v0.1.0"])
            landing = (site / "index.html").read_text()
            self.assertIn("Presentations", landing)
            self.assertNotIn("http-equiv=\"refresh\"", landing)
            self.assertIn('href="v0.4.0/guide/01-getting-started.html"', landing)
            self.assertIn('href="v0.1.0/"', landing)
            self.assertNotIn("@@LATEST@@", landing)
            for version in manifest["versions"]:
                folder = site / version
                result = (folder / "index.html").read_text()
                self.assertIn('data-accent-color="teal"', result)
                self.assertIn('<title>presentlib documentation</title>', result)
                self.assertNotIn('documentation documentation', result)
                self.assertIn('src="_static/logo-dark.svg"', result)
                self.assertIn('href="../index.html">Home', result)
                self.assertEqual(result.count('data-presentlib-home='), 1)
                self.assertIn("<article>Release-specific content.</article>", result)
                nested = (folder / "guide" / "01-getting-started.html").read_text()
                self.assertIn('href="../../index.html">Home', nested)
                self.assertEqual((folder / "api" / "index.html").read_text(), original)
                self.assertTrue((folder / "_static" / "favicon.svg").exists())
            snapshot = {p: p.read_bytes() for p in site.rglob("*") if p.is_file()}
            module.main(["update", str(site), "dev"])
            self.assertEqual(snapshot, {p: p.read_bytes() for p in site.rglob("*") if p.is_file()})

    def test_dev_only_and_release_without_guide(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            (site / "dev").mkdir()
            (site / "dev" / "api-reference.html").touch()
            module.main(["update", str(site), "dev"])
            landing = (site / "index.html").read_text()
            self.assertIn('href="dev/api-reference.html"', landing)
            self.assertNotIn("v0.4.0/", landing)
            self.assertNotIn('>Release docs', landing)


if __name__ == "__main__":
    unittest.main()
