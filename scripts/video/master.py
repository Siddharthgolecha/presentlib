"""Mux a soundtrack onto PowerPoint's video for YouTube: audio at -14 LUFS / -1 dBTP, video untouched.

  python scripts/video/master.py <video.mp4> <soundtrack.wav> <out.mp4> [<out-small.mp4>]

The soundtrack is a 44.1 kHz WAV, mono or stereo, as long as the video. The video stream is copied
bit for bit; only the audio is encoded (AAC at 320 kb/s, with macOS's aac_at encoder). The optional
second output is a smaller re-encoded copy for previews.

Loudness is measured with ffmpeg's EBU R128 meter (stereo aware). A look-ahead limiter on the
louder channel, reading peaks 4x oversampled, holds them at -1.5 dBFS so AAC stays under -1 dBTP.
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from scipy.io import wavfile
from scipy.ndimage import maximum_filter1d, minimum_filter1d, uniform_filter1d
from scipy.signal import resample_poly

if len(sys.argv) not in (4, 5):
    sys.exit(__doc__)
video, audio, out = (Path(a) for a in sys.argv[1:4])
small = Path(sys.argv[4]) if len(sys.argv) > 4 else None
SR = 44100


def lufs(y: np.ndarray) -> float:
    with tempfile.TemporaryDirectory() as tmp:
        p = Path(tmp) / "m.wav"
        wavfile.write(p, SR, y.T.astype(np.float32))
        err = subprocess.run(["ffmpeg", "-hide_banner", "-nostats", "-i", str(p), "-af", "ebur128", "-f", "null", "-"],
                             capture_output=True, text=True).stderr
    return float(re.findall(r"I:\s+(-?[\d.]+) LUFS", err)[-1])


def limited(y: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    peak = np.max([maximum_filter1d(np.abs(resample_poly(c, 4, 1)), 7)[::4][: y.shape[1]] for c in y], axis=0)
    need = np.minimum(1.0, 10 ** (-1.5 / 20) / np.maximum(peak, 1e-9))
    look = int(0.003 * SR) | 1
    attack = uniform_filter1d(minimum_filter1d(need, look), look)
    k = np.exp(-1 / (0.08 * SR))
    red = 1.0 - attack
    idx = np.arange(len(red), dtype=np.float64)
    log_r = np.maximum.accumulate(np.log(red + 1e-12) - idx * np.log(k)) + idx * np.log(k)
    gain = np.minimum(1.0 - np.exp(log_r), need)
    return y * gain, gain


rate, y = wavfile.read(audio)
assert rate == SR
y = y.T.astype(np.float64)
if y.ndim == 1:
    y = y[None, :]
before = lufs(y)
trim = -14.0 - before
for _ in range(3):
    o, gain = limited(y * 10 ** (trim / 20))
    after = lufs(o)
    if abs(after + 14.0) < 0.05:
        break
    trim += -14.0 - after
print(f"soundtrack {before:.2f} LUFS -> {after:.2f} LUFS; max reduction {-20 * np.log10(gain.min()):.1f} dB, "
      f"more than 1 dB on {np.mean(gain < 10 ** (-1 / 20)) * 100:.2f}% of samples")
with tempfile.TemporaryDirectory() as tmp:
    wav = Path(tmp) / "master.wav"
    wavfile.write(wav, SR, o.T.astype(np.float32))
    common = ["ffmpeg", "-v", "error", "-y", "-i", str(video), "-i", str(wav), "-map", "0:v:0", "-map", "1:a:0", "-shortest"]
    subprocess.run(common + ["-c:v", "copy", "-c:a", "aac_at", "-b:a", "320k", "-movflags", "+faststart", str(out)], check=True)
    if small:
        subprocess.run(common + ["-c:v", "libx264", "-crf", "26", "-preset", "slow", "-pix_fmt", "yuv420p",
                                 "-c:a", "aac_at", "-b:a", "160k", "-movflags", "+faststart", str(small)], check=True)
print("wrote", out, *(["and", small] if small else []))
