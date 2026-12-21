#!/usr/bin/env python3
"""Report what a built .pptx inherits from its template and what it hard-codes.

    python3 -I measure.py deck.pptx [--json]

For every slide: the layout and master it links to, and for every shape its placeholder
binding, whether it carries its own frame, and each colour and font it writes (a theme
reference such as schemeClr accent1 or +mj-lt, or a literal such as srgbClr C0392B or Arial).
Charts and tables are summarised the same way. Standard library only.
"""

import json
import posixpath
import re
import sys
import zipfile
import xml.etree.ElementTree as ET

NS = {
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "c": "http://schemas.openxmlformats.org/drawingml/2006/chart",
    "pr": "http://schemas.openxmlformats.org/package/2006/relationships",
}
A = "{%s}" % NS["a"]


def rels_of(z, part):
    d, f = posixpath.split(part)
    path = posixpath.join(d, "_rels", f + ".rels")
    if path not in z.namelist():
        return {}
    out = {}
    for rel in ET.fromstring(z.read(path)).findall("pr:Relationship", NS):
        target = rel.get("Target")
        if rel.get("TargetMode") != "External":
            target = posixpath.normpath(posixpath.join(d, target))
        out[rel.get("Id")] = (rel.get("Type").rsplit("/", 1)[-1], target)
    return out


def colours(el):
    """Every colour under `el`, as 'scheme:accent1' or 'srgb:C0392B', in document order."""
    out = []
    for node in el.iter():
        if node.tag == A + "schemeClr":
            mods = "".join(f"+{c.tag.split('}')[1]}={c.get('val')}" for c in node)
            out.append("scheme:" + node.get("val") + mods)
        elif node.tag == A + "srgbClr":
            out.append("srgb:" + node.get("val"))
    return out


def fonts(el):
    return sorted({n.get("typeface") for n in el.iter(A + "latin")})


def run_sizes(el):
    return sorted({int(n.get("sz")) / 100 for n in el.iter() if n.tag in (A + "rPr", A + "endParaRPr", A + "defRPr")
                   and n.get("sz")})


def shape_report(sp):
    name = sp.find(".//p:cNvPr", NS)
    ph = sp.find(".//p:nvPr/p:ph", NS)
    xfrm = sp.find("p:spPr/a:xfrm", NS)
    rep = {
        "name": name.get("name") if name is not None else "",
        "ph": None if ph is None else {k: v for k, v in ph.attrib.items()},
        "own_frame": xfrm is not None,
        "text": "".join(t.text or "" for t in sp.iter(A + "t"))[:60],
        "sizes": run_sizes(sp),
        "fonts": fonts(sp),
        "colours": colours(sp),
    }
    return rep


def chart_report(z, part):
    root = ET.fromstring(z.read(part))
    cols = colours(root)
    return {
        "part": part,
        "srgb": sum(c.startswith("srgb") for c in cols),
        "scheme": sum(c.startswith("scheme") for c in cols),
        "literal_colours": sorted({c for c in cols if c.startswith("srgb")}),
        "fonts": fonts(root),
        "has_title": root.find(".//c:title", NS) is not None,
        "gridlines": len(root.findall(".//c:majorGridlines", NS)),
        "data_labels": root.find(".//c:dLbls", NS) is not None,
    }


def measure(path):
    z = zipfile.ZipFile(path)
    pres = ET.fromstring(z.read("ppt/presentation.xml"))
    prels = rels_of(z, "ppt/presentation.xml")
    masters = []
    for mid in pres.findall("p:sldMasterIdLst/p:sldMasterId", NS):
        mpath = prels[mid.get(f"{{{NS['r']}}}id")][1]
        mrels = rels_of(z, mpath)
        theme = next((t for k, t in mrels.values() if k == "theme"), None)
        mroot = ET.fromstring(z.read(mpath))
        masters.append({"part": mpath, "name": mroot.find("p:cSld", NS).get("name"), "theme": theme,
                        "layouts": len(mroot.findall("p:sldLayoutIdLst/p:sldLayoutId", NS))})
    report = {
        "file": path,
        "default_text_style": pres.find("p:defaultTextStyle", NS) is not None,
        "masters": masters,
        "themes": sorted(n for n in z.namelist() if re.match(r"ppt/theme/theme\d+\.xml$", n)),
        "slides": [],
    }
    for n, sid in enumerate(pres.findall("p:sldIdLst/p:sldId", NS), 1):
        spath = prels[sid.get(f"{{{NS['r']}}}id")][1]
        srels = rels_of(z, spath)
        layout = next((t for k, t in srels.values() if k == "slideLayout"), None)
        lroot = ET.fromstring(z.read(layout))
        lmaster = next((t for k, t in rels_of(z, layout).values() if k == "slideMaster"), None)
        sroot = ET.fromstring(z.read(spath))
        tree = sroot.find("p:cSld/p:spTree", NS)
        shapes = [shape_report(sp) for sp in tree.iter("{%s}sp" % NS["p"])]
        tables = []
        for gf in tree.iter("{%s}graphicFrame" % NS["p"]):
            tbl = gf.find(".//a:tbl", NS)
            if tbl is not None:
                cols = colours(tbl)
                tables.append({"srgb": sum(c.startswith("srgb") for c in cols),
                               "scheme": sum(c.startswith("scheme") for c in cols),
                               "literal_colours": sorted({c for c in cols if c.startswith("srgb")}),
                               "fonts": fonts(tbl), "style_id": (tbl.findtext("a:tblPr/a:tableStyleId", None, NS))})
        charts = [chart_report(z, t) for k, t in srels.values() if k == "chart"]
        report["slides"].append({
            "n": n,
            "layout": layout,
            "layout_name": lroot.find("p:cSld", NS).get("name"),
            "master": lmaster,
            "clr_map_ovr": "override" if sroot.find("p:clrMapOvr/a:overrideClrMapping", NS) is not None
            else "master",
            "shapes": shapes,
            "tables": tables,
            "charts": charts,
        })
    return report


def print_text(rep):
    print(f"# {rep['file']}")
    print(f"defaultTextStyle: {rep['default_text_style']}  themes: {rep['themes']}")
    for m in rep["masters"]:
        print(f"master {m['name']!r} {m['part']} -> {m['theme']} ({m['layouts']} layouts)")
    for s in rep["slides"]:
        print(f"\n## slide {s['n']}: {s['layout_name']} ({s['layout']}, master {s['master']})")
        for sh in s["shapes"]:
            ph = sh["ph"]
            phs = "free" if ph is None else "ph " + " ".join(f"{k}={v}" for k, v in ph.items())
            print(f"  - {sh['name']!r} [{phs}] frame={'own' if sh['own_frame'] else 'inherited'} "
                  f"sizes={sh['sizes']} fonts={sh['fonts']} colours={sh['colours']} text={sh['text']!r}")
        for t in s["tables"]:
            print(f"  - table srgb={t['srgb']} scheme={t['scheme']} literal={t['literal_colours']} "
                  f"fonts={t['fonts']} style={t['style_id']}")
        for c in s["charts"]:
            print(f"  - chart srgb={c['srgb']} scheme={c['scheme']} literal={c['literal_colours']} "
                  f"fonts={c['fonts']} title={c['has_title']} gridlines={c['gridlines']} "
                  f"labels={c['data_labels']}")


if __name__ == "__main__":
    rep = measure(sys.argv[1])
    if "--json" in sys.argv:
        print(json.dumps(rep, indent=1))
    else:
        print_text(rep)
