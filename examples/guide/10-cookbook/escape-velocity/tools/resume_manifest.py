"""Record the clips an interrupted narrate.py run finished in audio/narration.json.

  python tools/resume_manifest.py <since>

<since> is when the run started, in seconds since the epoch (as `date +%s` prints it). Every
WAV in audio/narration/ written after it gets the entry narrate.py would have recorded, so the
next narrate.py run keeps those clips instead of synthesizing them again. The manifest stays
marked incomplete until narrate.py finishes. Prints how many clips were found, whether they run
without a gap from the first caption, and the next one to make. Needs narrate.py's numpy and scipy.
"""
from __future__ import annotations

import hashlib
import json
import os
import sys
from pathlib import Path

from scipy.io import wavfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import narrate  # noqa: E402

if len(sys.argv) != 2:
    sys.exit(__doc__)
since = float(sys.argv[1])
ROOT = narrate.ROOT
plan = json.loads((ROOT / "data" / "spoken.json").read_text())
ov, archival, takes = plan.get("overrides", {}), plan.get("archival", {}), plan.get("takes", {})
mpath = ROOT / "audio" / "narration.json"
old = json.loads(mpath.read_text()).get("clips", {})
done, order = {}, []
for beat, i, text in narrate.captions():
    key = f"{beat}/{i}"
    order.append(key)
    wav = ROOT / "audio" / "narration" / f"{beat}-{i}.wav"
    if not wav.exists() or os.path.getmtime(wav) <= since:
        continue
    arch = archival.get(key)
    say = arch.get("before", "") if arch else ov.get(key, narrate.spoken(text))
    clip_sha = hashlib.sha256((ROOT / arch["clip"]).read_bytes()).hexdigest()[:16] if arch else None
    take = int(takes.get(key, 0))
    rate, y = wavfile.read(wav)
    e = {"ms": round(len(y) * 1000 / rate), "recipe": narrate.recipe_digest(say, arch, clip_sha, take), "spoken": say}
    if take:
        e["take"] = take
    if arch:
        cr, c = wavfile.read(ROOT / arch["clip"])
        e["archival"] = arch["clip"]
        e["quoteAt"] = e["ms"] - round(len(c) * 1000 / cr)
    done[key] = e
idx = [order.index(k) for k in done]
print(len(done), "finished; contiguous from the start:", idx == list(range(len(done))), "; next:",
      order[len(done)] if len(done) < len(order) else None)
mpath.write_text(json.dumps({"incomplete": True, "clips": {**old, **done}}, indent=1, ensure_ascii=False) + "\n")
