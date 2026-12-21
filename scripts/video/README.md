# Turning a deck into a video

Shared tools for exporting a presentlib deck as a movie with PowerPoint for Mac, checking the speech
in it, and mastering the soundtrack for YouTube. [Chapter 6](../../docs/guide/06-structure-and-presentation.md#turn-a-deck-into-a-video)
explains the approach; two cookbook videos use these tools:

- [Escape Velocity](../../examples/guide/10-cookbook/escape-velocity/tools/README.md), a film whose
  sound is in the deck itself.
- [The annual review](../../examples/guide/10-cookbook/annual-review/video/README.md), a silent
  deck narrated only in its video.

| Tool | What it does |
|---|---|
| `export-movie.sh <deck.pptx> [<out.mp4>]` | Exports with PowerPoint itself, so Morph, effects, timings and sounds render as they play. It refuses to start while PowerPoint has a presentation open, acts only on the presentation it opened, and closes only that one, without saving. |
| `export-movie.applescript`, `close-presentation.applescript` | The two PowerPoint steps `export-movie.sh` runs. |
| `wait-stable.sh <file>` | Waits for a file to stop growing, for an export started by hand. |
| `master.py <video> <soundtrack.wav> <out.mp4> [<small.mp4>]` | Muxes a soundtrack onto the movie at -14 LUFS and under -1 dBTP. The video stream is copied unchanged; only the audio is encoded. |
| `stt.py [--keywords FILE] ...` | Transcribes narration with Whistle, offline, to check that synthesized speech says what the script says. |

## PowerPoint's sandbox

PowerPoint for Mac can only open and write files it has been granted access to. `export-movie.sh`
copies the deck to `$MOVIE_DIR/$MOVIE_NAME.pptx` (by default `/tmp/ev-mp4c/escape-velocity.pptx`)
and exports beside it. The first time, PowerPoint shows a Grant File Access dialog for that path;
grant it once and keep using the same path, or set `MOVIE_DIR` and `MOVIE_NAME` to one you have
granted.

## Limits found while making the cookbook videos

- The movie export fails on a presentation with more than 100 sounds, counting each background
  track as one.
- An MP4 export from PowerPoint for Mac leaves out transition sounds, but keeps animation sounds and
  background music. See [Put the cue back in the MP4](../../docs/transitions.md#put-the-cue-back-in-the-mp4).
- Long exports are slow. `export-movie.sh` gives up after 45 minutes; raise `MOVIE_TIMEOUT` (in
  seconds) for a longer deck.

Requirements: macOS with PowerPoint for Mac, ffmpeg (with the `aac_at` encoder that macOS builds
include), Python 3 with numpy and scipy for `master.py`, and the `needle` package for `stt.py`.
