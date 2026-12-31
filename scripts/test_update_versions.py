"""Regression tests for the generated landing page and versioned docs chrome."""

import html
import importlib.util
import json
import re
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
            landing = (site / "index.html").read_text(encoding="utf-8")
            self.assertIn("Presentations", landing)
            self.assertIn('href="download/"', landing)
            page = (site / "download" / "index.html").read_text(encoding="utf-8")
            self.assertNotIn("@@", page)
            self.assertIn('aria-current="page"', page)
            self.assertIn('href="../v0.4.0/"', page)
            self.assertIn('data-theme-pref=dark', page)
            self.assertNotIn('href="download.css"', page)
            for name in ("site.css", "theme.js"):
                component = (module.ROOT / "docs-assets/shared" / name).read_text(encoding="utf-8")
                self.assertIn(component, landing)
                self.assertIn(component, page)
            self.assertEqual(page.count('id="theme"'), 1)
            self.assertEqual(landing.count('id="theme"'), 1)
            self.assertTrue((site / "download" / "download.js").is_file())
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
            landing = (site / "index.html").read_text(encoding="utf-8")
            self.assertIn('href="dev/api-reference.html"', landing)
            self.assertNotIn("v0.4.0/", landing)
            self.assertNotIn('>Release docs', landing)


def make_site(site, versions=("dev", "v0.4.0")):
    original = (
        '<html data-accent-color="blue"><title>presentlib documentation</title>'
        '<nav class="sy-head-links"></nav><img class="dark-logo" src="_static/logo.svg">'
        "<article>Release-specific content.</article></html>"
    )
    for version in versions:
        folder = site / version
        (folder / "_static").mkdir(parents=True)
        (folder / "_static" / "shibuya.css").write_text("theme")
        (folder / "_static" / "version-selector.js").write_text("// old selector")
        (folder / "guide").mkdir()
        (folder / "index.html").write_text(original)
        (folder / "guide" / "01-getting-started.html").write_text(
            original.replace('src="_static/', 'src="../_static/')
        )
    return original


def update_all(site):
    for version in ("dev", "v0.4.0"):
        assert module.main(["update", str(site), version]) == 0


def add_playground(site):
    (site / "playground" / "assets").mkdir(parents=True)
    (site / "playground" / "index.html").write_text("<!doctype html><p>playground</p>")
    (site / "playground" / "assets" / "app.js").write_text("// app")


