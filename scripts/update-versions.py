#!/usr/bin/env python3
"""Update the version manifest, publish the landing page and synchronize branding.

Usage: scripts/update-versions.py <site-dir> [<version>]

Only generated website chrome is changed across existing documentation versions.
Release content, version-specific links, source tags and Rust API output remain
untouched. No third-party Python dependencies are required.

Without <version> nothing is added to the manifest: the landing page, manifest and
chrome are regenerated from the versions already in <site-dir>. If there are no
documentation versions yet, nothing is generated.

<site-dir>/playground/ belongs to scripts/publish-playground.sh. It is never a
documentation version, never listed under "versions" and never modified here. It is
only read: the playground links (landing-page call to action, header link of every
Sphinx page) exist exactly while <site-dir>/playground/index.html exists, and are
removed again when it does not.
"""

import html
import json
import os
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
LANDING = ROOT / "docs-assets" / "landing" / "index.html"
STATIC = ROOT / "docs-assets" / "static"
# Real compiled slides shown on the landing page: (repository path, local name).
LANDING_IMAGES = (
    ("docs/images/guide/10-cookbook/quantum-tutorial-showpiece.png", "quantum-tutorial-showpiece.png"),
    ("docs/images/guide/10-cookbook/escape-velocity.png", "escape-velocity.png"),
    ("docs/images/guide/10-cookbook/conference-talk-pipeline.png", "conference-talk-pipeline.png"),
    ("docs/images/guide/10-cookbook/decision-brief.png", "decision-brief.png"),
    ("docs/images/guide/10-cookbook/decision-brief.png", "decision-brief.png"),
)
VERSION_RE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$")
# Top-level site directories that are not documentation versions.
PLAYGROUND = "playground"
PLAYGROUND_LINK = re.compile(r'<a data-presentlib-playground="true"[^>]*>[^<]*</a>')
HOME_LINK = re.compile(r'(<a data-presentlib-home="true"[^>]*>[^<]*</a>)')


def release_key(version):
    """Sort key for release tags: newest first once reversed. Stable beats pre-release."""
    major, minor, patch, pre = VERSION_RE.match(version).groups()
    # A version without a pre-release tag sorts after (is newer than) one with a tag.
    return (int(major), int(minor), int(patch), pre is None, pre or "")


def is_stable(version):
    match = VERSION_RE.match(version)
    return bool(match) and match.group(4) is None


def playground_published(site):
    """True once a built playground is present in the site tree."""
    return (site / PLAYGROUND / "index.html").is_file()


def ordered(versions):
    releases = sorted(
        (v for v in versions if VERSION_RE.match(v)), key=release_key, reverse=True
    )
    return (["dev"] if "dev" in versions else []) + releases



def render_page(template, replacements, *, download=False):
    """Compose the homepage and downloads from the same header and theme."""
    shared = ROOT / "docs-assets" / "shared"
    header = (shared / "header.html").read_text(encoding="utf-8")
    theme = (shared / "theme.js").read_text(encoding="utf-8")
    values = {
        "@@SITE_HEADER@@": header,
        "@@SITE_CSS@@": (shared / "site.css").read_text(encoding="utf-8"),
        "@@THEME_INIT@@": f"<script>{theme}</script>",
        "@@HOME@@": "../" if download else "#top",
        "@@DOWNLOAD@@": "./" if download else "download/",
        "@@CURRENT@@": 'aria-current="page" ' if download else "",
        **replacements,
    }
    if download:
        values["@@DOWNLOAD_CSS@@"] = (ROOT / "docs-assets/download/download.css").read_text(encoding="utf-8")
    values["@@PREFIX@@"] = "../" if download else ""
    for token, value in values.items():
        template = template.replace(token, value)
    if re.search(r"@@[A-Z_]+@@", template):
        raise ValueError("unresolved page placeholder")
    return template


