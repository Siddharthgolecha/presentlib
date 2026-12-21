# Sound tools

These scripts make every sound in the film. Their output is committed in `audio/`, so you only need them to change the sound. Run them from the film folder (`examples/guide/10-cookbook/escape-velocity/`), in this order, because each step reads the one before it:

```sh
# 1. Narration: needs `pip install chatterbox-tts "setuptools<81" numpy scipy`. The first run downloads about 3 GB of weights.
python tools/narrate.py --dry-run    # check the spoken text first
python tools/narrate.py              # synthesizes only the lines that changed, and lists takes to listen to
python tools/align.py                # when each word is spoken, for reveals pinned to a phrase (same environment)

# 2. The four Apollo 11 clips, cut from NASA's Flight Day 1 and Flight Day 5 recordings (URLs in archival.py).
python tools/archival.py <path to Apollo-11_Day-01-Highlights.mp3> <path to Apollo-11_Day-05-Highlights.mp3>

# 3. Sound effects.
python tools/sfx.py

# 4. One track per act: the score, with the narration and repeated effects mixed in. Needs ffmpeg with libmp3lame.
python tools/score.py

# 5. Check that no sound outlives its slide and the deck stays at 100 sounds or fewer, then build.
python tools/timeline.py
presentlib build deck.html -o deck.pptx
```

