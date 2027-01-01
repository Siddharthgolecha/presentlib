"""Draw the two stabiliser circuits with Qiskit for the circuit slides.

The drawings come from stabilizer_circuit() in stabilizer_qiskit.py, the same function that script
checks, so the slide shows the circuit that was verified. Qiskit's matplotlib drawer writes SVG that
presentlib does not embed as is: it starts with a DOCTYPE (rejected as unsafe), draws glyphs through
<use> references, styles through style="" and clips with <clipPath>, which the PowerPoint PNG fallback
only partly renders. clean() rewrites it into plain paths with presentation attributes. It also drops
the white canvas rectangle: PowerPoint draws hairlines along its edges, and the slide is white anyway.

Run with Qiskit and matplotlib installed (see SOURCES.md):
    MPLCONFIGDIR=~/Library/Caches/qec-mpl python -I tools/render_circuits.py
It writes assets/check-z.svg and assets/check-x.svg.
"""

import os
import re
import sys
import xml.etree.ElementTree as ET

import matplotlib

matplotlib.use("Agg")

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
from stabilizer_qiskit import stabilizer_circuit  # noqa: E402

OUT = os.path.join(HERE, "..", "assets")
NS, XL = "http://www.w3.org/2000/svg", "http://www.w3.org/1999/xlink"

# The deck's palette (styles.css :root). No vendor colours: gates are ink and navy, H the accent.
INK, NAVY, PRIMARY, SURFACE, SUBTLE = "#1b1f24", "#1d2a3a", "#2a62b8", "#f4f6f8", "#8c949c"
STYLE = {
    "displaycolor": {
        "h": (PRIMARY, "#FFFFFF"),
        "cx": (NAVY, "#FFFFFF"),
        "measure": (INK, "#FFFFFF"),
        "reset": (SURFACE, INK),
    },
    "textcolor": INK,
    "gatetextcolor": INK,
    "linecolor": INK,
    "creglinecolor": SUBTLE,
    "backgroundcolor": "#FFFFFF",
    "fontsize": 14,
    "subfontsize": 10,
}


def clean(svg):
    """Plain SVG: no DOCTYPE, metadata, CSS, clip paths, <use> references, ids or canvas background."""
    svg = re.sub(r"<\?xml[^>]*\?>|<!DOCTYPE[^>]*>", "", svg, flags=re.S)
    ET.register_namespace("", NS)
    ET.register_namespace("xlink", XL)
    root = ET.fromstring(svg)
    parents = {c: p for p in root.iter() for c in p}
    _, _, w, h = root.get("viewBox").split()
    canvas = f"M 0 {h} L {w} {h} L {w} 0 L 0 0 z"
    for el in list(root.iter(f"{{{NS}}}path")):
        if " ".join(el.get("d", "").split()) == canvas:
            parents[el].remove(el)
    defs = {e.get("id"): e for e in root.iter() if e.get("id")}
    for el in list(root.iter()):
        tag = el.tag.split("}")[1]
        if tag in ("metadata", "style", "clipPath"):
            parents[el].remove(el)
            continue
        el.attrib.pop("clip-path", None)
        for decl in (el.attrib.pop("style", "") or "").split(";"):
            if ":" in decl:
                key, value = decl.split(":", 1)
                el.set(key.strip(), value.strip())
    for use in [e for e in root.iter() if e.tag == f"{{{NS}}}use"]:
        ref = defs[(use.get(f"{{{XL}}}href") or use.get("href"))[1:]]
        g = ET.Element(f"{{{NS}}}g")
        move = f"translate({float(use.get('x', 0))} {float(use.get('y', 0))})"
        g.set("transform", f"{use.get('transform', '')} {move}".strip())
        for key in ("fill", "stroke"):
            if use.get(key):
                g.set(key, use.get(key))
        ET.SubElement(g, ref.tag, {k: v for k, v in ref.attrib.items() if k != "id"})
        parent = parents[use]
        at = list(parent).index(use)
        parent.remove(use)
        parent.insert(at, g)
    for el in root.iter():
        el.attrib.pop("id", None)
    for d in [e for e in root.iter() if e.tag == f"{{{NS}}}defs"]:
        for child in list(d):
            d.remove(child)
    return ET.tostring(root, encoding="unicode")


def main():
    import io

    os.makedirs(OUT, exist_ok=True)
    for name, qc in [("check-z", stabilizer_circuit("Z")), ("check-x", stabilizer_circuit("X"))]:
        fig = qc.draw("mpl", style=STYLE, fold=-1)
        buf = io.StringIO()
        fig.savefig(buf, format="svg", bbox_inches="tight", pad_inches=0.04, facecolor="#FFFFFF")
        path = os.path.join(OUT, f"{name}.svg")
        with open(path, "w", encoding="utf-8") as f:
            f.write(clean(buf.getvalue()) + "\n")
        print("wrote", os.path.relpath(path, os.path.join(HERE, "..")))


if __name__ == "__main__":
    main()