def publish_branding(site, versions, latest):
    """Refresh the landing page and Sphinx header assets in one publication."""
    playground = playground_published(site)
    assets = site / "assets" / "landing"
    assets.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(STATIC / "favicon.svg", assets / "favicon.svg")
    social = ROOT / "assets" / "branding" / "social-preview.png"
    if social.is_file():
        shutil.copyfile(social, assets / "social-preview.png")
    template = LANDING.read_text(encoding="utf-8")
    # Prefer local, version-independent copies of the real compiled slides.
    # Older publishing refs may not have these examples; keep the original URLs
    # in that case instead of creating broken local links.
    for relative, name in LANDING_IMAGES:
        source = ROOT / relative
        if source.is_file():
            shutil.copyfile(source, assets / name)
            template = template.replace(
                f"https://raw.githubusercontent.com/Siddharthgolecha/presentlib/main/{relative}",
                f"assets/landing/{name}",
            )
    guide = "guide/01-getting-started.html"
    if not (site / latest / guide).is_file():
        guide = "api-reference.html" if (site / latest / "api-reference.html").is_file() else ""
    archive = "".join(
        f'<a href="{html.escape(v)}/">{html.escape(v)}</a>'
        for v in versions if v not in (latest, "dev")
    )
    dev = '<a href="dev/">Dev docs ↗</a>' if "dev" in versions and latest != "dev" else ""
    # The playground call to action is rendered only when the playground exists;
    # before the first playground publication the page is the plain docs landing page.
    replacements = {
        "@@PLAYGROUND_NAV@@": '<a href="@@PREFIX@@playground/">Playground</a>' if playground else "",
        "@@PLAYGROUND_CTA@@": (
            '<a class="primary" href="playground/">Try it online <span aria-hidden="true">↗</span></a>'
            '<span class="badge">Experimental</span>'
        ) if playground else "",
        "@@GET_STARTED_CLASS@@": "secondary" if playground else "primary",
        "@@SOURCE_LABEL@@": "GitHub" if playground else "View source",
        "@@PLAYGROUND_NOTE@@": (
            '<p class="pg-note">Experimental. Compiles in your browser with the real compiler; '
            'your files never leave it.</p>'
        ) if playground else "",
        "@@LATEST@@": latest,
        "@@LATEST_LABEL@@": "Dev docs" if latest == "dev" else f"Release docs · {latest}",
        "@@GET_STARTED@@": f"{latest}/{guide}",
        "@@ARCHIVE_LINKS@@": archive,
        "@@DEV_LINK@@": dev,
    }
    (site / "index.html").write_text(render_page(template, replacements), encoding="utf-8")
    source = ROOT / "docs-assets" / "download"
    folder = site / "download"
    folder.mkdir(exist_ok=True)
    page = (source / "index.html").read_text(encoding="utf-8")
    (folder / "index.html").write_text(render_page(page, replacements, download=True), encoding="utf-8")
    shutil.copyfile(source / "download.js", folder / "download.js")

    for version in versions:
        folder = site / version
        static = folder / "_static"
        # All currently published versions use Sphinx/Shibuya. Do not rewrite
        # other documentation generators or any separately built Rust API docs.
        if not (static / "shibuya.css").is_file():
            continue
        for name in ("logo.svg", "logo-dark.svg", "favicon.svg"):
            shutil.copyfile(STATIC / name, static / name)
        # Only versions that already load the selector get the current copy.
        if (static / "version-selector.js").is_file():
            shutil.copyfile(STATIC / "version-selector.js", static / "version-selector.js")
        for page in folder.rglob("*.html"):
            rel = page.relative_to(folder)
            if rel.parts[0] in ("api", "_static", "_sources", "_images"):
                continue
            original = page.read_text(encoding="utf-8")
            if 'data-accent-color=' not in original:
                continue
            updated = re.sub(
                r'(<html\b[^>]*\bdata-accent-color=")[^"]+(")',
                r'\g<1>teal\2', original, count=1,
            )
            # Fix the old Sphinx project-name duplication without changing page content.
            updated = re.sub(
                r'(<title>[^<]*)presentlib documentation documentation(</title>)',
                r'\g<1>presentlib documentation\2', updated, count=1,
            )
            # Shibuya renders separate light/dark logo elements. Use explicit
            # dark artwork so manual theme selection also changes the logo.
            updated = re.sub(
                r'(<img\b[^>]*\bclass="dark-logo"[^>]*\bsrc="[^"]*?/)logo\.svg(")',
                r'\g<1>logo-dark.svg\2', updated, count=1,
            )
            # Keep Sphinx's brand link to the version index; add a separate
            # project homepage link, relative to each document's depth.
            nav = '<nav class="sy-head-links">'
            if nav in updated and 'data-presentlib-home=' not in updated:
                home = Path(os.path.relpath(site / "index.html", page.parent)).as_posix()
                updated = updated.replace(
                    nav, nav + f'<a data-presentlib-home="true" href="{html.escape(home)}">Home</a>', 1
                )
            # The playground link follows the playground: added while it exists,
            # removed otherwise, always relative to this document's depth.
            updated = PLAYGROUND_LINK.sub("", updated)
            if playground:
                target = Path(os.path.relpath(site / PLAYGROUND, page.parent)).as_posix() + "/"
                link = f'<a data-presentlib-playground="true" href="{html.escape(target)}">Playground</a>'
                updated = HOME_LINK.sub(lambda m: m.group(1) + link, updated, count=1)
            if updated != original:
                page.write_text(updated, encoding="utf-8")


def main(argv):
    if len(argv) not in (2, 3):
        print(__doc__, file=sys.stderr)
        return 2
    site = Path(argv[1])
    version = argv[2] if len(argv) == 3 else None
    if version is not None:
        if version != "dev" and not VERSION_RE.match(version):
            print(f"error: unsupported version name: {version!r}", file=sys.stderr)
            return 2
        if not (site / version).is_dir():
            print(f"error: {site / version} does not exist", file=sys.stderr)
            return 2

    manifest = site / "versions.json"
    known = set()
    if manifest.exists():
        known = set(json.loads(manifest.read_text())["versions"])
    if version is not None:
        known.add(version)
    # Only "dev" and release tags are documentation versions; drop entries whose
    # directory was removed from the site.
    known = {v for v in known if (v == "dev" or VERSION_RE.match(v)) and (site / v).is_dir()}

    versions = ordered(known)
    if not versions:
        (site / ".nojekyll").touch()
        print("no documentation versions yet; landing page and manifest not generated")
        return 0
    stable = [v for v in versions if is_stable(v)]
    latest = stable[0] if stable else ("dev" if "dev" in versions else versions[0])

    document = {"latest": latest, "versions": versions}
    if playground_published(site):
        # A separate key: the playground is not a documentation version. Relative to the manifest.
        document["playground"] = f"{PLAYGROUND}/"
    manifest.write_text(json.dumps(document, indent=2) + "\n")
    publish_branding(site, versions, latest)
    (site / ".nojekyll").touch()
    print(f"versions: {', '.join(versions)}; latest: {latest}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
