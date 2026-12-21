"""PowerPoint's movie clock for the timed deck (the film's frame model), and when each clip starts.

  python video/timing.py

Writes timeline.json (when each slide starts, shows its content and ends in the exported movie) and
starts.json (where each narration clip goes). Run it after make_deck.py."""
import json, subprocess
import paths
import timeline as T
HERE = paths.HERE
ir = json.loads(subprocess.run([paths.presentlib(), "inspect", str(paths.TIMED / "deck.html")],
                               check=True, capture_output=True, text=True).stdout)
slides, _, total = T.timeline(ir)
clips = json.loads((HERE / "clips.json").read_text())
starts = {s["name"]: s["content"] + clips[s["name"]]["lead"] for s in slides if s["name"] in clips}
(HERE / "timeline.json").write_text(json.dumps({"slides": slides, "totalMs": total}, indent=1))
(HERE / "starts.json").write_text(json.dumps(starts, indent=1))
for s in slides:
    c = clips.get(s["name"])
    v = f"voice {starts[s['name']] / 1000:7.2f}-{(starts[s['name']] + c['ms']) / 1000:7.2f}" if c else ""
    print(f"{s['name']:9} start {s['start'] / 1000:7.2f} content {s['content'] / 1000:7.2f} end {s['end'] / 1000:7.2f}  {v}")
print(f"total {total / 1000:.2f} s")
