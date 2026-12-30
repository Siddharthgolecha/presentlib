#!/usr/bin/env bash
# Check the presentlib-deck agent skill.
#
#   scripts/check-skill.sh
#
# The skill holds craft and sends agents to the documentation for facts, so its pointers must not rot.
# This checks, in plugins/presentlib/skills/presentlib-deck (SKILL.md and references/*.md):
#
#   1. Links. Every relative link resolves to a file, and every link to this repository on GitHub
#      (https://github.com/Siddharthgolecha/presentlib/blob/main/...) resolves to a local file. An
#      #anchor on a Markdown target must match one of its headings. Only direct links are checked;
#      linked pages are not crawled.
#   2. Snippets. Each fenced html block that is a whole deck, or starts with <slide>, passes
#      `lint --strict --fail-on-unsupported` (a <slide> is wrapped in a minimal <deck>). Other blocks are
#      fragments and are skipped. A block can opt out with <!-- skill-check: skip (reason) --> inside it.
#   3. Commands. Each `presentlib <command>` in the skill's code (fenced sh blocks and inline code
#      spans), including `presentlib template <subcommand>`, is a real command, and each --flag it uses
#      appears in that command's --help.
#   4. Version. plugins/presentlib/.claude-plugin/plugin.json has the workspace version from Cargo.toml,
#      so a release cannot ship a stale plugin version.
#   5. Targeted revision. The skill tells agents to decompile a .pptx in exact mode for a targeted
#      edit and to check the edit against an unedited baseline. scripts/fixtures/skill-revision/deck.html
#      is built, decompiled with --exact and rebuilt unedited: the conversion loss must be no worse
#      than baseline.json, and every slide's entrance effects must survive. Then one sentence on slide 2
#      is edited and rebuilt: the edit must land, and the other slides, slide 2's geometry and
#      animation, and every theme, master and layout part must be identical to the unedited rebuild.
#
# Set SKILL_DIR to check another copy of the skill. Needs the presentlib binary (PRESENTLIB, otherwise
# target/debug, target/release or PATH) and python3.
set -euo pipefail

root=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$root"

if [[ -n "${PRESENTLIB:-}" ]]; then
  bin=$PRESENTLIB
elif [[ -x target/debug/presentlib ]]; then
  bin=$root/target/debug/presentlib
elif [[ -x target/release/presentlib ]]; then
  bin=$root/target/release/presentlib
else
  bin=$(command -v presentlib) || { echo "presentlib not found: build it or set PRESENTLIB" >&2; exit 2; }
fi

skill=${SKILL_DIR:-plugins/presentlib/skills/presentlib-deck}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

python3 -I - "$root" "$skill" "$bin" "$work" <<'PY'
import json, pathlib, re, subprocess, sys, tomllib

root, skill, binary, work = (pathlib.Path(a) for a in sys.argv[1:5])
skill = skill if skill.is_absolute() else root / skill
repo_url = re.compile(r"^https://github\.com/Siddharthgolecha/presentlib/(?:blob|tree)/main/([^#?]*)(?:#(.*))?$")
failures = []

def fail(where, message):
    failures.append(f"{where}: {message}")

def slug(heading):
    text = re.sub(r"`|\*\*|\*|_(?=\w)|(?<=\w)_", "", heading.strip()).lower()
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    return re.sub(r"[^\w\- ]", "", text).replace(" ", "-")

anchors_cache = {}
def anchors(path):
    if path not in anchors_cache:
        seen, found, fenced = {}, set(), False
        for line in path.read_text(encoding="utf-8").splitlines():
            if line.lstrip().startswith("```"):
                fenced = not fenced
                continue
            m = None if fenced else re.match(r"^#{1,6}\s+(.*?)\s*#*\s*$", line)
            if m:
                base = slug(m.group(1))
                n = seen.get(base, 0)
                seen[base] = n + 1
                found.add(base if n == 0 else f"{base}-{n}")
        anchors_cache[path] = found
    return anchors_cache[path]

def check_target(where, target, anchor):
    if not target.exists():
        fail(where, f"link target {target.relative_to(root) if target.is_relative_to(root) else target} does not exist")
        return
    if anchor and target.suffix == ".md" and anchor not in anchors(target):
        fail(where, f"no heading #{anchor} in {target.relative_to(root) if target.is_relative_to(root) else target}")

