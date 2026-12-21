#!/usr/bin/env python3
"""Make media/rebuild-demo.mp4: five edits to one slide, each rebuilt by presentlib.

Standard library plus ffmpeg on PATH. Run after fetch_repo_data.py:

    python3 examples/guide/10-cookbook/conference-talk/tools/make_demo_video.py

1. Writes five versions of a small deck, each one edit further than the last, and builds
   each with `presentlib build --png`, recording the time the CLI reports.
2. Writes a frames deck with one slide per version: the source on the left, with the
   edited lines highlighted, and that version's PNG preview on the right.
3. Builds the frames deck to PNG and joins the frames with ffmpeg into an H.264 MP4 with
   no audio track. The last frame is copied to media/rebuild-demo-poster.png.

Every picture in the video is a presentlib preview. data/demo.json records the steps and
their build times for the talk's demo slide.
"""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
RECIPE = HERE.parent
REPORTED = re.compile(r"\((\d+) slides? in ([\d.]+)ms\)")
HOLD_S, FADE_S, FPS = 2.2, 0.4, 25


def run(cmd: list[str], cwd: Path) -> str:
    proc = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)
    if proc.returncode != 0:
        sys.exit(f"{' '.join(cmd)} failed:\n{proc.stderr or proc.stdout}")
    return proc.stdout + proc.stderr


def steps() -> list[dict]:
    """Five versions of one slide. Each edits the one before; the figures are the changelog
    entries of the four latest releases in data/releases.json."""
    rel = json.loads((RECIPE / "data" / "releases.json").read_text(encoding="utf-8"))["releases"]
    tagged = [r for r in rel if r["version"] != "Unreleased"][:4][::-1]   # four latest, oldest first
    last = tagged[-1]
    e = last["entries"]
    total = sum(e.values())
    cats = ", ".join(r["version"] for r in tagged)
    vals = ", ".join(str(sum(r["entries"].values())) for r in tagged)
    title = f'    <h1>v{last["version"]} shipped {total} changelog entries</h1>'
    stats = [
        '    <row class="stats" gap="16pt">',
        f'      <stat value="{e.get("Added", 0)}" label="added" />',
        f'      <stat value="{e.get("Fixed", 0)}" label="fixed" />',
        f'      <stat value="{e.get("Changed", 0)}" label="changed" />',
        '    </row>',
    ]
    chart = [
        '    <chart kind="column" flex="1" show-values="true"',
        f'           categories="{cats}">',
        f'      <series name="Entries" color="primary" values="{vals}" />',
        '      <legend visible="false" />',
        '    </chart>',
    ]
    palette = '    :root { --primary: #159A91; --surface: #F7F9F8; }'
    cards = '    .stats > column { background: surface; padding: 10pt 24pt; }'

    def deck(body, css=(palette,), size=""):
        return ([f'<deck title="Rebuild demo"{size}>', '  <style>', *css, '  </style>',
                 '  <slide padding="36pt" gap="14pt">'] + body + ['  </slide>', '</deck>'])
    versions = [
        ("Start with a title", deck([title])),
        ("Add three stat cards", deck([title] + stats)),
        ("Add a native chart", deck([title] + stats + chart)),
        ("Give the cards a background in CSS", deck([title] + stats + chart, (palette, cards))),
        ("Change the slide size to 4:3", deck([title] + stats + chart, (palette, cards), ' size="4:3"')),
    ]
    out, prev = [], []
    for i, (change, lines) in enumerate(versions, 1):
        # Highlight the lines that are new or changed since the previous version.
        changed = [n for n, line in enumerate(lines, 1) if line not in prev]
        out.append({"n": i, "change": change, "source": "\n".join(lines), "lines": len(lines), "changed": changed,
                    "size": "4:3" if 'size="4:3"' in lines[0] else "16:9"})
        prev = lines
    return out


