# Usage: python3 -I tools/fetch_zenodo.py data/zenodo-logical-errors.json [--cache DIR]
#
# Rebuilds data/zenodo-logical-errors.json, and data/zenodo-patches.json next to it, from the two
# Zenodo datasets (both CC BY 4.0):
#   10.5281/zenodo.13273331  Data for "Quantum error correction below the surface code threshold"
#   10.5281/zenodo.6804040   Data for "Suppressing quantum errors by scaling a surface code logical qubit"
# The archives are 5.7 GB and 315 MB. This script does not download them. It reads each zip's central
# directory over HTTP Range requests, then fetches only the observable-flip members it needs, a few kB
# each, and checks every member against its CRC-32. It writes one row per memory experiment, with the
# number of shots and the number of shots in which the decoder's prediction disagrees with the
# measured observable flip. Those are logical errors. Fitting happens in the deck (qec.js).
# zenodo-patches.json keeps each 2025 patch's qubit coordinates, from its metadata.json.
#
# --cache DIR keeps the fetched members (a new, empty folder outside the repository), so a rerun fetches only
# the two central directories. Cached members are checked against their CRC-32 like fresh ones.
# Standard library only.
import hashlib
import json
import os
import struct
import sys
import time
import urllib.error
import urllib.request
import zipfile
import zlib

UA = "Mozilla/5.0 (compatible; example-data-fetch)"
COLUMNS = ["experiment", "decoder", "distance", "patch", "basis", "rounds", "shots", "errors"]
RECORDS = {
    "2025": {
        "doi": "10.5281/zenodo.13273331",
        "url": "https://zenodo.org/api/records/13273331/files/google_105Q_surface_code_d3_d5_d7.zip/content",
        "archive": "google_105Q_surface_code_d3_d5_d7.zip",
        "decoders": ["libra_decoder_with_rl_optimized_prior", "correlated_matching_decoder_with_rl_optimized_prior"],
    },
    "2023": {
        "doi": "10.5281/zenodo.6804040",
        "url": "https://zenodo.org/api/records/6804040/files/google_qec3v5_experiment_data.zip/content",
        "archive": "google_qec3v5_experiment_data.zip",
        "decoders": ["tensor_network_contraction"],
    },
}


def get(url, start, end):
    """Bytes start..end (inclusive) of url, waiting out Zenodo's rate limit when asked to."""
    for attempt in range(8):
        req = urllib.request.Request(url, headers={"User-Agent": UA, "Range": f"bytes={start}-{end}"})
        try:
            with urllib.request.urlopen(req, timeout=120) as r:
                if r.status != 206:
                    raise RuntimeError(f"expected a partial response, got HTTP {r.status}")
                total = int(r.headers["Content-Range"].rsplit("/", 1)[1])
                return r.read(), total
        except urllib.error.HTTPError as e:
            wait = int(e.headers.get("Retry-After", "60")) if e.code == 429 else 5 * (attempt + 1)
            print(f"  HTTP {e.code}, waiting {wait} s", file=sys.stderr)
            time.sleep(wait)
        except (urllib.error.URLError, TimeoutError) as e:
            print(f"  {e}, retrying", file=sys.stderr)
            time.sleep(5 * (attempt + 1))
    raise RuntimeError(f"could not fetch bytes {start}-{end} of {url}")


class RemoteFile:
    """A read-only, seekable view of a remote file for zipfile, used only for the central directory."""

    BLOCK = 1 << 20

    def __init__(self, url):
        self.url, self.pos, self.blocks = url, 0, {}
        _, self.size = get(url, 0, 0)

    def seekable(self):
        return True

    def tell(self):
        return self.pos

    def seek(self, offset, whence=0):
        self.pos = [offset, self.pos + offset, self.size + offset][whence]
        return self.pos

    def read(self, n=-1):
        n = self.size - self.pos if n is None or n < 0 else min(n, self.size - self.pos)
        out = bytearray()
        while n > 0:
            i, o = divmod(self.pos, self.BLOCK)
            if i not in self.blocks:
                start = i * self.BLOCK
                self.blocks[i], _ = get(self.url, start, min(self.size, start + self.BLOCK) - 1)
            chunk = self.blocks[i][o:o + n]
            out += chunk
            self.pos += len(chunk)
            n -= len(chunk)
        return bytes(out)


def member(url, info, cache):
    """One zip member's bytes, fetched with a single range request and checked against its CRC-32."""
    path = os.path.join(cache, info.filename.replace("/", "__")) if cache else None
    if path and os.path.exists(path):
        with open(path, "rb") as f:
            data = f.read()
    else:
        head = 30 + len(info.filename.encode()) + 256   # local header, name and a generous extra field
        raw, _ = get(url, info.header_offset, info.header_offset + head + info.compress_size)
        sig, *_, name_len, extra_len = struct.unpack("<IHHHHHIIIHH", raw[:30])
        if sig != 0x04034B50:
            raise RuntimeError(f"bad local header for {info.filename}")
        body = raw[30 + name_len + extra_len:30 + name_len + extra_len + info.compress_size]
        if info.compress_type == zipfile.ZIP_DEFLATED:
            data = zlib.decompress(body, -15)
        elif info.compress_type == zipfile.ZIP_STORED:
            data = body
        else:
            raise RuntimeError(f"unsupported compression for {info.filename}")
        if path:
            with open(path, "wb") as f:
                f.write(data)
    if zlib.crc32(data) != info.CRC or len(data) != info.file_size:
        raise RuntimeError(f"CRC or size mismatch for {info.filename}")
    return data


