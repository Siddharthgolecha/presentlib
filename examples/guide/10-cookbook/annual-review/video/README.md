# Narrated video of the annual review

These tools turn the annual review into a narrated YouTube video, with captions for YouTube's CC
button. The deck itself stays silent: the narration exists only in the video. The voice is machine
generated, with the [film's](../../escape-velocity/tools/README.md) narrator and settings.

Kept here, because they took judgement to make:

| File | What it is |
|---|---|
| `script.py` | What the voice says on each slide, as the captions show it, with the delay after each slide's content appears. `tokens()` turns each caption word into the words spoken, and says "dollars" only on a slide's first amount. |
| `clips/*.wav`, `clips.json` | One narration clip per slide, each checked against the script by the speech check below. `trend.wav` is spliced from two takes: the first sentence of take 0 and the rest of take 1. |
| `takes.json` | The take used for lines that came out wrong on the first try. |
| `words.json` | When each word is spoken in each clip, from `align_clips.py`. |
| `timeline.json`, `starts.json` | PowerPoint's movie clock for the timed deck, and where each clip starts, from `timing.py`. |
| `sfx.json` | When each intro, transition and outro effect plays, from `effects.py`. |
| `keywords.txt` | Names and terms passed to the speech check. |

Everything else is regenerated in a work folder outside the repository (see `paths.py`):
`$ANNUAL_REVIEW_WORK`, or `~/Library/Caches/presentlib-ev/annual-review`.

## Making the video

Run from the annual review folder (`examples/guide/10-cookbook/annual-review/`). The scripts that
use numpy, scipy or torch need the chatterbox environment described in the film's tools README;
`make_deck.py`, `timing.py` and `captions.py` need only Python 3.

```sh
# 1. Narration, only for lines whose text or take changed (or the slides you name).
python video/synth.py
python video/align_clips.py

# 2. Speech check: Whistle's transcript against the script, sentence by sentence.
python video/wer.py cut
python ../../../../scripts/video/stt.py --keywords video/keywords.txt --list "$WORK/stt/list.txt" > "$WORK/stt/out.tsv"
python video/wer.py score

# 3. A timed copy of the deck, built, and PowerPoint's movie clock for it.
python video/make_deck.py
presentlib build "$WORK/deck-timed/deck.html" --strict -o "$WORK/deck-timed/deck.pptx"
python video/timing.py

# 4. Export the silent movie with PowerPoint for Mac.
../../../../scripts/video/export-movie.sh "$WORK/deck-timed/deck.pptx" "$WORK/export/annual-review-silent.mp4"

# 5. Effects, the soundtrack, and the master: -14 LUFS, -1 dBTP, the video stream copied.
python video/effects.py
python video/mix.py video/starts.json 417120 "$WORK/export/voice-fx.wav" video/sfx.json
python ../../../../scripts/video/master.py "$WORK/export/annual-review-silent.mp4" "$WORK/export/voice-fx.wav" annual-review.mp4

# 6. Captions to upload to YouTube.
python video/captions.py video/starts.json annual-review.en
```

`$WORK` stands for the work folder. `417120` is `totalMs` in `timeline.json`. Step 6 writes
`annual-review.srt` and `annual-review.vtt`.

**Re-run from step 3 after any change to the deck.** The timed copy patches only `advance-after`
and the closing sign-off's exit, so the slides are always this repository's deck. `make_deck.py`'s
`ANIM_END` table holds when each slide's own animations end; measure it again if a slide's
animations change.

**Check the export, don't trust the model.** PowerPoint's movie clock advances in frames of about
33 ms, and transitions, delays and timers each round up to whole frames. `timing.py` models that
clock, and the exported movie of this version changed slides within 20 ms of it.

## The effects

`effects.py` synthesizes eight effects in code, with no samples: a swell under the opening, a whoosh
and hit into the title, a pull-back to the first page, and at the end a whoosh in, a zoom out, a
dissolve and a closing chord. `mix.py` ducks them 9 dB while the narrator speaks, from 100 ms before
a phrase to 300 ms after it.
