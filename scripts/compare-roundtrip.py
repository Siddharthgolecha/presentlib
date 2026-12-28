#!/usr/bin/env python3
"""Render and compare a PPTX with its presentlib decompile/rebuild.

Requires LibreOffice, Pillow and PyMuPDF. Run with --help for options.
"""

import argparse
import html
import json
import os
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path
from xml.etree import ElementTree

try:
    import pymupdf
    from PIL import Image, ImageChops, ImageEnhance
except ImportError as error:
    raise SystemExit("Install the comparison dependencies with: python -m pip install Pillow PyMuPDF") from error


def run(*command):
    return subprocess.run(command, check=True, capture_output=True, text=True, timeout=180)


def render(soffice, source, output, profile, dpi):
    output.mkdir()
    run(soffice, f"-env:UserInstallation={profile.as_uri()}", "--headless",
        "--convert-to", "pdf", "--outdir", str(output), str(source))
    pdf = output / (source.stem + ".pdf")
    if not pdf.is_file():
        raise RuntimeError(f"LibreOffice did not produce {pdf}")
    document = pymupdf.open(pdf)
    pages = []
    for page in document:
        pixmap = page.get_pixmap(dpi=dpi, alpha=False)
        pages.append(Image.frombytes("RGB", (pixmap.width, pixmap.height), pixmap.samples))
    document.close()
    return pages


def font_names(path):
    names = set()
    with zipfile.ZipFile(path) as package:
        for name in package.namelist():
            if not name.endswith(".xml") or not name.startswith("ppt/"):
                continue
            try:
                root = ElementTree.fromstring(package.read(name))
            except ElementTree.ParseError:
                continue
            for element in root.iter():
                font = element.get("typeface")
                if font and not font.startswith("+"):
                    names.add(font)
    return sorted(names, key=str.casefold)


def windows_fonts():
    import ctypes
    from ctypes import wintypes

    class LogFont(ctypes.Structure):
        _fields_ = [("height", wintypes.LONG), ("width", wintypes.LONG),
                    ("escapement", wintypes.LONG), ("orientation", wintypes.LONG),
                    ("weight", wintypes.LONG), ("italic", wintypes.BYTE),
                    ("underline", wintypes.BYTE), ("strikeout", wintypes.BYTE),
                    ("charset", wintypes.BYTE), ("out_precision", wintypes.BYTE),
                    ("clip_precision", wintypes.BYTE), ("quality", wintypes.BYTE),
                    ("pitch_family", wintypes.BYTE), ("face", wintypes.WCHAR * 32)]

    user32 = ctypes.WinDLL("user32", use_last_error=True)
    gdi32 = ctypes.WinDLL("gdi32", use_last_error=True)
    user32.GetDC.argtypes, user32.GetDC.restype = [wintypes.HWND], wintypes.HDC
    user32.ReleaseDC.argtypes = [wintypes.HWND, wintypes.HDC]
    callback_type = ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.POINTER(LogFont), ctypes.c_void_p, wintypes.DWORD, wintypes.LPARAM)
    gdi32.EnumFontFamiliesExW.argtypes = [wintypes.HDC, ctypes.POINTER(LogFont), callback_type, wintypes.LPARAM, wintypes.DWORD]
    names = set()

    @callback_type
    def collect(font, _metrics, _font_type, _data):
        names.add(font.contents.face.casefold())
        return 1

    dc = user32.GetDC(None)
    if not dc:
        raise OSError("Could not enumerate Windows fonts")
    try:
        query = LogFont()
        query.charset = 1  # DEFAULT_CHARSET
        gdi32.EnumFontFamiliesExW(dc, ctypes.byref(query), collect, 0, 0)
    finally:
        user32.ReleaseDC(None, dc)
    if not names:
        raise OSError("Windows returned no fonts")
    return names


def audit_fonts(names):
    fc_list = shutil.which("fc-list")
    if sys.platform == "win32":
        available = windows_fonts()
    elif fc_list:
        output = run(fc_list, "--format", "%{family}\n").stdout
        available = {part.strip().casefold() for line in output.splitlines() for part in line.split(",")}
    else:
        return {"status": "unavailable", "missing": [], "referenced": names}
    missing = [name for name in names if name.casefold() not in available]
    return {"status": "checked", "missing": missing, "referenced": names}