class PlaygroundTests(unittest.TestCase):
    def test_cta_hidden_until_playground_exists(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            make_site(site)
            update_all(site)
            landing = (site / "index.html").read_text(encoding="utf-8")
            self.assertNotIn("Try it online", landing)
            self.assertNotIn('href="playground/', landing)
            self.assertNotIn("Experimental.", landing)
            self.assertNotIn("@@", landing)
            # Without playground the docs call to action stays the primary one.
            self.assertIn('class="primary" href="v0.4.0/guide/01-getting-started.html"', landing)
            self.assertIn("View source", landing)
            self.assertNotIn("playground", json.loads((site / "versions.json").read_text()))
            for page in ("dev/index.html", "v0.4.0/guide/01-getting-started.html"):
                self.assertNotIn("data-presentlib-playground", (site / page).read_text())

    def test_cta_shown_when_playground_exists(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            make_site(site)
            add_playground(site)
            update_all(site)
            landing = (site / "index.html").read_text(encoding="utf-8")
            # Relative to the landing page, so it resolves to /presentlib/playground/.
            self.assertIn('<a class="primary" href="playground/">Try it online', landing)
            self.assertIn('<span class="badge">Experimental</span>', landing)
            self.assertIn('<a class="secondary" href="v0.4.0/guide/01-getting-started.html">Get started', landing)
            self.assertIn(">GitHub ↗</a></div>", landing)
            self.assertIn('<a href="playground/">Playground</a>', landing)
            self.assertEqual(landing.count('class="primary"'), 1)
            self.assertNotIn("@@", landing)
            self.assertNotIn('href="/', landing)

    def test_playground_is_never_a_docs_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            make_site(site)
            add_playground(site)
            # The playground has its own shibuya-looking tree: it must still be left alone.
            (site / "playground" / "_static").mkdir()
            (site / "playground" / "_static" / "shibuya.css").write_text("x")
            (site / "versions.json").write_text(
                json.dumps({"latest": "dev", "versions": ["dev", "playground", "v0.4.0"]})
            )
            before = {p: p.read_bytes() for p in (site / "playground").rglob("*") if p.is_file()}
            update_all(site)
            manifest = json.loads((site / "versions.json").read_text())
            self.assertEqual(manifest["versions"], ["dev", "v0.4.0"])
            self.assertEqual(manifest["playground"], "playground/")
            self.assertEqual(before, {p: p.read_bytes() for p in (site / "playground").rglob("*") if p.is_file()})
            self.assertNotIn('href="playground/"', (site / "index.html").read_text(encoding="utf-8").replace(
                '<a href="playground/">Playground</a>', "").replace(
                '<a class="primary" href="playground/">', ""))
            self.assertEqual(module.main(["update", str(site), "playground"]), 2)

    def test_header_link_added_to_old_versions_with_relative_urls_and_removed(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            original = make_site(site)
            update_all(site)
            add_playground(site)
            self.assertEqual(module.main(["update", str(site)]), 0)  # playground publication form
            top = (site / "v0.4.0" / "index.html").read_text()
            nested = (site / "v0.4.0" / "guide" / "01-getting-started.html").read_text()
            self.assertIn('data-presentlib-playground="true" href="../playground/">Playground</a>', top)
            self.assertIn('data-presentlib-playground="true" href="../../playground/">Playground</a>', nested)
            self.assertEqual(top.count("data-presentlib-playground"), 1)
            self.assertIn("<article>Release-specific content.</article>", top)
            # Idempotent.
            snapshot = {p: p.read_bytes() for p in site.rglob("*") if p.is_file()}
            module.main(["update", str(site)])
            self.assertEqual(snapshot, {p: p.read_bytes() for p in site.rglob("*") if p.is_file()})
            # The selector script is refreshed in already built versions.
            current = (module.STATIC / "version-selector.js").read_text()
            self.assertEqual((site / "v0.4.0" / "_static" / "version-selector.js").read_text(), current)
            # Removing the playground removes every link again and restores the original chrome.
            for child in sorted((site / "playground").rglob("*"), reverse=True):
                child.unlink() if child.is_file() else child.rmdir()
            (site / "playground").rmdir()
            module.main(["update", str(site)])
            self.assertNotIn("data-presentlib-playground", (site / "v0.4.0" / "index.html").read_text())
            self.assertNotIn("Try it online", (site / "index.html").read_text(encoding="utf-8"))
            self.assertNotIn("playground", json.loads((site / "versions.json").read_text()))
            self.assertNotEqual(original, "")

    def test_version_selector_lists_playground_separately(self):
        script = (module.STATIC / "version-selector.js").read_text()
        self.assertIn("manifest.playground", script)
        self.assertIn("Playground (experimental)", script)
        # It must not be pushed through go(): "playground" is not a docs version.
        self.assertNotIn('go("playground")', script)

    def test_regenerate_without_version_and_without_docs(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            add_playground(site)
            self.assertEqual(module.main(["update", str(site)]), 0)
            self.assertFalse((site / "index.html").exists())
            self.assertFalse((site / "versions.json").exists())
            self.assertTrue((site / "playground" / "index.html").exists())


class LandingExhibitTests(unittest.TestCase):
    def test_compiled_slides_are_copied_and_linked_locally(self):
        with tempfile.TemporaryDirectory() as tmp:
            site = Path(tmp)
            make_site(site)
            update_all(site)
            landing = (site / "index.html").read_text(encoding="utf-8")
            for relative, name in module.LANDING_IMAGES:
                with self.subTest(image=name):
                    copied = site / "assets" / "landing" / name
                    self.assertEqual(copied.read_bytes(), (module.ROOT / relative).read_bytes())
                    self.assertIn(f'src="assets/landing/{name}"', landing)
            self.assertNotIn("raw.githubusercontent.com", landing)

    def test_source_exhibit_matches_the_quantum_tutorial(self):
        # The landing page shows the code that builds the tutorial's Grover slide next to its render. The
        # slide quotes the same lines in a <codeblock>; both must be the deck's real markup.
        landing = module.LANDING.read_text(encoding="utf-8")
        pre = re.search(r"<pre>(.*?)</pre>", landing, re.S)
        self.assertIsNotNone(pre)
        shown = html.unescape(re.sub(r"<[^>]+>", "", pre.group(1)))
        deck = (module.ROOT / "examples/guide/10-cookbook/quantum-tutorial/deck.html").read_text(encoding="utf-8")
        quoted = re.search(r'<codeblock lang="html" title="deck.html"[^>]*>\n(.*?)\n\s*</codeblock>', deck, re.S)
        self.assertIsNotNone(quoted)
        self.assertEqual(shown, quoted.group(1))
        # Outside the codeblock, the quoted lines appear in order, indented as the deck needs them.
        built = [line.strip() for line in deck.replace(quoted.group(0), "").splitlines()]
        wanted = [line.strip() for line in quoted.group(1).splitlines()]
        at = built.index(wanted[1]) - 1
        for line in wanted:
            at = built.index(line, at)
            at += 1


if __name__ == "__main__":
    unittest.main()