def ranges(nums: list[int]) -> str:
    parts, start = [], None
    for i, n in enumerate(nums):
        if start is None:
            start = n
        if i + 1 == len(nums) or nums[i + 1] != n + 1:
            parts.append(str(start) if start == n else f"{start}-{n}")
            start = None
    return ",".join(parts)


def esc(s: str) -> str:
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def frames_deck(items: list[dict]) -> str:
    fonts = "fonts"   # copied next to the frames deck: asset paths must be relative
    slides = []
    for s in items:
        code = "\n".join("      " + line for line in s["source"].split("\n"))
        w = 476 if s["size"] == "16:9" else 357   # every preview is 268pt tall
        log = "".join(f'<li>{"<b>" if t is s else ""}Rebuild {t["n"]}: {esc(t["change"][0].lower() + t["change"][1:])}, '
                      f'{t["ms"]:.0f} ms, {t["objects"]} object{"s" if t["objects"] != 1 else ""}{"</b>" if t is s else ""}</li>' for t in items[:s["n"]])
        term = "\n".join("      " + line for line in s["terminal"].split("\n"))
        slides.append(f'''  <slide>
    <p class="t" x="32pt" y="26pt" width="896pt">{esc(s["change"])}</p>
    <p class="st" x="32pt" y="60pt" width="896pt">Step {s["n"]} of {len(items)}: edit the HTML, run presentlib build, look at the preview.</p>
    <codeblock lang="html" title="step-{s["n"]}.html" line-numbers highlight="{ranges(s["changed"])}" x="32pt" y="92pt" width="404pt" height="282pt">
{code}
    </codeblock>
    <ul class="log" x="32pt" y="388pt" width="404pt">{log}</ul>
    <img src="step-{s["n"]}/slide-1.png" alt="Preview of step {s["n"]}" x="452pt" y="92pt" width="{w}pt" height="268pt" fit="contain" />
    <shape x="452pt" y="92pt" width="{w}pt" height="268pt" bg="transparent" border="0.75pt solid #DCE3E1" decorative />
    <codeblock lang="bash" title="terminal" x="452pt" y="374pt" width="476pt" height="78pt">
{term}
    </codeblock>
    <p class="src" x="32pt" y="508pt" width="896pt">Every frame of this video is a presentlib PNG preview, built by tools/make_demo_video.py.</p>
  </slide>''')
    return f'''<deck title="Rebuild demo frames">
  <style>
    @font-face {{ font-family: "Inter"; src: url("{fonts}/Inter-Regular.ttf"); font-weight: normal; }}
    @font-face {{ font-family: "Inter"; src: url("{fonts}/Inter-Bold.ttf"); font-weight: bold; }}
    @font-face {{ font-family: "Liberation Mono"; src: url("{fonts}/LiberationMono-Regular.ttf"); font-weight: normal; }}
    @font-face {{ font-family: "Liberation Mono"; src: url("{fonts}/LiberationMono-Bold.ttf"); font-weight: bold; }}
    :root {{ --font-body: "Inter"; --font-heading: "Inter"; --font-mono: "Liberation Mono"; --text: #172D38; --muted: #64748B; }}
    slide {{ padding: 0; background: #ffffff; }}
    p, li {{ color: text; }}
    .t {{ font-size: 22pt; font-weight: bold; }}
    .st {{ font-size: 11pt; color: muted; }}
    .log {{ font-size: 10pt; }}
    .src {{ font-size: 8pt; color: muted; }}
    codeblock {{ font-size: 8.5pt; }}
  </style>
{chr(10).join(slides)}
</deck>
'''


