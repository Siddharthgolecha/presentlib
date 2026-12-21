"""Transcribe narration with Whistle (the `needle` package), offline and with telemetry off, to check
that synthesized speech says what the script says.

  python scripts/video/stt.py [--keywords FILE] <file.wav> [<start_s> <dur_s>]   text, then word times
  python scripts/video/stt.py [--keywords FILE] --list <paths.txt>               'path<TAB>text' per line

--keywords names a text file with one proper noun or term per line (the film's and the annual
review's lists are next to their tools). Whistle uses them as hints, which keeps names such as
"Aldrin" or "iPhone" from counting as errors.

Run it with a Python environment that has `needle`, `numpy` and `scipy`. If the `alfred` package is
installed too, its offline model cache is used, as on the machine that made the cookbook films.
"""
import os
import sys
from math import gcd

os.environ["NEEDLE_TELEMETRY"] = "0"
os.environ["HF_HUB_OFFLINE"] = "1"
try:
    from alfred.inference.cache import configure_cactus_cache, prepare_offline_cactus
except ImportError:
    configure_cactus_cache = prepare_offline_cactus = None
if prepare_offline_cactus:
    prepare_offline_cactus()
import needle  # noqa: E402

if configure_cactus_cache:
    configure_cactus_cache()
import numpy as np  # noqa: E402
from scipy.io import wavfile  # noqa: E402
from scipy.signal import resample_poly  # noqa: E402


def load16(path, start=None, dur=None):
    """A mono float32 signal at 16 kHz, optionally a window of the file."""
    sr, y = wavfile.read(path)
    y = y.astype(np.float64) / (32768 if y.dtype == np.int16 else 1)
    if y.ndim > 1:
        y = y.mean(1)
    if start is not None:
        y = y[int(start * sr):int((start + dur) * sr)]
    if sr != 16000:
        g = gcd(sr, 16000)
        y = resample_poly(y, 16000 // g, sr // g)
    return y.astype(np.float32)


def read_keywords(path):
    with open(path, encoding="utf-8") as f:
        return [line.strip() for line in f if line.strip() and not line.startswith("#")]


def main(argv):
    keywords = []
    if argv[:1] == ["--keywords"]:
        keywords, argv = read_keywords(argv[1]), argv[2:]
    if not argv:
        sys.exit(__doc__)
    w = needle.Whistle()
    if argv[0] == "--list":
        with open(argv[1], encoding="utf-8") as f:
            for path in f.read().split():
                r = w.transcribe(load16(path), language="en", keywords=keywords)
                print(path + "\t" + r["text"].strip(), flush=True)
        return
    window = [float(x) for x in argv[1:3]] if len(argv) > 2 else [None, None]
    r = w.transcribe(load16(argv[0], *window), language="en", keywords=keywords, word_timestamps=True)
    print(r["text"])
    off = window[0] or 0
    for wd in r.get("words", []):
        print(f"{off + wd['start']:8.2f} {off + wd['end']:8.2f} {wd.get('word', wd.get('text'))}")


if __name__ == "__main__":
    main(sys.argv[1:])
