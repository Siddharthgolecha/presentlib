"""Tests for scripts/publish-docs.sh and scripts/publish-playground.sh against a local bare repository.

No network is used: the "remote" is a bare git repository in a temporary directory that stands in
for github.com. The tests prove that docs publication and playground publication each keep the
other's paths, that the landing-page call to action exists only once playground/index.html does,
and that the two publishers survive racing each other.
"""

import json
import os
import re
import subprocess
import tempfile
import unittest
import shutil
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
ROOT = SCRIPTS.parent
PUBLISH_DOCS = SCRIPTS / "publish-docs.sh"
PUBLISH_PLAYGROUND = SCRIPTS / "publish-playground.sh"

OLD_DOC_PAGE = (
    '<html data-accent-color="blue"><title>presentlib documentation</title>'
    '<nav class="sy-head-links"></nav><img class="dark-logo" src="_static/logo.svg">'
    "<article>{version}</article></html>"
)


def object_format():
    """The object format publish-lib.sh will use for a newly created gh-pages."""
    result = subprocess.run(
        ["git", "-C", str(ROOT), "rev-parse", "--show-object-format"],
        capture_output=True, text=True,
    )
    return result.stdout.strip() if result.returncode == 0 and result.stdout.strip() else "sha1"


def git_env(**extra):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_") and k != "GH_PAGES_PUBLISH_BEFORE_PUSH"}
    env.update({
        "GIT_CONFIG_GLOBAL": os.devnull,
        "GIT_CONFIG_SYSTEM": os.devnull,
        "PUBLISH_RETRY_DELAY": "0",
    })
    env.update(extra)
    return env


def make_docs_build(base, version):
    """A minimal built Sphinx/Shibuya version directory under <base>/<version>."""
    folder = Path(base) / version
    (folder / "_static").mkdir(parents=True)
    (folder / "_static" / "shibuya.css").write_text("theme")
    (folder / "_static" / "version-selector.js").write_text("// old selector")
    (folder / "guide").mkdir()
    (folder / "index.html").write_text(OLD_DOC_PAGE.format(version=version))
    (folder / "guide" / "01-getting-started.html").write_text(
        OLD_DOC_PAGE.format(version=version).replace('src="_static/', 'src="../_static/')
    )
    return Path(base)


def make_playground_build(base, marker="one", wasm=True, info=True, absolute=False, features=()):
    folder = Path(base)
    (folder / "assets").mkdir(parents=True)
    prefix = "/" if absolute else "./"
    (folder / "index.html").write_text(
        f'<!doctype html><script type="module" src="{prefix}assets/app.js"></script><p>{marker}</p>'
    )
    (folder / "assets" / "app.js").write_text(f"// {marker}")
    if wasm:
        (folder / "assets" / "presentlib_wasm_bg.wasm").write_bytes(b"\0asm\1\0\0\0")
    if info:
        (folder / "build-info.json").write_text(
            json.dumps({"version": "0.0.0", "commit": marker, "features": list(features)})
        )
    return folder


class GitPagesTestCase(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self._tmp.cleanup)
        self.tmp = Path(self._tmp.name)
        self.remote = self.tmp / "remote.git"
        subprocess.run(
            ["git", "init", "--quiet", "--bare", f"--object-format={object_format()}", str(self.remote)],
            check=True, env=git_env(),
        )

    # -- helpers ----------------------------------------------------------------------------
    def run_script(self, script, *args, env=None, expect=0):
        result = subprocess.run(
            [shutil.which("bash") or "bash", str(script), *map(str, args)],
            capture_output=True, text=True, env=git_env(**(env or {})),
        )
        self.assertEqual(result.returncode, expect, result.stdout + result.stderr)
        return result

    def publish_docs(self, version, **kwargs):
        build = make_docs_build(tempfile.mkdtemp(dir=self.tmp), version)
        return self.run_script(PUBLISH_DOCS, build, version, self.remote, f"docs: {version}", **kwargs)

    def publish_playground(self, marker="one", **kwargs):
        dist = make_playground_build(Path(tempfile.mkdtemp(dir=self.tmp)) / "dist", marker)
        env = {"PLAYGROUND_SOURCE": f"commit-{marker}", **kwargs.pop("env", {})}
        return self.run_script(PUBLISH_PLAYGROUND, dist, self.remote, f"playground: {marker}", env=env, **kwargs)

    def git(self, *args):
        result = subprocess.run(
            ["git", f"--git-dir={self.remote}", *args], capture_output=True, text=True, check=True, env=git_env(),
        )
        return result.stdout

    def files(self):
        return set(self.git("ls-tree", "-r", "--name-only", "gh-pages").split("\n")) - {""}

    def show(self, path):
        return self.git("show", f"gh-pages:{path}")

    def commit_count(self):
        return int(self.git("rev-list", "--count", "gh-pages").strip())