files = [skill / "SKILL.md"] + sorted((skill / "references").glob("*.md"))
fence = re.compile(r"^[ \t]*```(\w*)[ \t]*$(.*?)^[ \t]*```[ \t]*$", re.M | re.S)
link = re.compile(r"(?<!!)\[[^\]]*\]\(([^)\s]+)\)")

snippets, commands = [], []
for md in files:
    text = md.read_text(encoding="utf-8")
    name = md.relative_to(skill)
    prose = fence.sub(lambda m: "\n" * m.group(0).count("\n"), text)
    for lineno, line in enumerate(prose.splitlines(), 1):
        where = f"{name}:{lineno}"
        for url in link.findall(line):
            if url.startswith(("http://", "https://")):
                m = repo_url.match(url)
                if m:
                    check_target(where, root / m.group(1), m.group(2))
                continue
            if url.startswith("mailto:"):
                continue
            path, _, anchor = url.partition("#")
            check_target(where, (md.parent / path).resolve() if path else md, anchor)
        for span in re.findall(r"`([^`]+)`", line):
            if span.startswith("presentlib "):
                commands.append((where, span))
    for m in fence.finditer(text):
        lang, body = m.group(1), m.group(2)
        lineno = text[: m.start()].count("\n") + 1
        where = f"{name}:{lineno}"
        if lang == "html":
            snippets.append((where, body))
        elif lang in ("sh", "bash", "shell", "console"):
            for line in body.splitlines():
                line = line.split("#", 1)[0].strip()
                if line.startswith("presentlib "):
                    commands.append((where, line))

# 2. Snippets.
for i, (where, body) in enumerate(snippets):
    if "skill-check: skip" in body:
        continue
    stripped = re.sub(r"<!--.*?-->", "", body, flags=re.S).strip()
    if "<deck" in stripped:
        deck = body
    elif stripped.startswith("<slide"):
        deck = f'<deck title="skill snippet" size="16:9">\n{body}\n</deck>\n'
    else:
        continue
    path = work / f"snippet-{i}.html"
    path.write_text(deck, encoding="utf-8")
    run = subprocess.run([str(binary), "lint", str(path), "--strict", "--fail-on-unsupported"],
                         capture_output=True, text=True)
    if run.returncode != 0:
        fail(where, "html snippet fails lint --strict --fail-on-unsupported:\n    "
             + "\n    ".join((run.stdout + run.stderr).strip().splitlines()))

# 3. Commands.
help_cache = {}
def help_text(words):
    key = tuple(words)
    if key not in help_cache:
        run = subprocess.run([str(binary), *words, "--help"], capture_output=True, text=True)
        help_cache[key] = run.stdout + run.stderr if run.returncode == 0 else None
    return help_cache[key]

top = help_text([])
for where, line in commands:
    words = line.split()[1:]
    if not words or words[0].startswith("<"):
        continue
    if words[0].startswith("-"):
        flags = [w.split("=")[0] for w in words if w.startswith("--")]
        for flag in flags:
            if flag != "--help" and flag not in (top or ""):
                fail(where, f"`presentlib {flag}` is not in presentlib --help")
        continue
    cmd = [words[0]]
    rest = words[1:]
    if words[0] == "template" and rest and not rest[0].startswith(("-", "<")):
        cmd.append(rest[0])
        rest = rest[1:]
    text = help_text(cmd)
    if text is None:
        fail(where, f"`presentlib {' '.join(cmd)}` is not a presentlib command")
        continue
    for w in rest:
        flag = w.split("=")[0]
        if flag.startswith("--") and flag != "--help" and not re.search(re.escape(flag) + r"(?![\w-])", text):
            fail(where, f"`{flag}` is not in presentlib {' '.join(cmd)} --help")

# 4. Version.
cargo = tomllib.loads((root / "Cargo.toml").read_text(encoding="utf-8"))
workspace_version = cargo["workspace"]["package"]["version"]
plugin = json.loads((root / "plugins/presentlib/.claude-plugin/plugin.json").read_text(encoding="utf-8"))
if plugin.get("version") != workspace_version:
    fail("plugins/presentlib/.claude-plugin/plugin.json",
         f"version {plugin.get('version')} does not match the workspace version {workspace_version}")

