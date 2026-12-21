#!/usr/bin/env python3
"""Generate the two-master template fixture used to measure the template inheritance contract.

Writes fixture-rev1.potx and fixture-rev2.potx next to this script (or into the directory given
as the first argument). Standard library only; the output is byte-for-byte deterministic.

Revision 1:
  master "Light" (theme "Fixture Light": Arial / Arial, palette A, normal colour map)
    1 Title Slide        ctrTitle, subTitle, footer, slide number
    2 Title and Content  title, content idx 1, footer, slide number
    3 Two Content        title, two separated content slots (idx 1, idx 2)
    4 Two Pictures       title, two picture slots of the same type (idx 13, idx 14)
    5 Title Only         title, footer, slide number (no content slot)
    6 Blank              footer, slide number
    7 Accent Band        own <p:bg>, master artwork hidden, title colour set by the layout
  master "Dark" (theme "Fixture Dark": Georgia / Verdana, palette B, inverted colour map)
    8 Title and Content  the same name as layout 2
    9 Section Header     clrMapOvr back to the light mapping
  Light master artwork: a full-bleed background panel and a small logo.
  Footer text size comes only from p:defaultTextStyle (11 pt).
  accent3 and dk2 resolve to the same colour in palette A.
  Three sample slides: a cover, a content slide with an explicit 36 pt title, a disclosure.

Revision 2 changes only:
  the Light title frame (y 28 -> 40 pt, height 64 -> 72 pt), the Light title size (28 -> 32 pt),
  layout 3 renamed "Two Columns", accent1 and accent3 of palette A, the Light major font
  (Arial -> Trebuchet MS).
"""

import sys
import zipfile
from pathlib import Path

EMU = 12700  # per point
NS = (
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"'
)
REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
CT = "application/vnd.openxmlformats-officedocument.presentationml"
HEAD = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'
SLIDENUM_FIELD = "{B6F15528-21DE-4FAA-801E-634DDDAF4B2B}"
NORMAL_MAP = dict(bg1="lt1", tx1="dk1", bg2="lt2", tx2="dk2")
INVERTED_MAP = dict(bg1="dk1", tx1="lt1", bg2="dk2", tx2="lt2")


def emu(v):
    return int(round(v * EMU))


def xfrm(x, y, w, h):
    return (f'<a:xfrm><a:off x="{emu(x)}" y="{emu(y)}"/>'
            f'<a:ext cx="{emu(w)}" cy="{emu(h)}"/></a:xfrm>')


def clr_map(tag, mapping):
    accents = " ".join(f'accent{i}="accent{i}"' for i in range(1, 7))
    m = " ".join(f'{k}="{v}"' for k, v in mapping.items())
    return f'<{tag} {m} {accents} hlink="hlink" folHlink="folHlink"/>'


def scheme(val, extra=""):
    return f'<a:solidFill><a:schemeClr val="{val}">{extra}</a:schemeClr></a:solidFill>'


def para(text, rpr='<a:rPr lang="en-GB" dirty="0"/>'):
    return f'<a:p><a:r>{rpr}<a:t>{text}</a:t></a:r></a:p>'


def ph_shape(sid, name, ph, frame=None, lst="", text=None, body_pr="<a:bodyPr/>"):
    """A placeholder shape. `ph` is the attribute string of <p:ph>."""
    sppr = f"<p:spPr>{xfrm(*frame)}</p:spPr>" if frame else "<p:spPr/>"
    if text is None:
        paras = "<a:p><a:endParaRPr lang=\"en-GB\"/></a:p>"
    elif text == "SLIDENUM":
        paras = (f'<a:p><a:fld id="{SLIDENUM_FIELD}" type="slidenum"><a:rPr lang="en-GB"/>'
                 f'<a:t>&#8249;#&#8250;</a:t></a:fld><a:endParaRPr lang="en-GB"/></a:p>')
    else:
        paras = "".join(para(t) for t in text.split("\n"))
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/>'
            f'<p:cNvSpPr><a:spLocks noGrp="1"/></p:cNvSpPr><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr>'
            f'{sppr}<p:txBody>{body_pr}<a:lstStyle>{lst}</a:lstStyle>{paras}</p:txBody></p:sp>')