class IsolationTests(GitPagesTestCase):
    def test_docs_publish_keeps_playground(self):
        self.publish_docs("dev")
        self.publish_playground("one")
        before = {p: self.show(p) for p in self.files() if p.startswith("playground/")}
        self.assertIn("playground/index.html", before)

        self.publish_docs("v0.4.0")

        files = self.files()
        for path, content in before.items():
            self.assertIn(path, files)
            self.assertEqual(self.show(path), content, path)
        manifest = json.loads(self.show("versions.json"))
        self.assertEqual(manifest["versions"], ["dev", "v0.4.0"])
        self.assertNotIn("playground", manifest["versions"])
        self.assertEqual(manifest["playground"], "playground/")
        self.assertIn("Try it online", self.show("index.html"))
        self.assertEqual(self.commit_count(), 1)

    def test_docs_republish_of_same_version_keeps_playground(self):
        self.publish_docs("dev")
        self.publish_playground("one")
        self.publish_docs("dev")
        self.assertIn("playground/index.html", self.files())
        self.assertIn('data-presentlib-playground="true"', self.show("dev/index.html"))

    def test_playground_publish_keeps_docs_and_landing(self):
        self.publish_docs("dev")
        self.publish_docs("v0.4.0")
        docs_before = {p: self.show(p) for p in self.files() if p.startswith(("dev/", "v0.4.0/"))}
        self.assertNotIn("Try it online", self.show("index.html"))

        self.publish_playground("one")

        files = self.files()
        for path in docs_before:
            self.assertIn(path, files)
        # Documentation pages differ only by the generated header link.
        link = re.compile(r'<a data-presentlib-playground="true"[^>]*>Playground</a>')
        for path, content in docs_before.items():
            after = self.show(path)
            if path.endswith(".html") and "_static/" not in path:
                self.assertEqual(len(link.findall(after)), 1, path)
                self.assertEqual(link.sub("", after), content, path)
            else:
                self.assertEqual(after, content, path)
        self.assertIn("index.html", files)
        self.assertIn("Try it online", self.show("index.html"))
        self.assertEqual(json.loads(self.show("versions.json"))["versions"], ["dev", "v0.4.0"])

    def test_playground_republish_replaces_only_playground(self):
        self.publish_docs("v0.4.0")
        self.publish_playground("one")
        self.assertIn("assets/app.js", " ".join(self.files()))
        dist = make_playground_build(self.tmp / "dist-two", "two")
        (dist / "assets" / "app.js").unlink()
        (dist / "assets" / "other.js").write_text("// other")
        self.run_script(PUBLISH_PLAYGROUND, dist, self.remote, env={"PLAYGROUND_SOURCE": "commit-two"})
        files = self.files()
        self.assertIn("playground/assets/other.js", files)
        self.assertNotIn("playground/assets/app.js", files)  # stale file of the previous build is gone
        self.assertIn("v0.4.0/index.html", files)
        self.assertIn("two", self.show("playground/index.html"))
        self.assertEqual(json.loads(self.show("playground/publication.json"))["source"], "commit-two")
        self.assertEqual(self.commit_count(), 1)

    def test_playground_publish_before_any_docs(self):
        self.publish_playground("one")
        files = self.files()
        self.assertIn("playground/index.html", files)
        self.assertNotIn("index.html", files)  # nothing to link to yet; no landing page generated
        self.publish_docs("dev")
        self.assertIn("playground/index.html", self.files())
        self.assertIn("Try it online", self.show("index.html"))
        self.assertEqual(self.commit_count(), 1)

    def test_docs_cannot_publish_playground_as_a_version(self):
        build = make_docs_build(self.tmp / "b", "playground")
        self.run_script(PUBLISH_DOCS, build, "playground", self.remote, expect=2)
        self.assertEqual(self.git("branch", "--list").strip(), "")

    def test_incomplete_playground_builds_are_rejected_and_not_linked(self):
        self.publish_docs("dev")
        cases = {
            "no-wasm": dict(wasm=False),
            "no-build-info": dict(info=False),
            "absolute-urls": dict(absolute=True),
            "debug-hooks": dict(features=["debug-hooks"]),
        }
        for name, options in cases.items():
            dist = make_playground_build(self.tmp / name, name, **options)
            self.run_script(PUBLISH_PLAYGROUND, dist, self.remote, expect=2)
        empty = self.tmp / "empty"
        empty.mkdir()
        self.run_script(PUBLISH_PLAYGROUND, empty, self.remote, expect=2)
        self.assertNotIn("playground/index.html", self.files())
        self.assertNotIn("Try it online", self.show("index.html"))


