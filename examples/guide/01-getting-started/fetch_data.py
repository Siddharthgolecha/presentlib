#!/usr/bin/env python3
"""Regenerate data/releases.json from presentlib's own CHANGELOG.md and git tags.

    python3 examples/guide/01-getting-started/fetch_data.py

Standard library only, and offline: it reads the repository this example lives in. For every
`## [x.y.z] - date` heading in CHANGELOG.md it counts the top-level entries ("- " at the start of a
line) under each `###` heading; nested entries are part of their parent. `[Unreleased]` is not a
release and is skipped. Each version is matched to its `vX.Y.Z` tag, and release-candidate tags are
listed separately. The decks compute every figure they show from this file.
"""
import datetime
import json
import pathlib
import re
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
OUT = HERE / "data" / "releases.json"
KINDS = ["Added", "Changed", "Fixed", "Security", "Breaking Changes"]


def changelog_versions(text):
    versions, current, section = [], None, None
    for line in text.splitlines():
        heading = re.match(r"^## \[(\d+\.\d+\.\d+)\] - (\d{4}-\d{2}-\d{2})\s*$", line)
        if heading:
            current = {"version": heading.group(1), "date": heading.group(2), "note": "",
                       "entries": {kind: 0 for kind in KINDS}}
            versions.append(current)
            section = None
            continue
        if line.startswith("## "):
            current = section = None  # [Unreleased] or the link list
            continue
        if current is None:
            continue
        sub = re.match(r"^### (.+?)\s*$", line)
        if sub:
            section = sub.group(1)
            if section not in KINDS:
                raise SystemExit(f"CHANGELOG.md: unexpected section '{section}' in {current['version']}")
            continue
        if section is None and line.strip() and not current["note"]:
            current["note"] = line.strip()  # the paragraph under the version heading
        elif section and line.startswith("- "):
            current["entries"][section] += 1
    return sorted(versions, key=lambda v: [int(n) for n in v["version"].split(".")])


def git_tags():
    out = subprocess.run(
        ["git", "for-each-ref", "refs/tags",
         "--format=%(refname:short)\t%(taggerdate:iso-strict)\t%(committerdate:iso-strict)"],
        cwd=ROOT, check=True, capture_output=True, text=True).stdout
    tags = {}
    for line in out.splitlines():
        name, tagged, committed = line.split("\t")
        tags[name] = tagged or committed  # lightweight tags have no tagger date
    return tags


def main():
    versions = changelog_versions((ROOT / "CHANGELOG.md").read_text(encoding="utf-8"))
    tags = git_tags()
    releases = []
    for v in versions:
        tag = "v" + v["version"]
        releases.append({"version": v["version"], "date": v["date"],
                         "tag": tag if tag in tags else None, "tagged": tags.get(tag),
                         "note": v["note"], "entries": v["entries"]})
    candidates = sorted(({"tag": name, "tagged": when} for name, when in tags.items() if "-rc" in name),
                        key=lambda c: c["tagged"])
    data = {
        "description": "presentlib releases: top-level CHANGELOG.md entries per section, and git tag times.",
        "source": "CHANGELOG.md and git tags of the presentlib repository",
        "retrieved": datetime.date.today().isoformat(),
        "kinds": KINDS,
        "releases": releases,
        "candidates": candidates,
    }
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(ROOT)} ({len(releases)} versions, {len(candidates)} candidates)")


if __name__ == "__main__":
    main()