def art_shape(sid, name, frame, geom, fill):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr/><p:nvPr userDrawn="1"/>'
            f'</p:nvSpPr><p:spPr>{xfrm(*frame)}<a:prstGeom prst="{geom}"><a:avLst/></a:prstGeom>'
            f'{fill}<a:ln><a:noFill/></a:ln></p:spPr>'
            f'<p:txBody><a:bodyPr/><a:lstStyle/><a:p><a:endParaRPr lang="en-GB"/></a:p></p:txBody></p:sp>')


def text_box(sid, name, frame, text):
    return (f'<p:sp><p:nvSpPr><p:cNvPr id="{sid}" name="{name}"/><p:cNvSpPr txBox="1"/><p:nvPr/></p:nvSpPr>'
            f'<p:spPr>{xfrm(*frame)}<a:prstGeom prst="rect"><a:avLst/></a:prstGeom><a:noFill/></p:spPr>'
            f'<p:txBody><a:bodyPr wrap="square"/><a:lstStyle/>{para(text)}</p:txBody></p:sp>')


def sp_tree(shapes):
    return ('<p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr>'
            '<p:grpSpPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="0"/><a:chOff x="0" y="0"/>'
            '<a:chExt cx="0" cy="0"/></a:xfrm></p:grpSpPr>' + "".join(shapes) + "</p:spTree>")


def rels(items):
    body = "".join(f'<Relationship Id="rId{i}" Type="{REL}/{kind}" Target="{target}"/>'
                   for i, (kind, target) in enumerate(items, 1))
    return (HEAD + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
            + body + "</Relationships>")


# --- Themes ---------------------------------------------------------------------------------

FMT_SCHEME = (
    '<a:fmtScheme name="Fixture"><a:fillStyleLst>'
    '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"><a:tint val="50000"/></a:schemeClr></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"><a:shade val="80000"/></a:schemeClr></a:solidFill>'
    '</a:fillStyleLst><a:lnStyleLst>'
    '<a:ln w="6350"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>'
    '<a:ln w="12700"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>'
    '<a:ln w="19050"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>'
    '</a:lnStyleLst><a:effectStyleLst>'
    '<a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle>'
    '<a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst>'
    '<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"><a:tint val="95000"/></a:schemeClr></a:solidFill>'
    '<a:solidFill><a:schemeClr val="phClr"><a:shade val="90000"/></a:schemeClr></a:solidFill>'
    '</a:bgFillStyleLst></a:fmtScheme>'
)


def theme(name, colors, major, minor):
    order = ["dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5",
             "accent6", "hlink", "folHlink"]
    clr = "".join(f'<a:{k}><a:srgbClr val="{colors[k]}"/></a:{k}>' for k in order)
    font = lambda face: f'<a:latin typeface="{face}"/><a:ea typeface=""/><a:cs typeface=""/>'
    return (HEAD + f'<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="{name}">'
            f'<a:themeElements><a:clrScheme name="{name}">{clr}</a:clrScheme>'
            f'<a:fontScheme name="{name}"><a:majorFont>{font(major)}</a:majorFont>'
            f'<a:minorFont>{font(minor)}</a:minorFont></a:fontScheme>{FMT_SCHEME}</a:themeElements>'
            '<a:objectDefaults/><a:extraClrSchemeLst/></a:theme>')


PALETTE_A = dict(dk1="1B1F24", lt1="FFFFFF", dk2="1F3A5F", lt2="EEF1F4", accent1="0B6E99",
                 accent2="D9822B", accent3="1F3A5F", accent4="5B6770", accent5="C0392B",
                 accent6="3C8D2F", hlink="0B6E99", folHlink="5B6770")
PALETTE_B = dict(dk1="101820", lt1="F4F1EA", dk2="26303D", lt2="C9C2B2", accent1="E0A526",
                 accent2="4FB3BF", accent3="E86A5C", accent4="9BC53D", accent5="A78BFA",
                 accent6="F2F2F2", hlink="4FB3BF", folHlink="A78BFA")


# --- Masters --------------------------------------------------------------------------------