class RaceTests(GitPagesTestCase):
    def race(self, outer, inner):
        """Run ``outer``; while it is about to push, ``inner`` publishes first (once)."""
        self.publish_docs("dev")
        outer_env = {
            "GH_PAGES_PUBLISH_BEFORE_PUSH": (
                'if [ "$ATTEMPT" = 1 ]; then env -u GH_PAGES_PUBLISH_BEFORE_PUSH ' + inner + "; fi"
            )
        }
        result = outer(outer_env)
        # The first push must have lost the lease, so the retry path really ran.
        self.assertIn("retrying from the current remote", result.stderr)
        return result

    def test_docs_publish_racing_playground_publish(self):
        dist = make_playground_build(self.tmp / "dist-race", "race")
        build = make_docs_build(self.tmp / "docs-race", "v0.4.0")
        inner = (
            f'PLAYGROUND_SOURCE=racer bash "{PUBLISH_PLAYGROUND}" "{dist}" "{self.remote}" racing-playground'
        )
        self.race(
            lambda env: self.run_script(PUBLISH_DOCS, build, "v0.4.0", self.remote, env=env), inner
        )
        files = self.files()
        self.assertIn("playground/index.html", files)  # the winner's path survived
        self.assertIn("v0.4.0/index.html", files)  # the loser's change was re-applied on top
        self.assertIn("dev/index.html", files)
        self.assertEqual(json.loads(self.show("versions.json"))["versions"], ["dev", "v0.4.0"])
        self.assertEqual(self.commit_count(), 1)

    def test_playground_publish_racing_docs_publish(self):
        dist = make_playground_build(self.tmp / "dist-race", "race")
        build = make_docs_build(self.tmp / "docs-race", "v0.5.0")
        inner = f'bash "{PUBLISH_DOCS}" "{build}" v0.5.0 "{self.remote}" racing-docs'
        self.race(
            lambda env: self.run_script(
                PUBLISH_PLAYGROUND, dist, self.remote, env={"PLAYGROUND_SOURCE": "outer", **env}
            ),
            inner,
        )
        files = self.files()
        self.assertIn("playground/index.html", files)
        self.assertIn("v0.5.0/index.html", files)
        manifest = json.loads(self.show("versions.json"))
        self.assertEqual(manifest["versions"], ["dev", "v0.5.0"])
        self.assertEqual(manifest["latest"], "v0.5.0")
        self.assertIn("Try it online", self.show("index.html"))
        self.assertEqual(self.commit_count(), 1)

    def test_gives_up_after_five_failed_pushes(self):
        self.publish_docs("dev")
        hook = self.remote / "hooks" / "pre-receive"
        hook.write_text("#!/bin/sh\necho rejected >&2\nexit 1\n")
        hook.chmod(0o755)
        dist = make_playground_build(self.tmp / "dist-x", "x")
        result = self.run_script(PUBLISH_PLAYGROUND, dist, self.remote, expect=1)
        self.assertIn("after 5 attempts", result.stderr)
        self.assertNotIn("playground/index.html", self.files())


if __name__ == "__main__":
    unittest.main()
