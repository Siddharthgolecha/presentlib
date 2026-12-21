"""Synthesize each slide's narration with Chatterbox, in the film's voice and settings.

  python video/synth.py [<slide> ...]

Writes clips/<slide>.wav and clips.json. A clip is synthesized again only when its spoken text or
take changes, or when it is named on the command line, so the clips that passed the speech check
stay as they are. takes.json picks a different take for a line that came out wrong.
Needs the chatterbox environment (see ../../escape-velocity/tools/README.md)."""
import hashlib, json, sys
from pathlib import Path
import paths  # noqa: E402
import narrate
from script import SCRIPT, spoken

HERE = paths.HERE
TAKES = json.loads((HERE / "takes.json").read_text()) if (HERE / "takes.json").exists() else {}
out = paths.CLIPS
out.mkdir(exist_ok=True)
man_path = HERE / "clips.json"
man = json.loads(man_path.read_text()) if man_path.exists() else {}
only = sys.argv[1:]
model = device = None
for name, (lead, text) in SCRIPT.items():
    say = spoken(text)
    take = TAKES.get(name, 0)
    digest = narrate.recipe_digest(say, None, None, take)
    wav = out / f"{name}.wav"
    if man.get(name, {}).get("digest") == digest and wav.exists() and name not in only:
        continue
    if model is None:
        model, device = narrate.load_model(None)
    y, notes = narrate.voice_line(model, device, say, digest)
    narrate.write_wav(wav, y)
    ms = round(len(y) * 1000 / narrate.OUT_RATE)
    man[name] = {"digest": digest, "ms": ms, "lead": lead, "spoken": say, "take": take, "notes": notes}
    man_path.write_text(json.dumps(man, indent=1))
    print(f"{name}: {ms / 1000:.1f} s {len(say.split())} words {notes or ''}", flush=True)
print("total", sum(v["ms"] for v in man.values()) / 1000, "s")