def tx_styles(title_sz, title_font="+mj-lt", body_font="+mn-lt"):
    title = (f'<p:titleStyle><a:lvl1pPr algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" '
             f'hangingPunct="1"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc><a:spcBef><a:spcPct val="0"/>'
             f'</a:spcBef><a:buNone/><a:defRPr sz="{title_sz}" b="0" kern="1200">{scheme("tx1")}'
             f'<a:latin typeface="{title_font}"/><a:ea typeface="+mj-ea"/><a:cs typeface="+mj-cs"/>'
             '</a:defRPr></a:lvl1pPr></p:titleStyle>')
    lvl = lambda n, sz, indent: (
        f'<a:lvl{n}pPr marL="{indent}" indent="-228600" algn="l"><a:lnSpc><a:spcPct val="100000"/>'
        f'</a:lnSpc><a:spcBef><a:spcPts val="600"/></a:spcBef><a:buFont typeface="Arial"/>'
        f'<a:buChar char="&#8226;"/><a:defRPr sz="{sz}" kern="1200">{scheme("tx1")}'
        f'<a:latin typeface="{body_font}"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/>'
        f'</a:defRPr></a:lvl{n}pPr>')
    body = f'<p:bodyStyle>{lvl(1, 1800, 228600)}{lvl(2, 1600, 685800)}{lvl(3, 1400, 1143000)}</p:bodyStyle>'
    # otherStyle sets no size, so footer text takes its size from p:defaultTextStyle.
    other = (f'<p:otherStyle><a:lvl1pPr algn="l"><a:defRPr kern="1200">{scheme("tx1")}'
             '<a:latin typeface="+mn-lt"/></a:defRPr></a:lvl1pPr></p:otherStyle>')
    return f"<p:txStyles>{title}{body}{other}</p:txStyles>"


def footer_shapes(start_id):
    return [
        ph_shape(start_id, "Footer Placeholder", 'type="ftr" sz="quarter" idx="11"',
                 (48, 500, 600, 24), body_pr='<a:bodyPr anchor="ctr"/>', text="Fixture Co. internal"),
        ph_shape(start_id + 1, "Slide Number Placeholder", 'type="sldNum" sz="quarter" idx="12"',
                 (792, 500, 120, 24), lst='<a:lvl1pPr algn="r"/>', body_pr='<a:bodyPr anchor="ctr"/>',
                 text="SLIDENUM"),
    ]


def master(name, mapping, layout_ids, title_frame, title_sz, artwork):
    bg = f'<p:bg><p:bgPr>{scheme("bg1")}<a:effectLst/></p:bgPr></p:bg>'
    shapes = list(artwork) + [
        ph_shape(10, "Title Placeholder", 'type="title"', title_frame, body_pr='<a:bodyPr anchor="b"/>',
                 text="Click to edit Master title style"),
        ph_shape(11, "Text Placeholder", 'type="body" idx="1"', (48, 108, 864, 360),
                 text="Click to edit Master text styles\nSecond level"),
    ] + footer_shapes(12)
    ids = "".join(f'<p:sldLayoutId id="{i}" r:id="rId{n}"/>' for n, i in enumerate(layout_ids, 1))
    return (HEAD + f'<p:sldMaster {NS}><p:cSld name="{name}">{bg}{sp_tree(shapes)}</p:cSld>'
            f'{clr_map("p:clrMap", mapping)}<p:sldLayoutIdLst>{ids}</p:sldLayoutIdLst>'
            f'{tx_styles(title_sz)}</p:sldMaster>')


# --- Layouts --------------------------------------------------------------------------------

def layout(name, kind, shapes, bg="", show_master=True, clr_override=None):
    attrs = f'type="{kind}" preserve="1"' + ("" if show_master else ' showMasterSp="0"')
    ovr = (f"<p:clrMapOvr>{clr_map('a:overrideClrMapping', clr_override)}</p:clrMapOvr>"
           if clr_override else "<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr>")
    return (HEAD + f'<p:sldLayout {NS} {attrs}><p:cSld name="{name}">{bg}{sp_tree(shapes)}</p:cSld>'
            f'{ovr}</p:sldLayout>')


def title_ph(sid=2, frame=None, lst=""):
    return ph_shape(sid, "Title", 'type="title"', frame, lst=lst, text="Click to edit title")


