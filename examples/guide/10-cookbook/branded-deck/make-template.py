#!/usr/bin/env python3
"""Turn the presentlib build of template-source.html into the corporate template.

presentlib writes each <layout> of the source deck as a real slide layout, with its shapes and the
deck's theme colours and fonts, but a layout it writes has no placeholders. This script copies the
package and, with the standard library only:

  * adds placeholders to each layout, by layout name (LAYOUTS below), with their text styles;
  * sets each layout's PowerPoint layout type, so PowerPoint treats it as a title, content,
    two-content or section layout;
  * writes the result twice: as a .pptx presentation and as a .potx template. The two differ only
    in the content type of the main part, ppt/presentation.xml.

Usage: make-template.py BUILT.pptx OUTPUT.pptx OUTPUT.potx
"""
import re
import sys
import zipfile

EMU = 12700  # EMU per point
PRESENTATION = "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml"
TEMPLATE = "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml"

# Placeholders as (shape name, placeholder type, idx, x, y, width, height), in points on a
# 960 x 540 pt slide. A type of None is a content placeholder: it takes text, a chart, a table or
# a picture. The positions match the margins and the footer rule in template-source.html.
TITLE = ("Title", "title", None, 48, 24, 864, 64)
FOOTER = ("Footer", "ftr", 11, 48, 498, 720, 28)
NUMBER = ("Slide number", "sldNum", 12, 792, 498, 120, 28)
LAYOUTS = {
    "Blank": ("blank", [FOOTER, NUMBER]),
    "Title Slide": ("title", [
        ("Title", "ctrTitle", None, 48, 96, 760, 112),
        ("Subtitle", "subTitle", 1, 48, 216, 760, 56),
        FOOTER,
    ]),
    "Title and Content": ("obj", [TITLE, ("Content", None, 1, 48, 100, 864, 380), FOOTER, NUMBER]),
    "Two Content": ("twoObj", [
        TITLE,
        ("Left content", None, 1, 48, 100, 420, 380),
        ("Right content", None, 2, 492, 100, 420, 380),
        FOOTER,
        NUMBER,
    ]),
    "Chart and Table": ("cust", [
        TITLE,
        ("Chart", "chart", 1, 48, 100, 408, 380),
        ("Table", "tbl", 2, 480, 100, 432, 380),
        FOOTER,
        NUMBER,
    ]),
    "Section Header": ("secHead", [
        ("Title", "title", None, 48, 176, 492, 112),
        ("Text", "body", 1, 48, 296, 492, 88),
        ("Picture", "pic", 2, 588, 0, 372, 540),
    ]),
}

# Text style by placeholder type: (size in hundredths of a point, bold, theme colour, theme font,
# prompt). PowerPoint uses these for text typed into a new slide; presentlib writes its own
# formatting on the elements it binds.
STYLES = {
    "ctrTitle": (4000, True, "accent1", "+mj-lt", "Click to edit title"),
    "title": (2400, True, "tx1", "+mj-lt", "Click to edit title"),
    "subTitle": (1800, False, "tx2", "+mn-lt", "Click to edit subtitle"),
    "body": (1600, False, "tx2", "+mn-lt", "Click to edit text"),
    None: (1600, False, "tx1", "+mn-lt", "Click to edit text"),
    "chart": (1400, False, "tx2", "+mn-lt", "Click the icon to add a chart"),
    "tbl": (1400, False, "tx2", "+mn-lt", "Click the icon to add a table"),
    "pic": (1400, False, "tx2", "+mn-lt", "Click the icon to add a picture"),
    "ftr": (900, False, "tx2", "+mn-lt", None),
    "sldNum": (900, False, "tx2", "+mn-lt", None),
}


def text_body(kind):
    size, bold, colour, font, prompt = STYLES[kind]
    align = ' algn="r"' if kind == "sldNum" else ""
    run_style = (
        f'<a:defRPr sz="{size}" b="{int(bold)}"><a:solidFill><a:schemeClr val="{colour}"/></a:solidFill>'
        f'<a:latin typeface="{font}"/></a:defRPr>'
    )
    if kind == "sldNum":
        paragraph = (
            '<a:p><a:pPr algn="r"/><a:fld id="{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}" type="slidenum">'
            '<a:rPr lang="en-GB"/><a:t>&lt;#&gt;</a:t></a:fld></a:p>'
        )
    elif prompt:
        paragraph = f'<a:p><a:r><a:rPr lang="en-GB"/><a:t>{prompt}</a:t></a:r></a:p>'
    else:
        paragraph = '<a:p><a:endParaRPr lang="en-GB"/></a:p>'
    return (
        '<p:txBody><a:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"><a:normAutofit/></a:bodyPr>'
        f'<a:lstStyle><a:lvl1pPr{align} marL="0" indent="0"><a:buNone/>{run_style}</a:lvl1pPr></a:lstStyle>'
        f"{paragraph}</p:txBody>"
    )


def placeholder(shape_id, name, kind, idx, x, y, w, h):
    attrs = (f' type="{kind}"' if kind else "") + (f' idx="{idx}"' if idx is not None else "")
    return (
        f'<p:sp><p:nvSpPr><p:cNvPr id="{shape_id}" name="{name}"/>'
        '<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr>'
        f"<p:nvPr><p:ph{attrs}/></p:nvPr></p:nvSpPr>"
        f'<p:spPr><a:xfrm><a:off x="{x * EMU}" y="{y * EMU}"/><a:ext cx="{w * EMU}" cy="{h * EMU}"/></a:xfrm></p:spPr>'
        f"{text_body(kind)}</p:sp>"
    )


def patch_layout(xml):
    name = re.search(r'<p:cSld name="([^"]*)"', xml).group(1)
    if name not in LAYOUTS:
        sys.exit(f"make-template.py: no placeholders are defined for layout {name!r}")
    layout_type, shapes = LAYOUTS[name]
    xml = re.sub(r'(<p:sldLayout\b[^>]*\btype=")[^"]*', rf"\g<1>{layout_type}", xml, count=1)
    # Shape ids from 100 up stay clear of the ids presentlib gives the layout's own shapes.
    shapes_xml = "".join(placeholder(100 + i, *spec) for i, spec in enumerate(shapes))
    return xml.replace("</p:spTree>", shapes_xml + "</p:spTree>", 1)


def write(src, dst, main_content_type):
    with zipfile.ZipFile(src) as zin, zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
        for item in zin.infolist():
            data = zin.read(item.filename)
            if re.fullmatch(r"ppt/slideLayouts/slideLayout\d+\.xml", item.filename):
                data = patch_layout(data.decode("utf-8")).encode("utf-8")
            elif item.filename == "[Content_Types].xml":
                types = data.decode("utf-8")
                if PRESENTATION not in types:
                    sys.exit("make-template.py: ppt/presentation.xml has an unexpected content type")
                data = types.replace(PRESENTATION, main_content_type).encode("utf-8")
            zout.writestr(item, data)
    print(f"wrote {dst}")


def main(src, pptx, potx):
    write(src, pptx, PRESENTATION)
    write(src, potx, TEMPLATE)


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