# 5. Targeted revision.
fixture = root / "scripts/fixtures/skill-revision"
baseline = json.loads((fixture / "baseline.json").read_text(encoding="utf-8"))
rev = work / "revision"
rev.mkdir()
def presentlib(*args):
    run = subprocess.run([str(binary), *map(str, args)], capture_output=True, text=True)
    if run.returncode != 0:
        fail("revision fixture", f"presentlib {' '.join(map(str, args))} failed:\n    "
             + "\n    ".join((run.stdout + run.stderr).strip().splitlines()))
    return run.returncode == 0
import zipfile
if (presentlib("build", fixture / "deck.html", "--strict", "-o", rev / "original.pptx")
        and presentlib("decompile", rev / "original.pptx", "-o", rev / "work", "--exact",
                       "--verify-roundtrip", "--report", rev / "report.json")):
    trip = json.loads((rev / "report.json").read_text(encoding="utf-8"))["roundtrip"]
    if trip["recompiled_slides"] != baseline["slides"]:
        fail("revision fixture (a)", f"{trip['recompiled_slides']} slides after the round trip, expected {baseline['slides']}")
    if trip["overall_text_retention_pct"] < baseline["min_text_retention_pct"]:
        fail("revision fixture (a)", f"text retention {trip['overall_text_retention_pct']} % is below the baseline {baseline['min_text_retention_pct']} %")
    drift = max(s["max_pos_drift_pt"] for s in trip["per_slide"])
    if drift > baseline["max_pos_drift_pt"]:
        fail("revision fixture (a)", f"position drift of up to {drift:.1f} pt is above the baseline {baseline['max_pos_drift_pt']} pt")
    deck = rev / "work" / "deck.html"
    source = deck.read_text(encoding="utf-8")
    old, new = "Returns are 3", "Returns are 2.9"
    if source.count(old) != 1:
        fail("revision fixture (b)", f"expected one {old!r} in the decompiled deck, found {source.count(old)}")
    elif presentlib("build", deck, "-o", rev / "unedited.pptx"):
        deck.write_text(source.replace(old, new), encoding="utf-8")
        effects = lambda xml: re.findall(r'presetClass="entr"[^>]*nodeType="\w+"', xml)
        with zipfile.ZipFile(rev / "original.pptx") as o, zipfile.ZipFile(rev / "unedited.pptx") as u:
            for name in sorted(n for n in o.namelist() if re.fullmatch(r"ppt/slides/slide\d+\.xml", n)):
                if effects(o.read(name).decode("utf-8")) != effects(u.read(name).decode("utf-8")):
                    fail("revision fixture (a)", f"the round trip changed the entrance effects on {name}")
        if presentlib("build", deck, "-o", rev / "edited.pptx"):
            with zipfile.ZipFile(rev / "unedited.pptx") as a, zipfile.ZipFile(rev / "edited.pptx") as b:
                if sorted(a.namelist()) != sorted(b.namelist()):
                    fail("revision fixture (b)", "the edit added or removed package parts")
                edited = b.read("ppt/slides/slide2.xml").decode("utf-8")
                if new not in edited or old + "\u00a0" in edited or old + " " in edited:
                    fail("revision fixture (b)", "the edit did not land on slide 2")
                timing = lambda xml: re.search(r"<p:timing>.*</p:timing>", xml, re.S)
                before = a.read("ppt/slides/slide2.xml").decode("utf-8")
                if not timing(before) or not effects(before):
                    fail("revision fixture (b)", "slide 2 has no animation to preserve in the unedited rebuild")
                elif not timing(edited) or timing(before).group(0) != timing(edited).group(0):
                    fail("revision fixture (b)", "the edit changed slide 2's animation")
                geometry = lambda xml: re.findall(r"<a:off [^>]*/><a:ext [^>]*/>", xml)
                if geometry(before) != geometry(edited):
                    fail("revision fixture (b)", "the edit moved or resized objects on slide 2")
                for name in a.namelist():
                    if name == "ppt/slides/slide2.xml" or not name.startswith(("ppt/slides/", "ppt/theme/", "ppt/slideMasters/", "ppt/slideLayouts/")):
                        continue
                    if a.read(name) != b.read(name):
                        fail("revision fixture (b)", f"the edit changed {name}, outside its scope")

checked = sum(1 for _ in files)
if failures:
    print(f"check-skill: {len(failures)} problem(s) in {skill.relative_to(root) if skill.is_relative_to(root) else skill}:")
    for f in failures:
        print("  " + f)
    sys.exit(1)
print(f"check-skill: {checked} files, {len(snippets)} html blocks, {len(commands)} commands, revision fixture: ok")
PY
