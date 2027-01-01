#!/usr/bin/env python3
"""Rebuild data/*.json for the conference talk from this repository.

Standard library only. Run from anywhere inside the repository:

    python3 examples/guide/10-cookbook/conference-talk/tools/fetch_repo_data.py

It reads the repository and runs these read-only commands:

  cargo metadata --no-deps --format-version 1   the crate graph           -> data/crates.json
  grep-style scans of crates/*/src and tests    lines of code and tests   -> data/crates.json
  target/release/presentlib build / verify      timings, object census,
                                                round-trip signatures     -> data/examples.json
  CHANGELOG.md, git tag and git rev-list        release history           -> data/releases.json
  gh run list / gh run view --json jobs         CI durations (optional)   -> data/ci.json
  presentlib build + inspect on snippet/card.html  the DrawingML excerpt  -> data/drawingml.json

The deck never runs these commands: it reads the committed JSON, so it builds offline.
Pass --skip-ci to leave data/ci.json as it is (no network), and --runs N to change the
number of timed builds per deck (default 5). The script then checks that the two
<codeblock> elements in deck.html still match snippet/card.html and the excerpt.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import platform
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECIPE = HERE.parent
DATA = RECIPE / "data"
REPO_SLUG = "Siddharthgolecha/presentlib"

# The example decks the talk times, counts and round-trips. Paths are relative to the
# repository root. A deck that fails to build is recorded with its error and left out.
DECKS = [
    ("Hello", "examples/hello.html"),
    ("SmartArt gallery", "examples/smartart_gallery.html"),
    ("Layout and styling", "examples/guide/02-layout-and-styling/deck.html"),
    ("Content", "examples/guide/03-content/deck.html"),
    ("Charts and tables", "examples/guide/04-data-visualization/charts-tables.html"),
    ("Structure", "examples/guide/06-structure-and-presentation/deck.html"),
    ("Transit ridership", "examples/guide/10-cookbook/transit-ridership/deck.html"),
    ("Decision brief", "examples/guide/10-cookbook/decision-brief/deck.html"),
    ("Annual review", "examples/guide/10-cookbook/annual-review/deck.html"),
    ("Launch film", "examples/transitions/presentlib-trailer/deck.html"),
    ("Escape Velocity film", "examples/guide/10-cookbook/escape-velocity/deck.html"),
    ("Animation catalog", "examples/animations/catalog.html"),
]


def run(cmd: list[str], cwd: Path, check: bool = True) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, cwd=cwd, check=check, capture_output=True, text=True)


def repo_root() -> Path:
    out = run(["git", "rev-parse", "--show-toplevel"], RECIPE).stdout.strip()
    return Path(out)


def write(name: str, value: object) -> None:
    path = DATA / name
    path.write_text(json.dumps(value, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"wrote {path.relative_to(RECIPE)}")


# ---------------------------------------------------------------------------------------------
# Crates: the graph from cargo metadata, then lines of code and tests counted per crate
# ---------------------------------------------------------------------------------------------
TEST_ATTR = re.compile(r"^\s*#\[(?:tokio::)?test\]", re.M)


def nonblank_lines(path: Path) -> int:
    return sum(1 for line in path.read_text(encoding="utf-8", errors="replace").splitlines() if line.strip())


def scan(dir_: Path) -> dict:
    files = sorted(dir_.rglob("*.rs")) if dir_.is_dir() else []
    text = [f.read_text(encoding="utf-8", errors="replace") for f in files]
    return {
        "files": len(files),
        "lines": sum(nonblank_lines(f) for f in files),
        "tests": sum(len(TEST_ATTR.findall(t)) for t in text),
    }


def crates(root: Path) -> dict:
    try:
        meta = run(["cargo", "metadata", "--no-deps", "--format-version", "1", "--offline"], root).stdout
    except subprocess.CalledProcessError:
        meta = run(["cargo", "metadata", "--no-deps", "--format-version", "1"], root).stdout
    meta = json.loads(meta)
    names = {p["name"] for p in meta["packages"]}
    out = []
    for p in sorted(meta["packages"], key=lambda p: p["name"]):
        crate_dir = Path(p["manifest_path"]).parent
        src, tests = scan(crate_dir / "src"), scan(crate_dir / "tests")
        snapshots = crate_dir / "tests" / "snapshots"
        out.append({
            "name": p["name"],
            "version": p["version"],
            "path": crate_dir.relative_to(root).as_posix(),
            "description": p.get("description") or "",
            "deps": [
                {"name": d["name"], "kind": d["kind"] or "normal", "optional": bool(d.get("optional"))}
                for d in p["dependencies"] if d["name"] in names
            ],
            "srcFiles": src["files"],
            "srcLines": src["lines"],
            "unitTests": src["tests"],
            "testFiles": tests["files"],
            "testLines": tests["lines"],
            "integrationTests": tests["tests"],
            "snapshotFiles": len([f for f in snapshots.iterdir() if f.is_file()]) if snapshots.is_dir() else 0,
        })
    return {
        "source": "cargo metadata --no-deps --format-version 1; non-blank lines and #[test] attributes in crates/*/src and crates/*/tests",
        "lines": "non-blank lines in .rs files, comments included",
        "retrieved": dt.date.today().isoformat(),
        "commit": run(["git", "rev-parse", "--short", "HEAD"], root).stdout.strip(),
        # The counts are of the files on disk. Record how many of them differ from the commit,
        # so the slides can say "working tree" instead of claiming the commit itself.
        "changedFiles": len([line for line in run(["git", "status", "--porcelain", "--", "crates", "Cargo.toml", "Cargo.lock"], root).stdout.splitlines()
                             if line.strip()]),
        "crates": out,
    }


# ---------------------------------------------------------------------------------------------
# Example decks: timed builds, an object census of each .pptx, and verify --native
# ---------------------------------------------------------------------------------------------
REPORTED = re.compile(r"\((\d+) slides? in ([\d.]+)ms\)")
CHART_URIS = {
    "http://schemas.openxmlformats.org/drawingml/2006/chart": "charts",
    "http://schemas.microsoft.com/office/drawing/2014/chartex": "charts",
    "http://schemas.openxmlformats.org/drawingml/2006/table": "tables",
    "http://schemas.openxmlformats.org/drawingml/2006/diagram": "smartart",
}
FALLBACK = re.compile(r"<mc:Fallback>.*?</mc:Fallback>", re.S)
OBJECT = re.compile(r"<p:(sp|pic|cxnSp|graphicFrame)>(.*?)</p:\1>", re.S)


def machine() -> dict:
    info = {"os": platform.platform(), "python": platform.python_version()}
    if sys.platform == "darwin":
        def sysctl(key: str) -> str:
            return run(["sysctl", "-n", key], Path.cwd(), check=False).stdout.strip()
        info.update({"model": sysctl("hw.model"), "cpu": sysctl("machdep.cpu.brand_string"),
                     "cores": int(sysctl("hw.ncpu") or 0), "memoryGB": round(int(sysctl("hw.memsize") or 0) / 2**30),
                     "macos": run(["sw_vers", "-productVersion"], Path.cwd(), check=False).stdout.strip()})
    else:
        info.update({"cpu": platform.processor(), "cores": os.cpu_count()})
    return info


def census(pptx: Path) -> dict:
    counts = dict.fromkeys(["text", "shapes", "connectors", "charts", "tables", "smartart", "svg", "raster", "media", "groups"], 0)
    with zipfile.ZipFile(pptx) as z:
        slides = [n for n in z.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)]
        for name in slides:
            xml = FALLBACK.sub("", z.read(name).decode("utf-8"))
            counts["groups"] += xml.count("<p:grpSp>")
            for kind, body in OBJECT.findall(xml):
                if kind == "sp":
                    counts["text" if "<a:t>" in body or re.search(r"<a:t\s", body) else "shapes"] += 1
                elif kind == "cxnSp":
                    counts["connectors"] += 1
                elif kind == "pic":
                    if "<a:videoFile" in body or "<a:audioFile" in body or "<p14:media" in body:
                        counts["media"] += 1
                    elif "svgBlip" in body:
                        counts["svg"] += 1
                    else:
                        counts["raster"] += 1
                else:
                    uri = re.search(r'<a:graphicData uri="([^"]+)"', body)
                    counts[CHART_URIS.get(uri.group(1) if uri else "", "shapes")] += 1
    counts["slides"] = len(slides)
    return counts


def roundtrip(binary: Path, deck: Path, root: Path, scratch: Path) -> dict:
    out = scratch / ("verify-" + deck.stem)
    proc = run([str(binary), "verify", "--native", "--json", str(deck), "-o", str(out)], root, check=False)
    try:
        report = json.loads(proc.stdout)
    except json.JSONDecodeError:
        return {"error": (proc.stderr or proc.stdout).strip()[-300:]}
    emitted = sum(report.get("emitted", {}).values())
    lost = sum(report.get("lost", {}).values())
    trans = report.get("transitions", [])
    anims = report.get("animations", [])
    return {
        "signatures": emitted, "lost": lost, "lostByKind": dict(sorted(report.get("lost", {}).items())),
        "transitions": len(trans), "transitionsKept": sum(1 for t in trans if t.get("preserved")),
        "animatedSlides": len(anims), "animatedSlidesKept": sum(1 for a in anims if a.get("preserved")),
        "rebuildError": report.get("rebuild_error"),
    }


def examples(root: Path, binary: Path, runs: int) -> dict:
    version = run([str(binary), "--version"], root).stdout.strip()
    scratch = Path(tempfile.mkdtemp(prefix="conference-talk-"))
    decks = []
    # Sample the one-minute load average once per second while the decks build, so the data
    # says how busy the machine was. os.getloadavg is not available on Windows.
    loads, done = [], threading.Event()
    def sample() -> None:
        while not done.is_set():
            try:
                loads.append(round(os.getloadavg()[0], 2))
            except (AttributeError, OSError):
                return
            done.wait(1)
    sampler = threading.Thread(target=sample, daemon=True)
    sampler.start()
    try:
        for label, rel in DECKS:
            deck = root / rel
            out = scratch / (deck.parent.name + "-" + deck.stem + ".pptx")
            entry = {"label": label, "path": rel}
            if not deck.is_file():
                entry["error"] = "missing"
                decks.append(entry)
                continue
            # One warm-up build fills the file cache, then `runs` timed builds.
            warm = run([str(binary), "build", str(deck), "-o", str(out)], root, check=False)
            if warm.returncode != 0:
                entry["error"] = (warm.stderr or warm.stdout).strip().splitlines()[-1][:300]
                decks.append(entry)
                print(f"  {label}: build failed, left out")
                continue
            wall, reported = [], []
            for _ in range(runs):
                t0 = time.perf_counter()
                proc = run([str(binary), "build", str(deck), "-o", str(out)], root)
                wall.append(round((time.perf_counter() - t0) * 1000, 1))
                m = REPORTED.search(proc.stdout + proc.stderr)
                reported.append(float(m.group(2)) if m else None)
            entry.update({"wallMs": wall, "reportedMs": reported, "bytes": out.stat().st_size,
                          "objects": census(out), "roundTrip": roundtrip(binary, deck, root, scratch)})
            decks.append(entry)
            print(f"  {label}: median {statistics.median(wall):.0f} ms over {runs} runs")
    finally:
        done.set()
        sampler.join()
        shutil.rmtree(scratch, ignore_errors=True)
    load = {"min": min(loads), "max": max(loads), "samples": len(loads)} if loads else None
    return {
        "source": f"{binary.relative_to(root).as_posix()} build <deck> -o <file>.pptx, {runs} timed runs after one warm-up; "
                  "object counts from the slide XML of the last build; presentlib verify --native --json",
        "retrieved": dt.date.today().isoformat(),
        "binary": version,
        "machine": machine(),
        "runs": runs,
        "oneMinuteLoad": load,
        "decks": decks,
    }


# ---------------------------------------------------------------------------------------------
# Releases: CHANGELOG.md sections and bullets, git tags and commits between them
# ---------------------------------------------------------------------------------------------
def releases(root: Path) -> dict:
    text = (root / "CHANGELOG.md").read_text(encoding="utf-8")
    out, current, section = [], None, None
    for line in text.splitlines():
        m = re.match(r"^## \[([^\]]+)\](?: - (\d{4}-\d{2}-\d{2}))?", line)
        if m:
            current = {"version": m.group(1), "date": m.group(2), "entries": {}}
            out.append(current)
            section = None
            continue
        m = re.match(r"^### (.+)", line)
        if m and current:
            section = m.group(1).strip()
            current["entries"].setdefault(section, 0)
            continue
        if current and section and re.match(r"^- ", line):
            current["entries"][section] += 1
    tags = {}
    for line in run(["git", "for-each-ref", "refs/tags", "--format=%(refname:short) %(creatordate:short)"], root).stdout.splitlines():
        name, date = line.split()
        tags[name] = date
    days = run(["git", "log", "--format=%cs"], root).stdout.split()
    first = min(days)
    by_day = {d: days.count(d) for d in sorted(set(days))}
    previous = run(["git", "rev-list", "--max-parents=0", "HEAD"], root).stdout.split()[0]
    for rel in reversed(out):
        tag = "v" + rel["version"]
        rel["tag"] = tag if tag in tags else None
        rel["tagDate"] = tags.get(tag)
        if rel["tag"]:
            rel["commits"] = int(run(["git", "rev-list", "--count", f"{previous}..{tag}"], root).stdout)
            previous = tag
        elif rel["version"] == "Unreleased":
            rel["commits"] = int(run(["git", "rev-list", "--count", f"{previous}..HEAD"], root).stdout)
    return {
        "source": "CHANGELOG.md (## [version] - date, ### section, top-level bullets); git for-each-ref refs/tags; git rev-list --count",
        "firstCommit": first,
        "commitsByDay": by_day,
        "totalCommits": int(run(["git", "rev-list", "--count", "HEAD"], root).stdout),
        "releases": out,
    }


# ---------------------------------------------------------------------------------------------
# CI: GitHub Actions runs of ci.yml, and the steps of the latest successful run on main
# ---------------------------------------------------------------------------------------------
def seconds(a: str | None, b: str | None) -> float | None:
    if not a or not b or a.startswith("0001"):
        return None
    f = lambda s: dt.datetime.fromisoformat(s.replace("Z", "+00:00"))
    return (f(b) - f(a)).total_seconds()


def ci(root: Path) -> dict:
    fields = "databaseId,conclusion,createdAt,startedAt,updatedAt,headBranch,event"
    runs = json.loads(run(["gh", "run", "list", "-R", REPO_SLUG, "--workflow", "ci.yml", "--limit", "200", "--json", fields], root).stdout)
    out = [{"id": r["databaseId"], "date": r["createdAt"][:10], "created": r["createdAt"], "branch": r["headBranch"],
            "event": r["event"], "conclusion": r["conclusion"], "seconds": seconds(r["startedAt"], r["updatedAt"])}
           for r in sorted(runs, key=lambda r: r["createdAt"])]
    latest = next((r for r in reversed(out) if r["conclusion"] == "success" and r["branch"] == "main"), None)
    steps = []
    if latest:
        jobs = json.loads(run(["gh", "run", "view", str(latest["id"]), "-R", REPO_SLUG, "--json", "jobs"], root).stdout)["jobs"]
        for job in jobs:
            for s in job.get("steps", []):
                steps.append({"job": job["name"], "name": s["name"], "seconds": seconds(s.get("startedAt"), s.get("completedAt"))})
    return {
        "source": f"gh run list -R {REPO_SLUG} --workflow ci.yml --json {fields}; gh run view <id> --json jobs",
        "retrieved": dt.date.today().isoformat(),
        "runs": out,
        "latestMain": latest,
        "steps": steps,
    }


# ---------------------------------------------------------------------------------------------
# DrawingML: build snippet/card.html and cut an excerpt of the slide XML the CLI writes
# ---------------------------------------------------------------------------------------------
TOKEN = re.compile(r"<[^>]+>|[^<]+")
WIDTH = 72   # an element whose markup fits in this many columns stays on one line


def parse_xml(xml: str) -> dict:
    root = {"open": "", "close": "", "children": []}
    stack = [root]
    for tok in TOKEN.findall(xml):
        if tok.startswith("<?"):
            continue
        if tok.startswith("</"):
            stack.pop()["close"] = tok
        elif tok.startswith("<") and tok.endswith("/>"):
            stack[-1]["children"].append({"open": tok, "close": "", "children": []})
        elif tok.startswith("<"):
            node = {"open": tok, "close": "", "children": []}
            stack[-1]["children"].append(node)
            stack.append(node)
        elif tok.strip():
            stack[-1]["children"].append({"text": tok})
    return root


def flat(node: dict) -> str:
    if "text" in node:
        return node["text"]
    return node["open"] + "".join(flat(c) for c in node["children"]) + node["close"]


def tag(node: dict) -> str:
    return re.match(r"</?([\w:]+)", node.get("open", "")).group(1) if node.get("open") else ""


def pretty(node: dict, depth: int, skip: set[str]) -> list[str]:
    pad = "  " * depth
    line = pad + flat(node)
    if len(line) <= WIDTH or all("text" in c for c in node["children"]):
        return [line]
    lines = [pad + node["open"]]
    elided = False
    for child in node["children"]:
        if tag(child) in skip:
            if not elided:
                lines.append(pad + "  <!-- … -->")
            elided = True
            continue
        elided = False
        lines += pretty(child, depth + 1, skip)
    return lines + [pad + node["close"]]


def find(node: dict, pred) -> dict | None:
    if pred(node):
        return node
    for c in node.get("children", []):
        hit = find(c, pred)
        if hit:
            return hit
    return None


EMU = re.compile(r'<a:(off|ext) (?:x|cx)="(\d+)" (?:y|cy)="(\d+)"/>')


def drawingml(root: Path, binary: Path) -> dict:
    snippet = RECIPE / "snippet" / "card.html"
    scratch = Path(tempfile.mkdtemp(prefix="conference-talk-snippet-"))
    try:
        pptx = scratch / "card.pptx"
        run([str(binary), "build", str(snippet), "--strict", "-o", str(pptx)], root)
        with zipfile.ZipFile(pptx) as z:
            xml = z.read("ppt/slides/slide1.xml").decode("utf-8")
        layout = json.loads(run([str(binary), "inspect", "--layout", str(snippet)], root).stdout)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
    tree = parse_xml(xml)
    shapes = [c for c in find(tree, lambda n: tag(n) == "p:spTree")["children"] if tag(c) == "p:sp"]
    box, h2 = shapes[0], shapes[1]
    # The excerpt keeps the card's shape in full, then the heading's first text run. The
    # parts it leaves out are marked <!-- … -->; nothing else is changed.
    run_el = find(h2, lambda n: tag(n) == "a:r")
    lines = pretty(box, 0, set()) + ["<!-- … -->"] + pretty(run_el, 0, {"a:ea", "a:cs"})
    values = {}
    for name, node in (("box", box), ("h2", h2)):
        frame = {k: (int(x), int(y)) for k, x, y in EMU.findall(flat(node))}
        values[name] = {"off": frame["off"], "ext": frame["ext"]}
    m = re.search(r'fmla="val (\d+)"', flat(box))
    values["box"]["adj"] = int(m.group(1))
    values["box"]["fill"] = re.search(r'<a:srgbClr val="(\w+)"', flat(box)).group(1)
    run_props = re.search(r'<a:rPr ([^>]+)>', flat(h2)).group(1)
    values["h2"]["sz"] = int(re.search(r'sz="(\d+)"', run_props).group(1))
    values["h2"]["bold"] = 'b="1"' in run_props
    values["h2"]["typeface"] = re.search(r'<a:latin typeface="([^"]+)"', flat(h2)).group(1)
    values["h2"]["text"] = re.search(r"<a:t>([^<]*)</a:t>", flat(h2)).group(1)
    # Layout boxes from `presentlib inspect --layout`, in points, for the deck to reconcile.
    boxes = []

    def walk(n: dict) -> None:
        boxes.append({"tag": n["node"]["tag"], "rect": n["rect"], "fontSize": n.get("effective_font_size")})
        for c in n.get("children", []):
            walk(c)
    walk(layout["slides"][0]["root"])
    return {
        "source": "presentlib build snippet/card.html; ppt/slides/slide1.xml; presentlib inspect --layout snippet/card.html",
        "html": snippet.read_text(encoding="utf-8").rstrip("\n"),
        "excerpt": "\n".join(lines),
        "excerptLines": len(lines),
        "xmlBytes": len(xml.encode("utf-8")),
        "shapes": len(shapes),
        "values": values,
        "layout": boxes,
    }


# ---------------------------------------------------------------------------------------------
# Check that deck.html shows the real input and the real excerpt
# ---------------------------------------------------------------------------------------------
def dedent(text: str) -> str:
    lines = text.replace("\r\n", "\n").split("\n")
    while lines and not lines[0].strip():
        lines.pop(0)
    while lines and not lines[-1].strip():
        lines.pop()
    indent = min((len(l) - len(l.lstrip(" ")) for l in lines if l.strip()), default=0)
    return "\n".join(l[indent:] if l.strip() else "" for l in lines)


def check_deck(dml: dict) -> list[str]:
    deck = (RECIPE / "deck.html").read_text(encoding="utf-8")
    problems = []
    for title, want in (("snippet/card.html", dml["html"]), ("ppt/slides/slide1.xml", dml["excerpt"])):
        blocks = re.findall(r'<codeblock[^>]*title="' + re.escape(title) + r'"[^>]*>(.*?)</codeblock>', deck, re.S)
        if not blocks:
            problems.append(f"deck.html has no <codeblock title=\"{title}\">")
        for b in blocks:
            got = dedent(b).replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">")
            if got != want:
                problems.append(f"the <codeblock title=\"{title}\"> in deck.html differs from the build output:\n{want}")
    return problems


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--runs", type=int, default=5, help="timed builds per deck (default 5)")
    ap.add_argument("--binary", default="target/release/presentlib", help="presentlib binary, relative to the repository root")
    ap.add_argument("--skip-ci", action="store_true", help="keep data/ci.json; do not call gh")
    ap.add_argument("--only", choices=["crates", "examples", "releases", "ci", "drawingml"], action="append")
    args = ap.parse_args()
    root = repo_root()
    binary = (root / args.binary).resolve()
    if not binary.is_file():
        sys.exit(f"{binary} not found: build it with cargo build --release -p presentlib-cli")
    DATA.mkdir(exist_ok=True)
    want = set(args.only or ["crates", "examples", "releases", "ci", "drawingml"])
    if "crates" in want:
        write("crates.json", crates(root))
    if "releases" in want:
        write("releases.json", releases(root))
    if "ci" in want and not args.skip_ci:
        write("ci.json", ci(root))
    if "drawingml" in want:
        write("drawingml.json", drawingml(root, binary))
    if "examples" in want:
        write("examples.json", examples(root, binary, args.runs))
    problems = check_deck(json.loads((DATA / "drawingml.json").read_text(encoding="utf-8")))
    for p in problems:
        print("error: " + p, file=sys.stderr)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
