# Launch film soundtrack

The published film, [`../../presentlib-trailer.mp4`](../../presentlib-trailer.mp4), combines PowerPoint for Mac's movie export of [`deck.html`](../../deck.html) with the synthesized soundtrack described below.

[`index.html`](index.html) preserves the alternate cue timeline for [huashu-motion](https://github.com/alchaincyf/huashu-motion). To run it with `om sound`, supply local copies of `vendor/gsap.min.js` and `vendor/om.js` beside the page. The Python rebuild below produces the published mix.

The music and slide-relative SFX are synthesized directly by [`../compose_score.py`](../compose_score.py) (130 BPM, C minor, Apache-2.0), which writes the mastered music-only background track to [`../../audio/soundtrack.mp3`](../../audio/soundtrack.mp3) and the full mixed film soundtrack to `../../local-export/soundtrack.wav`. See [`CREDITS.md`](../../CREDITS.md).

## Timing

The track runs at 130 BPM from its first bar line at 0.482 s, so beat n starts at 0.482 + n × 0.4615 s. In `deck.html`:
- every transition lasts a whole number of eighth notes (462, 692 or 923 ms);
- in-slide delays sit on a sixteenth-note grid (115 ms);
- each `advance-after` puts the next slide change on a chosen beat.

PowerPoint's export runs on a 33 ms frame clock. Each slide lasts its transition and its `advance-after`, each rounded up to whole frames, plus one frame when the next slide has a transition. `../master_audio.py timeline --deck ../../deck.html` prints each slide's start on that model, and it matches the export to the frame. Measured on the export, every slide change lands within 16 ms of its beat. Change a slide's timing and every later slide moves, so recompute the following `advance-after` values against their beats.

## Rebuild it

Synthesize the original 130 BPM C-minor score and all animation-synced SFX in-house:

```sh
python3 ../compose_score.py
```

This writes the mastered music-only track to [`../../audio/soundtrack.mp3`](../../audio/soundtrack.mp3) and the full mixed soundtrack (music + SFX, `-15.5 LUFS`) to `../../local-export/soundtrack.wav`.

Lay the soundtrack directly onto PowerPoint's movie export (`deck.mp4`, dropping any audio stream in it via `-map 0:v:0`). The video's last frame is held so the track's final chord rings out:

```sh
ffmpeg -i deck.mp4 -i ../../local-export/soundtrack.wav -filter_complex \
  "[0:v]tpad=stop_mode=clone:stop_duration=2,fps=60,format=yuv420p[v];[1:a]apad=whole_dur=95.0[a]" \
  -map "[v]" -map "[a]" -c:v libx264 -preset slow -crf 16 -tune animation -g 30 -bf 2 \
  -colorspace bt709 -color_primaries bt709 -color_trc bt709 \
  -c:a aac -b:a 320k -ar 48000 -t 95.0 -movflags +faststart ../../local-export/presentlib-trailer-1080p.mp4
```

To remux updated audio onto an existing 1080p export without re-encoding video:

```sh
ffmpeg -i ../../local-export/presentlib-trailer-1080p.mp4 -i ../../local-export/soundtrack.wav \
  -map 0:v:0 -map 1:a:0 -c:v copy -c:a aac -b:a 320k -ar 48000 -t 95.0 -movflags +faststart out-1080p.mp4
```

The copy in the repository is the same picture scaled to 1280×720 (`-vf scale=1280:720:flags=lanczos -preset slower -crf 28 -g 120`). AAC at 128 kb/s overshoots the peaks, so that copy's audio goes through a 4× oversampled limiter first (`aresample=192000,alimiter=limit=0.74:attack=1:release=50:level=false,aresample=48000`, then `-c:a aac -b:a 128k`).
