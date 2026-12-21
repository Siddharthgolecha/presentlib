"""Cut the Apollo 11 lines the film quotes from NASA's own recordings.

Source: NASA, "Apollo 11 Audio Highlights" (public domain, NASA Johnson Space Center):
https://www.nasa.gov/history/apollo-11-audio-highlights/
  Flight Day 1, the launch commentary by NASA's Jack King:
  https://www.nasa.gov/wp-content/uploads/2015/03/Apollo-11_Day-01-Highlights.mp3
  Flight Day 5, the landing and the first step:
  https://www.nasa.gov/wp-content/uploads/2015/03/Apollo-11_Day-05-Highlights.mp3

  python tools/archival.py <Apollo-11_Day-01-Highlights.mp3> <Apollo-11_Day-05-Highlights.mp3>

Each file is recognised by its name. Writes audio/archival/*.wav (22.05 kHz mono PCM16). The
recording is left as it sounds: a band-pass to the radio's own range and one loudness gain, no
noise reduction. Needs ffmpeg, numpy and scipy.
"""
from __future__ import annotations

import subprocess
import sys
from pathlib import Path

import numpy as np
from scipy.signal import butter, sosfiltfilt

sys.path.insert(0, str(Path(__file__).resolve().parent))
from narrate import OUT_RATE, ROOT, level, write_wav  # noqa: E402

# Start and end in seconds within each file, found by listening for the words against NASA's
# transcript. The landing cuts end in the silence before Mission Control replies; the launch feed
# carries the rocket's noise from ignition on, so those cuts end on short fades instead.
CUTS = {
    "Apollo-11_Day-01-Highlights.mp3": {
        "a11-countdown": (109.70, 127.95),  # Jack King, T-15 s to "all engines running"
        "a11-liftoff": (128.00, 134.55),    # "Liftoff! We have a liftoff ... Liftoff on Apollo 11."
    },
    "Apollo-11_Day-05-Highlights.mp3": {
        "a11-eagle-has-landed": (435.72, 438.55),  # Armstrong, 102:45:58 GET
        "a11-one-small-step": (742.95, 751.55),    # Armstrong, 109:24:48 GET
    },
}
FADE_IN_S, FADE_OUT_S = 0.03, 0.08
LOUDNESS_TRIM_DB = -1.5  # radio is dense; sit it a touch under the narrator


def decode(src: Path, start: float, end: float) -> np.ndarray:
    raw = subprocess.run(
        ["ffmpeg", "-v", "error", "-ss", f"{start}", "-t", f"{end - start}", "-i", str(src),
         "-ac", "1", "-ar", str(OUT_RATE), "-f", "s16le", "-"],
        check=True, capture_output=True).stdout
    return np.frombuffer(raw, "<i2").astype(np.float64) / 32768


def main() -> int:
    sources = {Path(a).name: Path(a) for a in sys.argv[1:]}
    if not sources or not set(sources) <= set(CUTS):
        print(__doc__)
        return 1
    band = butter(4, [200, 3800], btype="band", fs=OUT_RATE, output="sos")
    for name, src in sources.items():
        for clip, (start, end) in CUTS[name].items():
            y = sosfiltfilt(band, decode(src, start, end))
            y = level(y, OUT_RATE) * 10 ** (LOUDNESS_TRIM_DB / 20)
            fade_in, fade_out = int(FADE_IN_S * OUT_RATE), int(FADE_OUT_S * OUT_RATE)
            y[:fade_in] *= np.linspace(0, 1, fade_in)
            y[-fade_out:] *= np.linspace(1, 0, fade_out)
            out = ROOT / "audio" / "archival" / f"{clip}.wav"
            write_wav(out, y)
            print(f"{out.relative_to(ROOT)}: {len(y) / OUT_RATE:.2f} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
