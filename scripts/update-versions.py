#!/usr/bin/env python3
"""Register a docs version on the published site and refresh the root redirect.

Usage: scripts/update-versions.py <site-dir> <version>

<site-dir> is the root of the gh-pages checkout. <version> is either "dev" or a
release tag such as "v0.1.0" (a directory of that name must already exist in
<site-dir>). The script:

  * adds <version> to <site-dir>/versions.json, creating the file if needed,
  * orders versions as "dev" first, then releases newest first,
  * marks the newest stable release as "latest" ("dev" if there is none),
  * rewrites <site-dir>/index.html as a redirect to the latest version,
  * creates <site-dir>/.nojekyll.

versions.json looks like:

    {"latest": "v0.1.0", "versions": ["dev", "v0.1.0"]}

Only the Python standard library is used.
"""

import json
import re
import sys
from pathlib import Path

VERSION_RE = re.compile(r"^v(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$")

REDIRECT = """<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>presentlib documentation</title>
<meta http-equiv="refresh" content="0; url={target}/">
<link rel="canonical" href="{target}/">
<link rel="icon" type="image/svg+xml" href="{target}/book-assets/favicon.svg">
<style>
  :root {{
    --bg: #0b0f17;
    --card-bg: #0f172a;
    --border: #1e293b;
    --text: #f1f5f9;
    --text-muted: #94a3b8;
    --accent: #3b82f6;
  }}
  @media (prefers-color-scheme: light) {{
    :root {{
      --bg: #f8fafc;
      --card-bg: #ffffff;
      --border: #e2e8f0;
      --text: #0f172a;
      --text-muted: #64748b;
      --accent: #2563eb;
    }}
  }}
  body {{
    margin: 0;
    min-height: 100vh;
    display: flex;
    align-items: center;
    justify-content: center;
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
    background-color: var(--bg);
    color: var(--text);
  }}
  .card {{
    background: var(--card-bg);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 32px 40px;
    text-align: center;
    box-shadow: 0 10px 25px -5px rgba(0, 0, 0, 0.1);
    max-width: 360px;
  }}
  .brand {{
    font-size: 1.4rem;
    font-weight: 700;
    letter-spacing: -0.02em;
    background: linear-gradient(135deg, #3b82f6 0%, #6366f1 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    margin-bottom: 8px;
  }}
  .message {{
    font-size: 0.92rem;
    color: var(--text-muted);
    margin-bottom: 20px;
  }}
  .spinner {{
    width: 28px;
    height: 28px;
    margin: 0 auto 16px auto;
    border: 3px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }}
  @keyframes spin {{
    to {{ transform: rotate(360deg); }}
  }}
  a {{
    color: var(--accent);
    text-decoration: none;
    font-weight: 500;
  }}
  a:hover {{
    text-decoration: underline;
  }}
</style>
</head>
<body>
<div class="card">
  <div class="spinner"></div>
  <div class="brand">presentlib</div>
  <div class="message">Redirecting to documentation (<a href="{target}/">{target}</a>)...</div>
</div>
</body>
</html>
"""


def release_key(version):
    """Sort key for release tags: newest first once reversed. Stable beats pre-release."""
    major, minor, patch, pre = VERSION_RE.match(version).groups()
    # A version without a pre-release tag sorts after (is newer than) one with a tag.
    return (int(major), int(minor), int(patch), pre is None, pre or "")


def is_stable(version):
    match = VERSION_RE.match(version)
    return bool(match) and match.group(4) is None


def ordered(versions):
    releases = sorted(
        (v for v in versions if VERSION_RE.match(v)), key=release_key, reverse=True
    )
    return (["dev"] if "dev" in versions else []) + releases


def main(argv):
    if len(argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    site = Path(argv[1])
    version = argv[2]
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
    known.add(version)
    # Drop entries whose directory was removed from the site.
    known = {v for v in known if (site / v).is_dir()}

    versions = ordered(known)
    stable = [v for v in versions if is_stable(v)]
    latest = stable[0] if stable else ("dev" if "dev" in versions else versions[0])

    manifest.write_text(
        json.dumps({"latest": latest, "versions": versions}, indent=2) + "\n"
    )
    (site / "index.html").write_text(REDIRECT.format(target=latest))
    (site / ".nojekyll").touch()
    print(f"versions: {', '.join(versions)}; latest: {latest}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