def flips_b8(data):
    """One observable per shot, byte aligned (stim b8): bit 0 of each byte."""
    return [b & 1 for b in data]


def flips_01(data):
    """stim 01 format: one line of '0'/'1' per shot."""
    return [int(line) for line in data.decode().split()]


def errors(actual, predicted):
    if len(actual) != len(predicted):
        raise RuntimeError("actual and predicted flips have different shot counts")
    return sum(a ^ p for a, p in zip(actual, predicted))


def runs_2025(names):
    """(patch, basis, rounds, folder) for every 105-qubit surface code experiment that Libra decoded."""
    out = []
    for n in names:
        parts = n.split("/")
        if len(parts) == 7 and parts[6] == "obs_flips_predicted.b8" and parts[5] == RECORDS["2025"]["decoders"][0]:
            out.append((parts[1], parts[2], int(parts[3][1:]), "/".join(parts[:4])))
    return sorted(out)


def runs_2023(names):
    """(patch, basis, rounds, folder) for every 72-qubit surface code experiment (not the repetition code)."""
    out = []
    for n in names:
        folder = n.split("/")[0]
        if n == folder + "/obs_flips_actual.01" and folder.startswith("surface_code_"):
            _, _, b, d, r, _, row, col = folder.split("_")
            out.append((f"{d}_center_{row}_{col}", b[1:], int(r[1:]), folder))
    return sorted(out)


def main():
    out_path = sys.argv[1]
    cache = sys.argv[sys.argv.index("--cache") + 1] if "--cache" in sys.argv else None
    if cache:
        os.makedirs(cache, exist_ok=True)
    rows = []
    for year, rec in RECORDS.items():
        print(f"{rec['archive']}: reading the central directory", file=sys.stderr)
        z = zipfile.ZipFile(RemoteFile(rec["url"]))
        infos = {i.filename: i for i in z.infolist()}
        runs = runs_2025(infos) if year == "2025" else runs_2023(infos)
        for k, (patch, basis, rounds, folder) in enumerate(runs):
            if year == "2025":
                actual = flips_b8(member(rec["url"], infos[folder + "/obs_flips_actual.b8"], cache))
                preds = {d: flips_b8(member(rec["url"], infos[f"{folder}/decoding_results/{d}/obs_flips_predicted.b8"], cache))
                         for d in rec["decoders"]}
                distance = int(patch[1])
            else:
                actual = flips_01(member(rec["url"], infos[folder + "/obs_flips_actual.01"], cache))
                preds = {d: flips_01(member(rec["url"], infos[f"{folder}/obs_flips_predicted_by_{d}.01"], cache))
                         for d in rec["decoders"]}
                distance = int(patch[1])
            for d, p in preds.items():
                rows.append([year, d, distance, patch, basis, rounds, len(actual), errors(actual, p)])
            print(f"  {k + 1}/{len(runs)} {folder}", file=sys.stderr)
        if year == "2025":
            # Qubit coordinates of each patch, from one experiment's metadata.json (the layout does not
            # change with basis or the number of cycles).
            patches = []
            for patch in sorted({r[0] for r in runs}):
                meta = json.loads(member(rec["url"], infos[f"{rec['archive'][:-4]}/{patch}/Z/r10/metadata.json"], cache))
                patches.append({"patch": patch, "distance": meta["distance"], "data": meta["data_qubit_coords"],
                                "measure": meta["meas_qubit_coords"]})
            layout = {
                "about": "Qubit coordinates (row, column) of each 105-qubit surface code patch, from metadata.json in "
                         "Zenodo record 10.5281/zenodo.13273331 (CC BY 4.0). Rebuild with tools/fetch_zenodo.py.",
                "retrieved": "2026-12-19",
                "patches": patches,
            }
            layout_path = os.path.join(os.path.dirname(os.path.abspath(out_path)), "zenodo-patches.json")
            with open(layout_path, "w") as f:
                f.write(json.dumps(layout, separators=(",", ":")).replace('},{"patch"', '},\n{"patch"') + "\n")
    result = {
        "about": "Logical errors in surface code memory experiments, counted from the decoder predictions published on "
                 "Zenodo (CC BY 4.0). One row per experiment and decoder: shots, and shots whose predicted observable "
                 "flip disagrees with the measured one. Rebuild with tools/fetch_zenodo.py.",
        "sources": {y: {"doi": r["doi"], "archive": r["archive"], "decoders": r["decoders"]} for y, r in RECORDS.items()},
        "retrieved": "2026-12-19",
        "columns": COLUMNS,
        "rows": rows,
    }
    text = json.dumps(result, indent=None, separators=(",", ":"), ensure_ascii=False)
    text = text.replace('],["20', '],\n["20').replace('"rows":[', '"rows":[\n')
    with open(out_path, "w") as f:
        f.write(text + "\n")
    print(f"wrote {len(rows)} rows to {out_path}, sha256 {hashlib.sha256(text.encode()).hexdigest()[:16]}", file=sys.stderr)


if __name__ == "__main__":
    main()
