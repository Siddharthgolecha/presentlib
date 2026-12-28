"""Focused checks for the visual comparison's pixel and font handling."""

import importlib.util
import json
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch

from PIL import Image

spec = importlib.util.spec_from_file_location("compare_roundtrip", Path(__file__).with_name("compare-roundtrip.py"))
comparison = importlib.util.module_from_spec(spec)
spec.loader.exec_module(comparison)


class CompareRoundTripTests(unittest.TestCase):
    def test_tolerance_and_changed_bounds(self):
        original = Image.new("RGB", (4, 4), "white")
        rebuilt = original.copy()
        rebuilt.putpixel((2, 1), (100, 255, 255))
        ratio, bounds, overlay = comparison.compare(original, rebuilt, 8)
        self.assertEqual(ratio, 1 / 16)
        self.assertEqual(bounds, (2, 1, 3, 2))
        self.assertNotEqual(overlay.getpixel((2, 1)), original.getpixel((2, 1)))
        self.assertEqual(comparison.compare(original, rebuilt, 200)[0], 0)
        self.assertIsNone(comparison.compare(original, Image.new("RGB", (3, 4)), 8))

    def test_font_inventory_and_missing_fonts(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / "deck.pptx"
            with zipfile.ZipFile(path, "w") as package:
                package.writestr("ppt/slides/slide1.xml", '<root><font typeface="Arial"/><font typeface="Missing"/><font typeface="+mn-lt"/></root>')
            self.assertEqual(comparison.font_names(path), ["Arial", "Missing"])
        with patch.object(comparison.sys, "platform", "linux"), patch.object(comparison.shutil, "which", return_value="fc-list"), patch.object(comparison, "run") as run:
            run.return_value.stdout = "Arial,Arial Unicode\n"
            self.assertEqual(comparison.audit_fonts(["Arial", "Missing"])["missing"], ["Missing"])
        with patch.object(comparison.sys, "platform", "linux"), patch.object(comparison.shutil, "which", return_value=None):
            self.assertEqual(comparison.audit_fonts(["Arial"])["status"], "unavailable")
        with patch.object(comparison.sys, "platform", "win32"), patch.object(comparison.shutil, "which", return_value=None), patch.object(comparison, "windows_fonts", return_value={"arial"}):
            self.assertEqual(comparison.audit_fonts(["Arial", "Missing"])["missing"], ["Missing"])

    def test_report_and_threshold(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            source = root / "original.pptx"
            with zipfile.ZipFile(source, "w") as package:
                package.writestr("ppt/slides/slide1.xml", "<root/>")
            output = root / "report"
            original = Image.new("RGB", (4, 4), "white")
            rebuilt = original.copy()
            rebuilt.putpixel((2, 1), (0, 0, 0))

            def fake_run(*args):
                if "--version" in args:
                    return type("Result", (), {"stdout": "LibreOffice test"})()
                if "decompile" in args:
                    Path(args[args.index("--report") + 1]).write_text(
                        json.dumps({"warnings": [{"slide": 1, "message": "mask <lost>"}]}), encoding="utf-8"
                    )
                if "build" in args:
                    Path(args[args.index("-o") + 1]).write_bytes(source.read_bytes())
                return type("Result", (), {"stdout": ""})()

            argv = ["compare-roundtrip.py", str(source), "--output", str(output), "--fail-above", "0.05"]
            with patch.object(comparison.sys, "argv", argv), patch.object(comparison, "run", side_effect=fake_run), \
                    patch.object(comparison, "render", side_effect=[[original], [rebuilt]]), \
                    patch.object(comparison, "audit_fonts", return_value={"status": "unavailable", "missing": []}):
                self.assertEqual(comparison.main(), 1)
            summary = json.loads((output / "summary.json").read_text(encoding="utf-8"))
            self.assertEqual(summary["slides"][0]["changed_bounds"], [2, 1, 3, 2])
            self.assertEqual(summary["slides"][0]["changed_pixel_ratio"], 1 / 16)
            self.assertIn("mask &lt;lost&gt;", (output / "index.html").read_text(encoding="utf-8"))
            self.assertTrue((output / "slide-001-changes.png").is_file())


if __name__ == "__main__":
    unittest.main()