| Script | Writes | Notes |
|---|---|---|
| `narrate.py` | `audio/narration/*.wav`, `audio/narration.json` | Chatterbox (Resemble AI) in its built-in voice; the exaggeration, CFG weight and temperature are at the top of the script. Captions become spoken text by rule; `data/spoken.json` overrides the lines the rules can't phrase, and its `takes` re-roll a line that came out wrong. The voice is machine generated, and the credits say so (see `audio/CREDITS.md`). |
| `align.py` | `audio/words.json` | Force-aligns each clip with its spoken text (torchaudio's `WAV2VEC2_ASR_BASE_960H`, about 360 MB on first run) and records when each word starts. A data item pinned with `"at": [i, "phrase"]`, or a script calling `said(beat, i, "phrase")`, reveals as the narrator says that phrase, so re-narrating a line moves its reveals with it. It also lists words it is unsure of, a hint that a take is garbled. |
| `archival.py` | `audio/archival/*.wav` | Run it before `narrate.py` if the clips are missing: four captions use them. If you change a cut, re-measure the countdown digits in `RACE_COUNT` (`chapters/01-race.js`) against the new `a11-countdown.wav`. |
| `sfx.py` | `audio/sfx/*.wav` | Deterministic. `film.js`'s `sfx(name)` attaches one to an animation. |
| `score.py` | `audio/acts/*.mp3` | One track per act, starting at each fade through black: the score, the narration and the effects `film.js` lists in `MIXED_SFX`. The music is ducked under the narration in the file itself, because PowerPoint can't duck it. |
| `timeline.py` | nothing (prints) | PowerPoint's movie clock for the deck: when each slide starts and each sound plays, and whether it plays on its element or in its act's track. It fails above 100 sounds, the most PowerPoint's movie export accepts. `--json` prints the whole timeline. |

**Re-run `align.py` after `narrate.py`, and `score.py` after any change to timing or sounds.** The narration sets each scene's length, so timing changes when you edit a caption, its spoken text, or a scene. The act tracks are written against those times.

One script here is not about sound: `earthset_ground.py` cuts the lunar ground out of `assets/return-earthset.jpg` into `assets/return-earthset-ground.png`, for the parallax push-in on the Earthset scene (needs numpy, scipy and Pillow).

The tools find `presentlib` in this order: the `PRESENTLIB` environment variable, then the repo's `target/debug` build, then `PATH`.

## Checking and mastering the exported movie

The film is exported with PowerPoint for Mac, so Morph, effects, timings and sounds render as PowerPoint plays them. These scripts check the export against the timeline `timeline.py` predicts, then replace PowerPoint's mono, lossy soundtrack with a lossless stereo mix of the same stems for the YouTube master. Run them from the film folder too. What they write that can be made again (the simulated mix, caption strips, the soundtrack) goes in a work folder outside the repo: `$FILM_WORK`, by default `~/Library/Caches/presentlib-ev/film`.

```sh
# 1. Build, then export with PowerPoint (see scripts/video/README.md for its sandbox).
presentlib build deck.html -o deck.pptx
../../../../scripts/video/export-movie.sh deck.pptx <export.mp4>

# 2. Check the export. check_export.py prints, among the rest, each act's offset: where its track plays
#    against the model. Both checks take <act>=<ms> (first slide names). element_sync.py
#    uses 0 ms for offsets you omit.
python tools/check_export.py <export.mp4>
python tools/element_sync.py <export.mp4> cold-open=<ms> title=<ms> ...
python tools/caption_sync.py <vpts.txt> <band.raw> cold-open=<ms> ...    # the ffmpeg lines that make its inputs are in its header

# 3. Mix the soundtrack from the stems and check it against the export, then master.
python tools/score.py --wav <music dir>                                   # keeps each act's stereo music (and rewrites audio/acts/)
python tools/final_mix.py <music dir> <soundtrack.wav> [<offset ms>] [<act>=<offset ms> ...]
python tools/compare_mix.py <soundtrack.wav> <export.mp4>
python ../../../../scripts/video/master.py <export.mp4> <soundtrack.wav> <film.mp4> [<film-small.mp4>]
```

| Script | Writes | Notes |
|---|---|---|
| `scripts/video/export-movie.sh` | the exported MP4 | Drives PowerPoint for Mac. It refuses to start while PowerPoint has a presentation open and closes only the one it opened, without saving. |
| `mix.py` | `<out.wav>` | Simulates PowerPoint's movie soundtrack from the timeline: each act's track, plus the sounds that play on their own elements, at their times and at the gains measured on PowerPoint's exports (effects x0.5, background audio x0.757), cut at the end of its slide. `--report` prints the voice against the score, slide by slide. |
| `check_export.py` | `$FILM_WORK/film-mix.wav` | Runs `mix.py`, then cross-correlates the export's audio with it: the global offset, every narration line, each act's track, the score cues at 5 s and 30 s into each act, and the loudness of the export and of what the simulation doesn't explain. |
| `element_sync.py` | nothing (prints) | Subtracts the act tracks (`audio/acts/*.mp3`, at the offsets you give, with omitted acts at 0 ms) from the export's audio and finds where each effect that plays on its element actually sounded, and how loud. |
| `caption_sync.py` | nothing (prints) | Fits each caption's fade-in in the picture and compares it with when its line is heard, act by act: whether the voice lands on the picture. Its inputs are each frame's time and a strip across the caption line, both cut from the movie with ffmpeg. |
| `final_mix.py` | `<soundtrack.wav>` (stereo, 32-bit float) | Every narration line and effect, and each act's stereo music from `score.py --wav`, at the times and gains the deck plays them with. `<offset ms>` moves it all, `<act>=<offset ms>` one act, to land the sound on the video's frames. |
| `compare_mix.py` | nothing (prints) | Per act, the lag, gain and residual of a mono or stereo WAV mix against a movie's audio: the soundtrack against the export before mastering, or the master after. |
| `scripts/video/master.py` | the finished MP4 | Brings the soundtrack to -14 LUFS under -1 dBTP and muxes it onto the export. The video stream is copied bit for bit. |

`subdeck.py <chapter> <out.pptx> <slide> ... [--nomusic] [--nosfx] [--novoice]` builds a few slides of one chapter as their own deck, for a quick listen or a short test export. `--novoice` rebuilds the included act tracks without narration, keeping the score, ducking and mixed effects. It uses the same Python and ffmpeg dependencies as `score.py`.

## Takes and the narrator's voice

A line that comes out wrong is re-rolled with `takes` in `data/spoken.json` (see `narrate.py`). To choose among several takes instead of trying one at a time, synthesize them side by side in the work folder, score them, and copy the winners into `takes`:

```sh
python tools/audition_takes.py <takes dir> sputnik/2,orb-build/4 0,1,2,3   # <beat>-<i>-t<n>.wav for each line and take
python tools/takes_pace.py <takes dir>                                     # pace.json
python tools/takes_wer.py <takes dir>                                      # wer.json
python tools/takes_choose.py <takes dir>                                   # choice.json, and the table to read
```

| Script | Writes | Notes |
|---|---|---|
| `audition_takes.py` | `<takes dir>/*.wav` | Synthesizes each take with `narrate.py`'s own code, so a chosen take is the clip `narrate.py` will make. Take 0 is copied from `audio/narration/` when it is current. |
| `takes_pace.py` | `<takes dir>/pace.json` | Words a minute, the longest pause between words with no punctuation between them, and the least certain word, from `align.py`'s aligner. |
| `takes_wer.py` | `<takes dir>/wer.json` | What Whistle hears in each take, and its word error rate against the spoken text (numbers left out). |
| `takes_choose.py` | `<takes dir>/choice.json` | Scores each take on the transcript first, then the pace, and keeps take 0 unless another is clearly better. |
| `wer_check.py` | nothing (prints) | Transcribes every clip in `audio/narration/` with Whistle and lists those whose words don't match. `--since <epoch s>` checks only the clips a `narrate.py` run still in progress has written. |
| `pace_report.py` | nothing (prints) | The film's speaking rate and the pauses after full stops and commas, from `audio/words.json`, with the lines that run too fast or too slow or pause in the wrong place. |
| `resume_manifest.py` | `audio/narration.json` | After an interrupted `narrate.py` run: records the clips it wrote after `<since>` (epoch seconds), so the next run keeps them. |
| `pin_survey.py` | nothing (prints) | Lists every reveal pinned to a caption (`"at": [i, ...]`) with the spoken phrase it could follow. |
| `pin_words.py` | `data/*.json` with `--apply` | Re-pins reveals from `"at": [i, ms]` to `"at": [i, "phrase"]` where the item's own number or name is said. A dry run unless `--apply`; `--words` adds when each word is spoken. |

`tools/audition/` records how the narrator's voice was chosen. Four lines of the film, as a JSON object of `"<beat>/<i>": "spoken text"`, were rendered by each candidate voice and setting and then compared by ear and by measurement:

| Script | Writes | Notes |
|---|---|---|
| `audition_chatterbox.py` | `<out dir>/chatterbox-<name>/*.wav` | Chatterbox in its built-in voice or cloned from a reference WAV, at its default settings. |
| `audition_chatterbox_tune.py` | `<out dir>/cb-<label>/*.wav` | A grid of Chatterbox exaggeration and CFG weight, on a fixed seed per line. |
| `audition_kokoro.py` | `<out dir>/kokoro-<voice>/*.wav` | Kokoro-82M voices at a given speed. |
| `audition_build.py` | `<out dir>/<nn>-<label>.wav` | One file per voice: the lines trimmed, matched to -23 LUFS and joined, unlimited, for listening side by side. |
| `audition_pace.py` | nothing (prints) | Words a minute of each voice. |
| `audition_traits.py` | nothing (prints) | Words a minute, median pitch and pitch range of each voice. |
| `audition_wer.py` | nothing (prints) | What Whistle hears from each voice, and its word error rate. |

## Python environments for the movie, take and audition scripts

- numpy and scipy (narrate.py's environment has them): `mix.py`, `check_export.py`, `element_sync.py`, `caption_sync.py`, `final_mix.py`, `compare_mix.py`, `pace_report.py`, `resume_manifest.py`, `pin_survey.py`, `pin_words.py`, `audition_build.py`, `audition_pace.py`. The first six read the deck through `presentlib`, as `timeline.py` does, and `mix.py`, `check_export.py`, `element_sync.py` and `compare_mix.py` decode audio with ffmpeg.
- Python alone: `takes_choose.py`, and `subdeck.py` (with `presentlib` and without `--novoice`).
- The Chatterbox environment `narrate.py` describes, with torch and torchaudio: `audition_takes.py`, `takes_pace.py`, `audition_chatterbox.py`, `audition_chatterbox_tune.py`, and `audition_traits.py` (librosa, which Chatterbox installs).
- An environment with `needle` (Whistle), numpy and scipy, as `scripts/video/stt.py` needs: `wer_check.py`, `takes_wer.py`, `audition_wer.py`. They read the names Whistle should expect from `keywords.txt`.
- `audition_kokoro.py` needs `pip install kokoro soundfile`.