def content_ph(sid, idx, frame=None, name=None):
    return ph_shape(sid, name or f"Content Placeholder {idx}", f'idx="{idx}"', frame,
                    text="Click to add text")


def light_layouts(rename_two_content):
    two = "Two Columns" if rename_two_content else "Two Content"
    return [
        layout("Title Slide", "title", [
            ph_shape(2, "Title", 'type="ctrTitle"', (48, 170, 864, 110),
                     lst='<a:lvl1pPr><a:defRPr sz="4000"/></a:lvl1pPr>', body_pr='<a:bodyPr anchor="b"/>',
                     text="Click to edit title"),
            ph_shape(3, "Subtitle", 'type="subTitle" idx="1"', (48, 292, 864, 48),
                     lst='<a:lvl1pPr marL="0" indent="0"><a:buNone/><a:defRPr sz="2000"/></a:lvl1pPr>',
                     text="Click to edit subtitle"),
        ] + footer_shapes(4)),
        layout("Title and Content", "obj", [title_ph(), content_ph(3, 1)] + footer_shapes(4)),
        layout(two, "twoObj", [
            title_ph(),
            content_ph(3, 1, (48, 108, 400, 360), "Left Content"),
            content_ph(4, 2, (512, 108, 400, 360), "Right Content"),
        ] + footer_shapes(5)),
        layout("Two Pictures", "cust", [
            title_ph(),
            ph_shape(3, "Picture 13", 'type="pic" idx="13"', (48, 108, 420, 360),
                     text="Click icon to add picture"),
            ph_shape(4, "Picture 14", 'type="pic" idx="14"', (492, 108, 420, 360),
                     text="Click icon to add picture"),
        ] + footer_shapes(5)),
        layout("Title Only", "titleOnly", [title_ph()] + footer_shapes(3)),
        layout("Blank", "blank", footer_shapes(2)),
        layout("Accent Band", "cust", [
            title_ph(lst=f'<a:lvl1pPr><a:defRPr>{scheme("bg1")}</a:defRPr></a:lvl1pPr>'),
            content_ph(3, 1),
        ] + footer_shapes(4), bg=f'<p:bg><p:bgPr>{scheme("accent1")}<a:effectLst/></p:bgPr></p:bg>',
            show_master=False),
    ]


def dark_layouts():
    return [
        layout("Title and Content", "obj", [title_ph(), content_ph(3, 1)] + footer_shapes(4)),
        layout("Section Header", "secHead", [
            title_ph(frame=(48, 200, 864, 90)),
            ph_shape(3, "Text", 'type="body" idx="1"', (48, 300, 864, 60),
                     lst='<a:lvl1pPr marL="0" indent="0"><a:buNone/></a:lvl1pPr>', text="Click to add text"),
        ] + footer_shapes(4), clr_override=NORMAL_MAP),
    ]


# --- Sample slides --------------------------------------------------------------------------

def slide(shapes):
    return (HEAD + f'<p:sld {NS}><p:cSld>{sp_tree(shapes)}</p:cSld>'
            '<p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>')


SAMPLES = [
    # (layout number, shapes)
    (1, [ph_shape(2, "Title 1", 'type="ctrTitle"', text="Sample cover headline"),
         ph_shape(3, "Subtitle 2", 'type="subTitle" idx="1"', text="Sample subtitle for the cover")]),
    (2, [ph_shape(2, "Title 1", 'type="title"', text="Sample content slide with a 36 pt title"),
         ph_shape(3, "Content 2", 'idx="1"', text="First sample point\nSecond sample point")]),
    (6, [text_box(2, "Disclosure", (48, 120, 864, 200),
                  "Sample disclosure. This text stands in for an approved legal statement.")]),
]


def sample_slide(shapes, explicit_title_pt=None):
    xml = slide(shapes)
    if explicit_title_pt:
        xml = xml.replace('<a:rPr lang="en-GB" dirty="0"/><a:t>Sample content',
                          f'<a:rPr lang="en-GB" sz="{explicit_title_pt * 100}" dirty="0"/>'
                          '<a:t>Sample content', 1)
    return xml


# --- Package --------------------------------------------------------------------------------

