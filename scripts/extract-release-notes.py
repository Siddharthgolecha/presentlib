#!/usr/bin/env python3
"""Extract release notes for a specific version from CHANGELOG.md.

Usage: scripts/extract-release-notes.py <version> [changelog-path]

Accepts tags like "v0.2.0" or "0.2.0" and prints the Markdown body under the
matching `## [X.Y.Z]` heading. Exits with code 1 if the version is not found.
"""

import re
import sys
from pathlib import Path

HEADING_RE = re.compile(r"^## \[([^\]]+)\](?:\s+-\s+.*)?\s*$")


def extract_version(text: str, version: str) -> str | None:
    target = version.strip().lstrip("vV")
    lines = text.splitlines()
    capturing = False
    collected: list[str] = []

    for line in lines:
        m = HEADING_RE.match(line)
        if m:
            if capturing:
                break
            if m.group(1).strip().lstrip("vV") == target:
                capturing = True
            continue
        if capturing:
            if line.startswith("[") and "]: http" in line:
                break
            collected.append(line)

    if not capturing:
        return None
    while collected and not collected[0].strip():
        collected.pop(0)
    while collected and not collected[-1].strip():
        collected.pop()
    return "\n".join(collected)


def main(argv: list[str]) -> int:
    if len(argv) < 2 or len(argv) > 3:
        print("usage: extract-release-notes.py <version> [changelog-path]", file=sys.stderr)
        return 2
    version = argv[1]
    changelog = Path(argv[2]) if len(argv) == 3 else Path(__file__).resolve().parent.parent / "CHANGELOG.md"
    if not changelog.is_file():
        print(f"error: changelog not found: {changelog}", file=sys.stderr)
        return 2
    notes = extract_version(changelog.read_text(encoding="utf-8"), version)
    if notes is None:
        print(f"error: version {version!r} not found in {changelog}", file=sys.stderr)
        return 1
    print(notes)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
