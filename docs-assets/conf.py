"""Sphinx configuration for the presentlib docs site (Shibuya theme).

Build with the config directory pointing here and the (link-rewritten) docs as source:

    sphinx-build -b html -c docs-assets <docs-source> <output-dir>
"""

import re

project = "presentlib"
copyright = "presentlib contributors"

root_doc = "index"
extensions = ["myst_parser", "sphinxcontrib.mermaid"]
source_suffix = {".md": "markdown"}
exclude_patterns = ["README.md", "features/charts-v040-handoff.md", "features/v012-next-feature-plan.md"]
suppress_warnings = ["misc.highlighting_failure"]

myst_heading_anchors = 3
myst_fence_as_directive = ["mermaid"]

html_theme = "shibuya"
html_static_path = ["static"]
html_favicon = "static/favicon.svg"
html_logo = "static/logo.svg"
html_js_files = ["version-selector.js"]
html_theme_options = {
    "github_url": "https://github.com/Siddharthgolecha/presentlib",
    "accent_color": "teal",
    "globaltoc_expand_depth": 1,
}


_RUSTDOC_LINK = re.compile(r"\[([^\]]+)\]\((api/[^)]+)\)")


def _link_rustdoc(app, docname, source):
    """Turn links into the cargo doc output (``api/...``) into raw HTML anchors.

    The rustdoc tree is copied next to the built pages at publish time, so it
    does not exist as a Sphinx document and MyST would report a missing target.
    """

    def anchor(match):
        text = re.sub(r"`([^`]+)`", r"<code>\1</code>", match.group(1))
        return f'<a href="{match.group(2)}">{text}</a>'

    source[0] = _RUSTDOC_LINK.sub(anchor, source[0])


def setup(app):
    app.connect("source-read", _link_rustdoc)
