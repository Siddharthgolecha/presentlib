"""Caption fade-in onsets in the exported video against narration onsets in its audio.

  python tools/caption_sync.py <vpts.txt> <band.raw> [<act>=<lag ms> ...]

<vpts.txt> holds each video frame's presentation time in seconds, one per line. <band.raw> holds a
strip across the caption line as 8-bit grey pixels, frame after frame, one frame per line of
<vpts.txt>. Make both from the movie with ffmpeg (the crop is the caption line of a 1920 x 1080
export, scaled down because only its mean brightness counts):

  ffprobe -v error -select_streams v:0 -show_entries frame=pts_time -of default=nw=1:nk=1 <movie.mp4> > vpts.txt
  ffmpeg -v error -i <movie.mp4> -an -fps_mode passthrough -enc_time_base demux \\
      -vf "crop=1680:48:120:1012,scale=336:8,format=gray" -f rawvideo band.raw

PowerPoint's movies have a variable frame rate, so keep every frame as it is (passthrough) and
the two files line up. Keep them out of the repo (in $FILM_WORK, say): the strip is about 100 MB.

Each <act>=<lag ms> is where an act's track plays in the export against the model (first slide
names; check_export.py prints them), so a line's audio onset is its model time plus its act's lag.

Each caption fades in over 320 ms as its line starts (the previous one fades out over the 260 ms
before). A clamp-ramp model is fitted to the band's mean luma, 1 ms grid, giving the onset.
Needs numpy, and presentlib for tools/timeline.py.
"""
from __future__ import annotations

import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import score  # noqa: E402
import timeline  # noqa: E402

if len(sys.argv) < 3:
    sys.exit(__doc__)
pts = np.loadtxt(sys.argv[1])
band = np.fromfile(sys.argv[2], dtype=np.uint8).reshape(len(pts), -1).astype(float)
ink = band.mean(1)
lag = {kv.split("=")[0]: float(kv.split("=")[1]) for kv in sys.argv[3:]}
tl = timeline.build()
act_of = {}
for slides in score.acts(tl):
    for s in slides:
        act_of[s["name"]] = slides[0]["name"]

ramp = lambda u: np.clip(u, 0, 1)  # noqa: E731
rows = []
for x in tl["sounds"]:
    if x["kind"] != "voice":
        continue
    t = x["at"] / 1000
    w = np.where((pts > t - 0.5) & (pts < t + 0.6))[0]
    tt = pts[w]
    best = (np.inf, None, None)
    for on in np.arange(t - 0.3, t + 0.2, 0.001):
        X = np.stack([np.ones_like(tt), ramp((on - 0.02 - tt) / 0.26), ramp((tt - on) / 0.32)], 1)
        coef, *_ = np.linalg.lstsq(X, ink[w], rcond=None)
        r = float(np.sum((X @ coef - ink[w]) ** 2))
        if r < best[0]:
            best = (r, on, coef)
    r, on, coef = best
    snr = coef[2] / (np.sqrt(r / len(w)) + 1e-9)
    act = act_of[x["slide"]]
    audio = t + lag.get(act, 0) / 1000
    rows.append((x["file"].split("/")[-1], act, x["slide"], (on - t) * 1000, (audio - on) * 1000, coef[2], snr))

good = [r for r in rows if r[5] > 0.3 and r[6] > 8]
print(f"{len(rows)} lines, {len(good)} with a clear caption ramp")
for a in dict.fromkeys(r[1] for r in rows):
    g = [r for r in good if r[1] == a]
    if not g:
        print(f"  {a:15s} no clear ramps")
        continue
    v = np.array([r[3] for r in g])
    av = np.array([r[4] for r in g])
    print(f"  {a:15s} {len(g):3d}/{sum(r[1] == a for r in rows):3d}  video onset vs model {np.median(v):+6.1f} ms "
          f"[{v.min():+6.1f}, {v.max():+6.1f}]   audio - video {np.median(av):+6.1f} ms "
          f"[{av.min():+6.1f}, {av.max():+6.1f}]")
av = np.array([r[4] for r in good])
print(f"all: audio - video median {np.median(av):+.1f} ms, IQR {np.percentile(av, 25):+.1f}.."
      f"{np.percentile(av, 75):+.1f}, min {av.min():+.1f}, max {av.max():+.1f}")
for r in sorted(good, key=lambda r: -abs(r[4] - np.median(av)))[:6]:
    print(f"  outlier {r[0]:20s} {r[2]:15s} audio - video {r[4]:+6.1f} ms (ramp {r[5]:.2f}, snr {r[6]:.0f})")
bad = [r for r in rows if r not in good]
print("unclear:", ", ".join(f"{r[0]}({r[5]:.2f},{r[6]:.0f})" for r in bad))