def main() -> int:
    root = Path(subprocess.run(["git", "rev-parse", "--show-toplevel"], cwd=RECIPE, capture_output=True, text=True).stdout.strip())
    binary = root / "target" / "release" / "presentlib"
    if not binary.is_file() or not shutil.which("ffmpeg"):
        sys.exit("needs target/release/presentlib and ffmpeg on PATH")
    work = Path(tempfile.mkdtemp(prefix="conference-talk-demo-"))
    try:
        items = steps()
        for s in items:
            n = s["n"]
            (work / f"step-{n}.html").write_text(s["source"] + "\n", encoding="utf-8")
            cmd = ["build", f"step-{n}.html", "--strict", "-o", f"step-{n}.pptx", "--png", f"step-{n}", "--png-scale", "1"]
            out = run([str(binary), *cmd], work)
            m = REPORTED.search(out)
            s["ms"], s["slides"] = float(m.group(2)), int(m.group(1))
            # The terminal panel shows the command and what it printed, minus the scale flag.
            s["terminal"] = "$ presentlib " + " ".join(cmd[:-2]) + "\n" + out.strip()
            with zipfile.ZipFile(work / f"step-{n}.pptx") as z:
                xml = z.read("ppt/slides/slide1.xml").decode("utf-8")
            s["objects"] = len(re.findall(r"<p:(?:sp|pic|cxnSp|graphicFrame)>", xml))
        shutil.copytree(RECIPE / "fonts", work / "fonts")
        frames = work / "frames.html"
        frames.write_text(frames_deck(items), encoding="utf-8")
        run([str(binary), "build", str(frames), "--strict", "-o", str(work / "frames.pptx"),
             "--png", str(work / "frames"), "--png-scale", "1"], root)
        pngs = [work / "frames" / f"slide-{s['n']}.png" for s in items]
        # Hold each frame, then cross-fade into the next one.
        inputs, filters = [], []
        for i, png in enumerate(pngs):
            inputs += ["-loop", "1", "-t", f"{HOLD_S + FADE_S:.2f}", "-i", str(png)]
            filters.append(f"[{i}:v]fps={FPS},format=yuv420p,setsar=1[v{i}]")
        last = "v0"
        for i in range(1, len(pngs)):
            offset = i * HOLD_S
            filters.append(f"[{last}][v{i}]xfade=transition=fade:duration={FADE_S}:offset={offset:.2f}[x{i}]")
            last = f"x{i}"
        media = RECIPE / "media"
        media.mkdir(exist_ok=True)
        mp4 = media / "rebuild-demo.mp4"
        run(["ffmpeg", "-y", "-loglevel", "error", *inputs, "-filter_complex", ";".join(filters), "-map", f"[{last}]",
             "-an", "-c:v", "libx264", "-preset", "slow", "-crf", "28", "-tune", "stillimage", "-pix_fmt", "yuv420p",
             "-movflags", "+faststart", str(mp4)], root)
        shutil.copyfile(pngs[-1], media / "rebuild-demo-poster.png")
        probe = json.loads(run(["ffprobe", "-v", "error", "-show_entries", "format=duration:stream=codec_type,width,height",
                                "-of", "json", str(mp4)], root))
        demo = {
            "source": "tools/make_demo_video.py: presentlib build --png for each step, then a frames deck built the same way, joined with ffmpeg",
            "binary": run([str(binary), "--version"], root).strip(),
            "video": {"file": "media/rebuild-demo.mp4", "poster": "media/rebuild-demo-poster.png",
                      "seconds": round(float(probe["format"]["duration"]), 2), "bytes": mp4.stat().st_size,
                      "width": probe["streams"][0]["width"], "height": probe["streams"][0]["height"],
                      "streams": [s["codec_type"] for s in probe["streams"]], "fps": FPS, "holdSeconds": HOLD_S},
            "steps": [{k: s[k] for k in ("n", "change", "lines", "changed", "ms", "slides", "objects", "terminal")} for s in items],
        }
        (RECIPE / "data" / "demo.json").write_text(json.dumps(demo, indent=1) + "\n", encoding="utf-8")
        print(f"wrote {mp4.relative_to(RECIPE)} ({demo['video']['bytes']} bytes, {demo['video']['seconds']} s)")
    finally:
        shutil.rmtree(work, ignore_errors=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
