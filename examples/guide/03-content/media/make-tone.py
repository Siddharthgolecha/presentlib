"""Create a short, quiet WAV file without external assets or dependencies."""

import math
import struct
import sys
from pathlib import Path
import wave

output = Path(sys.argv[1])
sample_rate = 16_000
duration = 0.4
frames = int(sample_rate * duration)
samples = [
    int(3000 * math.sin(2 * math.pi * 440 * index / sample_rate))
    for index in range(frames)
]

with wave.open(str(output), "wb") as audio:
    audio.setparams((1, 2, sample_rate, 0, "NONE", "not compressed"))
    audio.writeframes(struct.pack(f"<{frames}h", *samples))
