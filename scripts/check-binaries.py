"""Check unpacked native binaries before collecting a release candidate."""

import os
import platform
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile
from pathlib import Path
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
VERSION = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]["version"]
TARGETS = {
    "aarch64-apple-darwin": ("Darwin", "arm64"),
    "x86_64-apple-darwin": ("Darwin", "x86_64"),
    "x86_64-pc-windows-gnu": ("Windows", "amd64"),
}
INSTALLERS = [
    "presentlib-aarch64-apple-darwin.pkg",
    "presentlib-x86_64-apple-darwin.pkg",
    "presentlib-x86_64-pc-windows-gnu-setup.exe",
    *[f"presentlib-{arch}-linux-gnu.{ext}" for arch in ("x86_64", "aarch64") for ext in ("deb", "rpm")],
]


def filename(target):
    return f"presentlib-{target}" + (".zip" if target.endswith("-gnu") else ".tar.gz")


def check_deck(path):
    with zipfile.ZipFile(path) as deck:
        if deck.testzip() is not None:
            raise ValueError(f"Corrupt deck: {path}")
        slides = [name for name in deck.namelist() if re.fullmatch(r"ppt/slides/slide[0-9]+\.xml", name)]
        if not slides:
            raise ValueError("No slides in the generated presentation")
        for name in ["ppt/presentation.xml", *slides]:
            ET.fromstring(deck.read(name))


def verify(target, tmp):
    system, machine = TARGETS[target]
    if (platform.system(), platform.machine().lower()) != (system, machine):
        raise RuntimeError(f"Expected a native {system} {machine} runner")
    archive, = (ROOT / "target/dist").rglob(filename(target))
    env = os.environ.copy()
    if system == "Windows":
        with zipfile.ZipFile(archive) as package:
            if package.namelist() != ["presentlib.exe"]:
                raise ValueError("Expected just presentlib.exe at the ZIP root")
            package.extractall(tmp)
        cli = tmp / "presentlib.exe"
        windows = Path(os.environ["SystemRoot"])
        env["PATH"] = os.pathsep.join(map(str, [windows / "System32", windows]))
    else:
        with tarfile.open(archive) as package:
            member, = package.getmembers()
            if member.name != "presentlib" or not member.isfile():
                raise ValueError("Expected a single presentlib executable")
            package.extractall(tmp, filter="data")
        cli = tmp / "presentlib"
        env["PATH"] = "/usr/bin:/bin:/usr/sbin:/sbin"
        subprocess.run(["lipo", cli, "-verify_arch", machine], check=True)
        for line in subprocess.check_output(["otool", "-L", cli], text=True).splitlines()[1:]:
            if not line.strip().startswith(("/usr/lib/", "/System/Library/")):
                raise RuntimeError(f"Non-system dependency: {line}")

    def run(*args):
        return subprocess.run([cli, *args], cwd=tmp, env=env, check=True, stdout=subprocess.PIPE).stdout

    if run("--version").decode().strip() != f"presentlib {VERSION}":
        raise ValueError("CLI version differs from the workspace")
    deck = tmp / "hello.pptx"
    run("build", ROOT / "examples/hello.html", "--strict", "-o", deck)
    check_deck(deck)
    run("decompile", deck, "--exact", "-o", tmp / "source")
    rebuilt = tmp / "rebuilt.pptx"
    run("build", tmp / "source/deck.html", "-o", rebuilt)
    check_deck(rebuilt)
    print(f"Verified {archive.name} ({VERSION})")


def collect():
    out = ROOT / "candidate"
    out.mkdir()
    names = [*(filename(target) for target in TARGETS), *INSTALLERS]
    for name in names:
        archive, = (ROOT / "incoming").rglob(name)
        shutil.copyfile(archive, out / archive.name)
    (out / "COMMIT").write_text(os.environ["GITHUB_SHA"] + "\n", encoding="ascii")
    notes = subprocess.check_output([sys.executable, ROOT / "scripts/extract-release-notes.py", f"v{VERSION}"])
    (out / "notes.md").write_bytes(notes)
    with (out / "SHA256SUMS").open("wb") as sums:
        subprocess.run(["sha256sum", *sorted(names)], cwd=out, stdout=sums, check=True)


if __name__ == "__main__":
    if sys.argv[1] == "collect":
        collect()
    else:
        with tempfile.TemporaryDirectory() as directory:
            verify(sys.argv[1], Path(directory))
