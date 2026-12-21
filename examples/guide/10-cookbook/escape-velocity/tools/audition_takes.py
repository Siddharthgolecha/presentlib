"""Synthesize alternative takes of chosen lines with narrate.py's own code.

  python tools/audition_takes.py <takes dir> <beat>/<i>[,<beat>/<i>...] <take>[,<take>...]

Writes <takes dir>/<beat>-<i>-t<n>.wav for every line and take number, exactly as narrate.py would
make that line with "takes" set to <n> in data/spoken.json. Take 0 is copied from audio/narration/
when that clip is current. Files already in <takes dir> are kept, so a stopped run resumes. Then
score the takes with takes_pace.py and takes_wer.py, and pick with takes_choose.py. Needs
narrate.py's environment (Chatterbox); keep <takes dir> in $FILM_WORK, outside the repo.
"""
from __future__ import annotations

import json
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import narrate  # noqa: E402

if len(sys.argv) != 4:
    sys.exit(__doc__)
out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
keys = sys.argv[2].split(",")
takes = [int(t) for t in sys.argv[3].split(",")]
plan = json.loads((narrate.ROOT / "data" / "spoken.json").read_text())
ov = plan["overrides"]
caps = {f"{b}/{i}": t for b, i, t in narrate.captions()}
man = json.loads((narrate.ROOT / "audio" / "narration.json").read_text())["clips"]
model = device = None
for key in keys:
    say = ov.get(key, narrate.spoken(caps[key]))
    beat, i = key.rsplit("/", 1)
    for t in takes:
        dst = out / f"{beat}-{i}-t{t}.wav"
        if dst.exists():
            continue
        digest = narrate.recipe_digest(say, None, None, t)
        if t == 0 and man.get(key, {}).get("recipe") == digest:  # the take already in audio/narration
            shutil.copy(narrate.ROOT / "audio" / "narration" / f"{beat}-{i}.wav", dst)
            continue
        if model is None:
            model, device = narrate.load_model(None)
        y, notes = narrate.voice_line(model, device, say, digest)
        narrate.write_wav(dst, y)
        print(f"{key} take {t}: {len(y) / narrate.OUT_RATE:.2f} s {' '.join(notes)}", flush=True)