def package(rev):
    rev2 = rev == 2
    light_title = (48, 40, 800, 72) if rev2 else (48, 28, 800, 64)
    light_title_sz = 3200 if rev2 else 2800
    palette_a = dict(PALETTE_A)
    if rev2:
        palette_a.update(accent1="7A3E9D", accent3="2E8B57")
    light_major = "Trebuchet MS" if rev2 else "Arial"

    lights = light_layouts(rename_two_content=rev2)
    darks = dark_layouts()
    n_light = len(lights)
    layouts = lights + darks

    light_ids = list(range(2147483649, 2147483649 + n_light))
    dark_master_id = light_ids[-1] + 1
    dark_ids = list(range(dark_master_id + 1, dark_master_id + 1 + len(darks)))

    artwork = [
        art_shape(2, "Background Panel", (0, 0, 960, 540), "rect",
                  scheme("bg2", '<a:alpha val="50000"/>')),
        art_shape(3, "Logo", (872, 28, 40, 40), "roundRect", scheme("accent1")),
    ]
    parts = {}
    parts["ppt/slideMasters/slideMaster1.xml"] = master("Light", NORMAL_MAP, light_ids, light_title,
                                                        light_title_sz, artwork)
    parts["ppt/slideMasters/slideMaster2.xml"] = master("Dark", INVERTED_MAP, dark_ids,
                                                        (48, 28, 800, 64), 2800, [])
    parts["ppt/slideMasters/_rels/slideMaster1.xml.rels"] = rels(
        [("slideLayout", f"../slideLayouts/slideLayout{i}.xml") for i in range(1, n_light + 1)]
        + [("theme", "../theme/theme1.xml")])
    parts["ppt/slideMasters/_rels/slideMaster2.xml.rels"] = rels(
        [("slideLayout", f"../slideLayouts/slideLayout{i}.xml")
         for i in range(n_light + 1, len(layouts) + 1)] + [("theme", "../theme/theme2.xml")])
    for i, xml in enumerate(layouts, 1):
        m = 1 if i <= n_light else 2
        parts[f"ppt/slideLayouts/slideLayout{i}.xml"] = xml
        parts[f"ppt/slideLayouts/_rels/slideLayout{i}.xml.rels"] = rels(
            [("slideMaster", f"../slideMasters/slideMaster{m}.xml")])

    parts["ppt/theme/theme1.xml"] = theme("Fixture Light", palette_a, light_major, "Arial")
    parts["ppt/theme/theme2.xml"] = theme("Fixture Dark", PALETTE_B, "Georgia", "Verdana")

    for n, (layout_no, shapes) in enumerate(SAMPLES, 1):
        parts[f"ppt/slides/slide{n}.xml"] = sample_slide(shapes, 36 if n == 2 else None)
        parts[f"ppt/slides/_rels/slide{n}.xml.rels"] = rels(
            [("slideLayout", f"../slideLayouts/slideLayout{layout_no}.xml")])

    pres_rels = [("slideMaster", "slideMasters/slideMaster1.xml"),
                 ("slideMaster", "slideMasters/slideMaster2.xml")]
    pres_rels += [("slide", f"slides/slide{n}.xml") for n in range(1, len(SAMPLES) + 1)]
    pres_rels += [("presProps", "presProps.xml"), ("viewProps", "viewProps.xml"),
                  ("theme", "theme/theme1.xml"), ("tableStyles", "tableStyles.xml")]
    parts["ppt/_rels/presentation.xml.rels"] = rels(pres_rels)
    sld_ids = "".join(f'<p:sldId id="{255 + n}" r:id="rId{2 + n}"/>' for n in range(1, len(SAMPLES) + 1))
    default_text = (
        '<p:defaultTextStyle><a:defPPr><a:defRPr lang="en-GB"/></a:defPPr>'
        '<a:lvl1pPr marL="0" algn="l" defTabSz="914400" rtl="0" eaLnBrk="1" latinLnBrk="0" '
        f'hangingPunct="1"><a:defRPr sz="1100" kern="1200">{scheme("tx1")}'
        '<a:latin typeface="+mn-lt"/><a:ea typeface="+mn-ea"/><a:cs typeface="+mn-cs"/></a:defRPr>'
        '</a:lvl1pPr></p:defaultTextStyle>')
    parts["ppt/presentation.xml"] = (
        HEAD + f'<p:presentation {NS} saveSubsetFonts="1">'
        '<p:sldMasterIdLst><p:sldMasterId id="2147483648" r:id="rId1"/>'
        f'<p:sldMasterId id="{dark_master_id}" r:id="rId2"/></p:sldMasterIdLst>'
        f'<p:sldIdLst>{sld_ids}</p:sldIdLst>'
        '<p:sldSz cx="12192000" cy="6858000"/><p:notesSz cx="6858000" cy="9144000"/>'
        f'{default_text}</p:presentation>')
    parts["ppt/presProps.xml"] = HEAD + f'<p:presentationPr {NS}/>'
    parts["ppt/viewProps.xml"] = (HEAD + f'<p:viewPr {NS}><p:normalViewPr><p:restoredLeft sz="15620"/>'
                                  '<p:restoredTop sz="94660"/></p:normalViewPr>'
                                  '<p:gridSpacing cx="76200" cy="76200"/></p:viewPr>')
    parts["ppt/tableStyles.xml"] = (
        HEAD + '<a:tblStyleLst xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
        'def="{5C22544A-7EE6-4342-B048-85BDC9FD1C3A}"/>')
    parts["docProps/core.xml"] = (
        HEAD + '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/'
        'core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" '
        'xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">'
        f'<dc:title>presentlib template fixture rev {rev}</dc:title><dc:creator>presentlib</dc:creator>'
        '<dcterms:created xsi:type="dcterms:W3CDTF">2026-12-22T00:00:00Z</dcterms:created>'
        '</cp:coreProperties>')
    parts["docProps/app.xml"] = (
        HEAD + '<Properties xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties">'
        '<Application>presentlib fixture</Application></Properties>')
    parts["_rels/.rels"] = (
        HEAD + '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f'<Relationship Id="rId1" Type="{REL}/officeDocument" Target="ppt/presentation.xml"/>'
        '<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/package/2006/relationships/'
        'metadata/core-properties" Target="docProps/core.xml"/>'
        f'<Relationship Id="rId3" Type="{REL}/extended-properties" Target="docProps/app.xml"/>'
        '</Relationships>')

    overrides = [("/ppt/presentation.xml", f"{CT}.template.main+xml"),
                 ("/ppt/presProps.xml", f"{CT}.presProps+xml"),
                 ("/ppt/viewProps.xml", f"{CT}.viewProps+xml"),
                 ("/ppt/tableStyles.xml", f"{CT}.tableStyles+xml"),
                 ("/docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml"),
                 ("/docProps/app.xml", "application/vnd.openxmlformats-officedocument.extended-properties+xml"),
                 ("/ppt/theme/theme1.xml", "application/vnd.openxmlformats-officedocument.theme+xml"),
                 ("/ppt/theme/theme2.xml", "application/vnd.openxmlformats-officedocument.theme+xml")]
    overrides += [(f"/ppt/slideMasters/slideMaster{m}.xml", f"{CT}.slideMaster+xml") for m in (1, 2)]
    overrides += [(f"/ppt/slideLayouts/slideLayout{i}.xml", f"{CT}.slideLayout+xml")
                  for i in range(1, len(layouts) + 1)]
    overrides += [(f"/ppt/slides/slide{n}.xml", f"{CT}.slide+xml") for n in range(1, len(SAMPLES) + 1)]
    parts["[Content_Types].xml"] = (
        HEAD + '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        + "".join(f'<Override PartName="{p}" ContentType="{t}"/>' for p, t in overrides) + "</Types>")
    return parts


def write(parts, path):
    order = ["[Content_Types].xml", "_rels/.rels"] + sorted(k for k in parts
                                                          if k not in ("[Content_Types].xml", "_rels/.rels"))
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zf:
        for name in order:
            info = zipfile.ZipInfo(name, date_time=(2026, 12, 22, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            zf.writestr(info, parts[name].encode("utf-8"))


def main():
    out = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent
    out.mkdir(parents=True, exist_ok=True)
    for rev in (1, 2):
        path = out / f"fixture-rev{rev}.potx"
        write(package(rev), path)
        print(f"wrote {path}")


if __name__ == "__main__":
    main()
