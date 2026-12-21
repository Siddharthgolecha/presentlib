# Audio credits

The film's sound has four parts, and all of it plays from the deck itself. Each act's track (`acts/`) is that act's background audio: the score, with the narration and the repeated effects mixed in. The other effects are sounds on their elements' animations. PowerPoint's movie export fails above 100 sounds per presentation; the deck has 91.

## Narration (`narration/`)

**The narrator is a machine-generated voice.** Every caption is read by [Chatterbox](https://github.com/resemble-ai/chatterbox) (Resemble AI, MIT licence) in its built-in voice, run locally by `tools/narrate.py`. Chatterbox marks everything it generates with Resemble's inaudible Perth watermark. The closing credits say the voice is synthetic; keep that line if you reuse the clips.

`audio/narration.json` records each clip's length. `film.js` holds every caption until its clip has finished.

## Apollo 11 launch commentary and air-to-ground (`archival/`)

| File | Words | Source |
|---|---|---|
| `a11-countdown.wav` | NASA launch commentator Jack King: "T-minus 15 seconds, guidance is internal. 12, 11, 10, 9, ignition sequence start. 6, 5, 4, 3, 2, 1, zero, all engines running." | NASA, [Apollo 11 Audio Highlights](https://www.nasa.gov/history/apollo-11-audio-highlights/), Flight Day 1 ([MP3](https://www.nasa.gov/wp-content/uploads/2015/03/Apollo-11_Day-01-Highlights.mp3)), 109.70–127.95 s |
| `a11-liftoff.wav` | Jack King: "Liftoff! We have a liftoff, 32 minutes past the hour. Liftoff on Apollo 11!" | The same recording, 128.00–134.55 s |
| `a11-eagle-has-landed.wav` | Neil Armstrong: "Houston, Tranquility Base here. The Eagle has landed." | NASA, Apollo 11 Audio Highlights, Flight Day 5 ([MP3](https://www.nasa.gov/wp-content/uploads/2015/03/Apollo-11_Day-05-Highlights.mp3)), 435.72–438.55 s |
| `a11-one-small-step.wav` | Neil Armstrong: "That's one small step for man, one giant leap for mankind." | The same recording, 742.95–751.55 s |

NASA audio is in the public domain. NASA does not endorse this film. `tools/archival.py` cuts each line from the Flight Day 1 and Flight Day 5 files, band-limits it to 200–3800 Hz, and levels it to sit with the narration. Quindar tones were not added: they keyed the ground's transmissions, and the landing lines are Armstrong's downlink. The launch cuts keep the rocket's noise that the commentary feed carried. The liftoff scene's countdown digits are timed to Jack King's words in `a11-countdown.wav` (`RACE_COUNT` in `chapters/01-race.js`).

## Sound effects (`sfx/`)

All 38 effects are original. `tools/sfx.py` synthesizes them from oscillators, filtered noise and envelopes. No samples are used.

## Score and act tracks (`acts/`)

The score is original. `tools/score.py` synthesizes it from oscillators and noise: pads, strings, bells, plucks, a pulse and a sub, composed against the deck's own timeline (`tools/timeline.py`). It then mixes in each act's narration and repeated effects and writes one MP3 per act.