def compare(original, rebuilt, tolerance):
    if original.size != rebuilt.size:
        return None
    difference = ImageChops.difference(original, rebuilt)
    channels = difference.split()
    maximum = ImageChops.lighter(ImageChops.lighter(channels[0], channels[1]), channels[2])
    mask = maximum.point(lambda value: 255 if value > tolerance else 0)
    changed = mask.histogram()[255]
    overlay = original.copy()
    overlay.paste((230, 30, 30), mask=ImageEnhance.Brightness(mask).enhance(0.6))
    return changed / (original.width * original.height), mask.getbbox(), overlay


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, help="Original PowerPoint presentation")
    parser.add_argument("--output", required=True, type=Path, help="New report directory")
    parser.add_argument("--presentlib", default="presentlib", help="presentlib executable")
    parser.add_argument("--soffice", default="soffice", help="LibreOffice executable")
    parser.add_argument("--dpi", type=int, default=120)
    parser.add_argument("--tolerance", type=int, default=8, help="Ignore per-channel changes up to this value (0–255)")
    parser.add_argument("--fail-above", type=float, help="Fail if any slide's changed-pixel ratio exceeds this value (0–1)")
    args = parser.parse_args()
    if not 1 <= args.dpi <= 600 or not 0 <= args.tolerance <= 255:
        parser.error("dpi must be 1–600 and tolerance must be 0–255")
    if args.fail_above is not None and not 0 <= args.fail_above <= 1:
        parser.error("--fail-above must be between 0 and 1")
    source = args.input.resolve(strict=True)
    output = args.output.resolve()
    if output.exists():
        raise FileExistsError(f"Report directory already exists: {output}")
    soffice = args.soffice
    if sys.platform == "win32" and soffice == "soffice":
        installed = Path(os.environ.get("ProgramFiles", "")) / "LibreOffice/program/soffice.com"
        if shutil.which("soffice.com"):
            soffice = shutil.which("soffice.com")
        elif installed.is_file():
            soffice = str(installed)
    renderer_version = run(soffice, "--version").stdout.strip()
    if not renderer_version:
        raise RuntimeError("LibreOffice did not report its version; on Windows use soffice.com")
    with tempfile.TemporaryDirectory(prefix="presentlib-compare-") as work:
        work = Path(work)
        report_path = work / "decompile-report.json"
        project = work / "project"
        run(args.presentlib, "decompile", str(source), "--exact", "--verify-roundtrip", "--report", str(report_path), "-o", str(project))
        rebuilt = work / "rebuilt.pptx"
        run(args.presentlib, "build", str(project / "deck.html"), "-o", str(rebuilt))
        original_pages = render(soffice, source, work / "original-pdf", work / "lo-profile", args.dpi)
        rebuilt_pages = render(soffice, rebuilt, work / "rebuilt-pdf", work / "lo-profile", args.dpi)
        warnings = json.loads(report_path.read_text(encoding="utf-8")).get("warnings", [])
        fonts = audit_fonts(sorted(set(font_names(source) + font_names(rebuilt)), key=str.casefold))
    output.mkdir(parents=True, exist_ok=False)
    summary = {"renderer": renderer_version, "dpi": args.dpi, "tolerance": args.tolerance,
               "original_slides": len(original_pages), "rebuilt_slides": len(rebuilt_pages),
               "fonts": fonts, "warnings": warnings, "slides": []}
    sections = []
    failed = len(original_pages) != len(rebuilt_pages)
    for index in range(max(len(original_pages), len(rebuilt_pages))):
        original = original_pages[index] if index < len(original_pages) else None
        rebuilt = rebuilt_pages[index] if index < len(rebuilt_pages) else None
        result = compare(original, rebuilt, args.tolerance) if original and rebuilt else None
        slide = {"slide": index + 1, "changed_pixel_ratio": result[0] if result else None,
                 "changed_bounds": result[1] if result else None,
                 "original_size": original.size if original else None,
                 "rebuilt_size": rebuilt.size if rebuilt else None}
        summary["slides"].append(slide)
        if result is None or (args.fail_above is not None and result[0] > args.fail_above):
            failed = True
        images = []
        for label, image in (("Original", original), ("Rebuilt", rebuilt), ("Changes", result[2] if result else None)):
            if image:
                name = f"slide-{index + 1:03d}-{label.lower()}.png"
                image.save(output / name)
                images.append(f'<figure><figcaption>{label}</figcaption><img src="{name}" alt="{label} slide {index + 1}"></figure>')
        ratio = f"{result[0]:.2%} changed" if result else "Missing slide or different image dimensions"
        sections.append(f"<section><h2>Slide {index + 1}</h2><p>{ratio}</p><div>{''.join(images)}</div></section>")
    (output / "summary.json").write_text(json.dumps(summary, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    warning_text = html.escape(json.dumps(warnings, indent=2, ensure_ascii=False))
    font_text = html.escape(json.dumps(fonts, indent=2, ensure_ascii=False))
    page = f'''<!doctype html><meta charset="utf-8"><title>Round-trip comparison</title>
<style>body{{font:16px system-ui;margin:2rem}}section{{border-top:1px solid #aaa}}section div{{display:flex;gap:1rem;flex-wrap:wrap}}figure{{margin:0;flex:1 1 300px}}img{{max-width:100%;border:1px solid #aaa}}pre{{white-space:pre-wrap}}</style>
<h1>Round-trip comparison</h1><p>{html.escape(renderer_version)} · {args.dpi} DPI · tolerance {args.tolerance}</p>
<p>Original slides: {len(original_pages)}; rebuilt slides: {len(rebuilt_pages)}.</p>
<h2>Font availability</h2><pre>{font_text}</pre><h2>Decompiler warnings</h2><pre>{warning_text}</pre>{''.join(sections)}'''
    (output / "index.html").write_text(page, encoding="utf-8")
    print(f"Report: {output / 'index.html'}")
    return 1 if failed else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, RuntimeError, subprocess.SubprocessError) as error:
        print(f"Comparison failed: {error}", file=sys.stderr)
        if isinstance(error, subprocess.CalledProcessError) and error.stderr:
            print(error.stderr, file=sys.stderr)
        sys.exit(2)
