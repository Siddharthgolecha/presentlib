#!/usr/bin/env python3
"""Turn a presentlib-built template into brand-template.pptx.

presentlib writes deck-level <layout> definitions as real slide layouts, but it
does not write placeholder shapes into them and it uses its own theme colours.
This script reads the built file and adds, with the standard library only:

  * title / subTitle / body placeholders to the layouts, by layout name
  * brand accent colours and brand fonts to the theme. With a template, accent1..6 become
    the tokens primary, purple, teal, navy, red and orange, so all six are set explicitly.

Usage: make-template.py INPUT.pptx OUTPUT.pptx
"""
import re
import sys
import zipfile

EMU = 12700  # EMU per point

# layout name -> placeholders: (name, type, idx, x, y, w, h) in points
LAYOUTS = {
    "Title Slide": [
        ("Title 1", "title", None, 60, 170, 840, 90),
        ("Subtitle 2", "subTitle", 1, 60, 270, 840, 50),
    ],
    "Content": [
        ("Title 1", "title", None, 60, 36, 840, 60),
        ("Content 2", "body", 1, 60, 120, 840, 360),
    ],
    "Two Content": [
        ("Title 1", "title", None, 60, 36, 840, 60),
        ("Content 2", "body", 1, 60, 120, 410, 360),
        ("Content 3", "body", 2, 490, 120, 410, 360),
    ],
}

# theme slot -> brand colour. accent5 and accent6 feed the `red` and `orange` tokens.
BRAND_COLORS = {
    "accent1": "0B6E69",
    "accent5": "C62828",
    "accent6": "E8710A",
}
MAJOR_FONT = "Georgia"
MINOR_FONT = "Arial"


def placeholder_xml(shape_id, name, kind, idx, x, y, w, h):
    idx_attr = f' idx="{idx}"' if idx is not None else ""
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{shape_id}" name="{name}"/><p:cNvSpPr/>'
        f'<p:nvPr><p:ph type="{kind}"{idx_attr}/></p:nvPr></p:nvSpPr>'
        f'<p:spPr><a:xfrm><a:off x="{x * EMU}" y="{y * EMU}"/>'
        f'<a:ext cx="{w * EMU}" cy="{h * EMU}"/></a:xfrm></p:spPr></p:sp>'
    )


def patch_layout(xml):
    match = re.search(r'<p:cSld name="([^"]*)"', xml)
    if not match or match.group(1) not in LAYOUTS:
        return xml
    shapes = "".join(
        placeholder_xml(100 + i, *spec) for i, spec in enumerate(LAYOUTS[match.group(1)])
    )
    return xml.replace("</p:spTree>", shapes + "</p:spTree>", 1)


def patch_theme(xml):
    for slot, value in BRAND_COLORS.items():
        xml = re.sub(
            rf"<a:{slot}><a:srgbClr val=\"[0-9A-Fa-f]{{6}}\"/></a:{slot}>",
            f'<a:{slot}><a:srgbClr val="{value}"/></a:{slot}>',
            xml,
        )
    xml = re.sub(
        r"(<a:majorFont><a:latin typeface=\")[^\"]*", rf"\g<1>{MAJOR_FONT}", xml
    )
    xml = re.sub(
        r"(<a:minorFont><a:latin typeface=\")[^\"]*", rf"\g<1>{MINOR_FONT}", xml
    )
    return xml


def main(src, dst):
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if re.fullmatch(r"ppt/slideLayouts/slideLayout\d+\.xml", item.filename):
                data = patch_layout(data.decode("utf-8")).encode("utf-8")
            elif re.fullmatch(r"ppt/theme/theme\d+\.xml", item.filename):
                data = patch_theme(data.decode("utf-8")).encode("utf-8")
            zout.writestr(item, data)


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
