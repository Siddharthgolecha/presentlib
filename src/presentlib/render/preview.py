"""Preview pipeline: .pptx -> .pdf (LibreOffice) -> .png (PyMuPDF)."""

from __future__ import annotations

import shutil
import subprocess
import tempfile
from pathlib import Path


def find_soffice() -> str | None:
    """Locate LibreOffice ``soffice`` binary if installed."""
    hit = shutil.which("soffice") or shutil.which("libreoffice")
    if hit:
        return hit
    mac_app = Path("/Applications/LibreOffice.app/Contents/MacOS/soffice")
    if mac_app.is_file():
        return str(mac_app)
    return None


def pptx_to_images(
    pptx_path: str | Path,
    out_dir: str | Path | None = None,
    dpi: int = 150,
    stem: str | None = None,
) -> list[Path]:
    """Convert a ``.pptx`` file into per-slide PNGs via LibreOffice + PyMuPDF."""
    src = Path(pptx_path).resolve()
    if not src.is_file():
        raise FileNotFoundError(f"Presentation not found: {src}")

    soffice = find_soffice()
    if not soffice:
        raise RuntimeError(
            "LibreOffice (soffice) is required for PNG previews but was not found. "
            "Install it with `brew install --cask libreoffice`."
        )

    dest = Path(out_dir) if out_dir is not None else src.parent
    dest.mkdir(parents=True, exist_ok=True)
    prefix = stem or src.stem

    with tempfile.TemporaryDirectory() as tmp:
        subprocess.run(
            [soffice, "--headless", "--convert-to", "pdf", "--outdir", tmp, str(src)],
            check=True,
            capture_output=True,
            text=True,
        )
        pdf_path = Path(tmp) / f"{src.stem}.pdf"
        if not pdf_path.is_file():
            raise RuntimeError(f"LibreOffice did not produce PDF at {pdf_path}")

        import pymupdf

        doc = pymupdf.open(str(pdf_path))
        outputs: list[Path] = []
        zoom = dpi / 72.0
        mat = pymupdf.Matrix(zoom, zoom)
        for i, page in enumerate(doc, 1):
            pix = page.get_pixmap(matrix=mat, alpha=False)
            out_file = dest / (f"{prefix}.png" if len(doc) == 1 else f"{prefix}_{i:02d}.png")
            pix.save(str(out_file))
            outputs.append(out_file)
        return outputs
