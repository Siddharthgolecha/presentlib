"""Write the two Quindar-style beeps used by the media deck, with no dependencies.

NASA's Quindar system keyed each CAPCOM transmission with a 250 ms sine tone at
2,525 Hz and closed it with a 250 ms tone at 2,475 Hz. This script synthesises
both cues as 16-bit mono PCM WAV files:

    quindar-intro.wav  the 2,525 Hz opening beep (the slide's animation cue)
    quindar-pair.wav   opening beep, one second of silence, closing beep

Usage: python3 make-tone.py [output-directory]   (default: this folder)
"""

import math
import struct
import sys
import wave
from pathlib import Path

RATE = 22_050
LEVEL = 0.3 * 32767
RAMP = 0.008  # seconds of fade at each end, so the beep starts without a click


def beep(frequency, seconds=0.25):
    frames = int(RATE * seconds)
    ramp = int(RATE * RAMP)
    samples = []
    for index in range(frames):
        edge = min(index, frames - 1 - index)
        gain = 0.5 - 0.5 * math.cos(math.pi * edge / ramp) if edge < ramp else 1.0
        samples.append(int(LEVEL * gain * math.sin(2 * math.pi * frequency * index / RATE)))
    return samples


def silence(seconds):
    return [0] * int(RATE * seconds)


def write(path, samples):
    with wave.open(str(path), "wb") as audio:
        audio.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        audio.writeframes(struct.pack(f"<{len(samples)}h", *samples))


folder = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent
folder.mkdir(parents=True, exist_ok=True)
write(folder / "quindar-intro.wav", beep(2525))
write(folder / "quindar-pair.wav", beep(2525) + silence(1.0) + beep(2475))
