"""Native PowerPoint (.pptx) renderer using python-pptx + targeted OOXML."""

from __future__ import annotations

from pathlib import Path
from typing import Any

from lxml import etree
from pptx import Presentation
from pptx.chart.data import CategoryChartData
from pptx.dml.color import RGBColor
from pptx.enum.chart import XL_CHART_TYPE, XL_LEGEND_POSITION, XL_TICK_MARK
from pptx.enum.dml import MSO_LINE_DASH_STYLE
from pptx.enum.shapes import MSO_CONNECTOR, MSO_SHAPE
from pptx.enum.text import MSO_ANCHOR, PP_ALIGN
from pptx.oxml.ns import qn
from pptx.util import Pt

from .. import css as CSS
from .. import spec as S
from ..layout import Box, Engine, Placed
from ..richtext import Paragraph, Run
from ..textlayout import TStyle, resolve_style, run_face
from ..theme import Theme, get_theme
from ..units import emu

_SLIDE_SIZES: dict[str, tuple[float, float]] = {
    "16:9": (960.0, 540.0),
    "4:3": (720.0, 540.0),
    "16:10": (864.0, 540.0),
}

_HALIGN = {
    "left": PP_ALIGN.LEFT,
    "center": PP_ALIGN.CENTER,
    "right": PP_ALIGN.RIGHT,
    "justify": PP_ALIGN.JUSTIFY,
}

_VALIGN = {
    "top": MSO_ANCHOR.TOP,
    "middle": MSO_ANCHOR.MIDDLE,
    "bottom": MSO_ANCHOR.BOTTOM,
}

_SHAPE_MAP = {
    "rect": MSO_SHAPE.RECTANGLE,
    "rounded": MSO_SHAPE.ROUNDED_RECTANGLE,
    "ellipse": MSO_SHAPE.OVAL,
    "circle": MSO_SHAPE.OVAL,
    "chevron": MSO_SHAPE.CHEVRON,
    "pentagon": MSO_SHAPE.PENTAGON,
    "arrow": MSO_SHAPE.RIGHT_ARROW,
    "triangle": MSO_SHAPE.ISOSCELES_TRIANGLE,
    "diamond": MSO_SHAPE.DIAMOND,
}

_CHART_TYPE_MAP = {
    "bar": XL_CHART_TYPE.BAR_CLUSTERED,
    "column": XL_CHART_TYPE.COLUMN_CLUSTERED,
    "stacked_bar": XL_CHART_TYPE.BAR_STACKED,
    "stacked_column": XL_CHART_TYPE.COLUMN_STACKED,
    "stacked_bar_100": XL_CHART_TYPE.BAR_STACKED_100,
    "stacked_column_100": XL_CHART_TYPE.COLUMN_STACKED_100,
    "line": XL_CHART_TYPE.LINE,
    "area": XL_CHART_TYPE.AREA,
    "pie": XL_CHART_TYPE.PIE,
    "doughnut": XL_CHART_TYPE.DOUGHNUT,
}

_LEGEND_POS = {
    "top": XL_LEGEND_POSITION.TOP,
    "bottom": XL_LEGEND_POSITION.BOTTOM,
    "left": XL_LEGEND_POSITION.LEFT,
    "right": XL_LEGEND_POSITION.RIGHT,
}


def _rgb(theme: Theme, token: str | None) -> RGBColor | None:
    h = theme.color(token)
    return RGBColor.from_string(h) if h else None


def _slide_dimensions(deck: S.Deck) -> tuple[float, float]:
    if isinstance(deck.size, str):
        return _SLIDE_SIZES[deck.size]
    return float(deck.size[0]), float(deck.size[1])


def _load_stylesheet(deck: S.Deck, base: Path, extra_css: list[str | Path] | None = None) -> CSS.Stylesheet:
    ss = CSS.Stylesheet()
    sources: list[str | Path] = []
    if deck.css:
        sources.extend([deck.css] if isinstance(deck.css, str) else list(deck.css))
    if extra_css:
        sources.extend(extra_css)
    for src in sources:
        if isinstance(src, Path):
            ss.add_css(src.read_text(encoding="utf-8"))
        elif "\n" not in src and "{" not in src and (base / src).is_file():
            ss.add_css((base / src).read_text(encoding="utf-8"))
        else:
            ss.add_css(src)
    if deck.styles:
        ss.add_dict(deck.styles)
    return ss


def lint_deck(
    deck: S.Deck,
    base_dir: str | Path | None = None,
    css_files: list[str | Path] | None = None,
) -> list[str]:
    """Run layout and return any overflow or out-of-bounds warnings."""
    base = Path(base_dir or ".")
    theme = get_theme(deck.theme)
    slide_size = _slide_dimensions(deck)
    stylesheet = _load_stylesheet(deck, base, css_files)
    warnings: list[str] = []
    for i, slide_spec in enumerate(deck.slides, 1):
        eng = Engine(theme, base_dir=base, slide_size=slide_size, stylesheet=stylesheet)
        eng.layout_slide(slide_spec)
        for w in eng.warnings:
            warnings.append(f"Slide {i}: {w}")
    return warnings


def render_deck(
    deck: S.Deck,
    path: str | Path,
    base_dir: str | Path | None = None,
    strict: bool = False,
    css_files: list[str | Path] | None = None,
) -> list[str]:
    """Render a ``Deck`` to a native ``.pptx`` file and return layout warnings."""
    out_path = Path(path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    base = Path(base_dir) if base_dir is not None else out_path.parent

    theme = get_theme(deck.theme)
    w_pt, h_pt = _slide_dimensions(deck)
    stylesheet = _load_stylesheet(deck, base, css_files)

    prs = Presentation()
    prs.slide_width = emu(w_pt)
    prs.slide_height = emu(h_pt)
    if deck.title:
        prs.core_properties.title = deck.title

    blank_layout = prs.slide_layouts[6]
    all_warnings: list[str] = []

    for idx, slide_spec in enumerate(deck.slides, 1):
        eng = Engine(theme, base_dir=base, slide_size=(w_pt, h_pt), stylesheet=stylesheet)
        placed = eng.layout_slide(slide_spec)
        for w in eng.warnings:
            all_warnings.append(f"Slide {idx}: {w}")

        slide = prs.slides.add_slide(blank_layout)
        bg_hex = theme.color(slide_spec.background or theme.background)
        if bg_hex:
            bg_fill = slide.background.fill
            bg_fill.solid()
            bg_fill.fore_color.rgb = RGBColor.from_string(bg_hex)

        if slide_spec.notes:
            slide.notes_slide.notes_text_frame.text = slide_spec.notes

        for item in placed:
            _render_placed(slide, item, eng, theme)

    if strict and all_warnings:
        raise ValueError("Layout warnings in strict mode:\n" + "\n".join(all_warnings))

    prs.save(str(out_path))
    return all_warnings


def _render_placed(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    kind = item.node.type
    fn = _RENDERERS.get(kind)
    if fn is not None:
        fn(slide, item, eng, theme)


def _apply_fill_line(
    shp,
    theme: Theme,
    fill_tok: Any,
    line_tok: str | None,
    line_width: float | None,
    cs: CSS.ComputedStyle | None = None,
) -> None:
    import math

    shp.shadow.inherit = False
    spPr = shp._element.spPr
    for el in spPr.findall(qn("a:effectLst")):
        spPr.remove(el)
    eff_lst = etree.SubElement(spPr, qn("a:effectLst"))
    style_el = shp._element.find(qn("p:style"))
    if style_el is not None:
        eff_ref = style_el.find(qn("a:effectRef"))
        if eff_ref is not None:
            eff_ref.set("idx", "0")

    opacity = cs.opacity if cs is not None else 1.0

    # Fill (gradient or solid)
    bg = cs.background if (cs is not None and isinstance(cs.background, CSS.Gradient)) else fill_tok
    if isinstance(bg, CSS.Gradient):
        for tag in ("a:noFill", "a:solidFill", "a:gradFill"):
            for existing in spPr.findall(qn(tag)):
                spPr.remove(existing)
        gf = etree.SubElement(spPr, qn("a:gradFill"))
        gs_lst = etree.SubElement(gf, qn("a:gsLst"))
        for stop in bg.stops:
            gs = etree.SubElement(gs_lst, qn("a:gs"))
            gs.set("pos", str(int(round(stop.pos * 100000))))
            srgb = etree.SubElement(gs, qn("a:srgbClr"))
            srgb.set("val", theme.color(stop.color) or "000000")
            if opacity < 1.0:
                al = etree.SubElement(srgb, qn("a:alpha"))
                al.set("val", str(int(round(opacity * 100000))))
        lin = etree.SubElement(gf, qn("a:lin"))
        ooxml_deg = (bg.angle - 90.0) % 360.0
        lin.set("ang", str(int(round(ooxml_deg * 60000))))
        lin.set("scaled", "1")
    else:
        fill_rgb = _rgb(theme, bg)
        if fill_rgb is not None:
            shp.fill.solid()
            shp.fill.fore_color.rgb = fill_rgb
            if opacity < 1.0:
                sf = spPr.find(qn("a:solidFill"))
                if sf is not None:
                    srgb = sf.find(qn("a:srgbClr"))
                    if srgb is not None:
                        al = etree.SubElement(srgb, qn("a:alpha"))
                        al.set("val", str(int(round(opacity * 100000))))
        else:
            shp.fill.background()

    # Line / Border
    b_style = cs.border_style if cs is not None else "solid"
    line_rgb = _rgb(theme, line_tok) if b_style != "none" else None
    if line_rgb is not None:
        shp.line.color.rgb = line_rgb
        shp.line.width = Pt(line_width if line_width is not None else 0.75)
        if b_style == "dashed":
            shp.line.dash_style = MSO_LINE_DASH_STYLE.DASH
        elif b_style == "dotted":
            shp.line.dash_style = MSO_LINE_DASH_STYLE.ROUND_DOT
    else:
        shp.line.fill.background()

    # Box shadow -> a:outerShdw
    if cs is not None and cs.box_shadow is not None:
        sh = cs.box_shadow
        dist = math.hypot(sh.x, sh.y)
        ang = (math.degrees(math.atan2(sh.y, sh.x)) + 360.0) % 360.0
        os = etree.SubElement(eff_lst, qn("a:outerShdw"))
        os.set("blurRad", str(emu(max(0.0, sh.blur))))
        os.set("dist", str(emu(dist)))
        os.set("dir", str(int(round(ang * 60000))))
        os.set("algn", "ctr")
        os.set("rotWithShape", "0")
        srgb = etree.SubElement(os, qn("a:srgbClr"))
        srgb.set("val", theme.color(sh.color) or "000000")
        al = etree.SubElement(srgb, qn("a:alpha"))
        al.set("val", str(int(round(sh.alpha * 100000))))

    if cs is not None and cs.rotate:
        shp.rotation = cs.rotate


def _populate_paragraphs(
    tf,
    paragraphs: list[Paragraph],
    ts: TStyle,
    theme: Theme,
    size_override: float | None = None,
    space_after_override: float | None = None,
) -> None:
    for pi, para in enumerate(paragraphs):
        p = tf.paragraphs[0] if pi == 0 else tf.add_paragraph()
        p.alignment = _HALIGN.get(ts.align, PP_ALIGN.LEFT)
        if ts.line_spacing != 1.0:
            p.line_spacing = ts.line_spacing
        sa = space_after_override if space_after_override is not None else ts.space_after
        if sa and pi < len(paragraphs) - 1:
            p.space_after = Pt(sa)

        for run in para:
            r = p.add_run()
            r.text = run.text
            typeface, bold, italic, rsize = run_face(theme, ts, run)
            if size_override is not None and run.size is None:
                rsize = size_override
            r.font.name = typeface
            r.font.bold = bold
            r.font.italic = italic
            r.font.size = Pt(rsize)
            c_rgb = _rgb(theme, run.color or ts.color)
            if c_rgb is not None:
                r.font.color.rgb = c_rgb
            if run.underline is not None:
                r.font.underline = run.underline
            if run.link:
                r.hyperlink.address = run.link
            if run.baseline in ("super", "sub"):
                rPr = r._r.get_or_add_rPr()
                rPr.set("baseline", "30000" if run.baseline == "super" else "-25000")


def _configure_tf(tf, padding: tuple[float, float, float, float], valign: str, wrap: bool) -> None:
    pt, pr, pb, pl = padding
    tf.word_wrap = wrap
    tf.vertical_anchor = _VALIGN.get(valign, MSO_ANCHOR.TOP)
    tf.margin_top = emu(pt)
    tf.margin_right = emu(pr)
    tf.margin_bottom = emu(pb)
    tf.margin_left = emu(pl)


def _render_text(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Text = item.node
    box = item.box
    cs = item.style
    ts = item.data.get("ts") or resolve_style(theme, n, None)
    size_override = item.data.get("size")
    padding = eng.padding(n)

    fill_tok = n.fill or (cs.background if cs else None)
    line_tok = n.line or (cs.border_color if cs and cs.border_width > 0 else None)
    lw = n.line_width or (cs.border_width if cs and cs.border_width > 0 else None)
    rad = n.radius if n.radius is not None else (cs.border_radius if cs else 0.0)
    has_shadow = bool(cs and cs.box_shadow is not None)

    if fill_tok or line_tok or has_shadow:
        kind = MSO_SHAPE.ROUNDED_RECTANGLE if rad else MSO_SHAPE.RECTANGLE
        shp = slide.shapes.add_shape(kind, emu(box.x), emu(box.y), emu(box.w), emu(box.h))
        _apply_fill_line(shp, theme, fill_tok, line_tok, lw, cs=cs)
        if rad and min(box.w, box.h) > 0:
            shp.adjustments[0] = min(0.5, rad / min(box.w, box.h))
    else:
        shp = slide.shapes.add_textbox(emu(box.x), emu(box.y), emu(box.w), emu(box.h))
        if cs and cs.rotate:
            shp.rotation = cs.rotate

    tf = shp.text_frame
    _configure_tf(tf, padding, ts.valign, n.wrap)
    paras = eng.paragraphs(n.text, n.markup)
    _populate_paragraphs(tf, paras, ts, theme, size_override=size_override)


def _render_bullets(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Bullets = item.node
    box = item.box
    ts = item.data.get("ts") or resolve_style(theme, n, "body")
    padding = eng.padding(n)

    shp = slide.shapes.add_textbox(emu(box.x), emu(box.y), emu(box.w), emu(box.h))
    tf = shp.text_frame
    _configure_tf(tf, padding, ts.valign, True)

    flat = eng._bullet_paras(n)
    gap = eng.item_gap(n, ts)
    marker_char = {"bullet": "•", "dash": "–"}.get(n.marker, n.marker)

    for pi, (level, text) in enumerate(flat):
        p = tf.paragraphs[0] if pi == 0 else tf.add_paragraph()
        p.alignment = _HALIGN.get(ts.align, PP_ALIGN.LEFT)
        p.level = level
        if ts.line_spacing != 1.0:
            p.line_spacing = ts.line_spacing
        if gap and pi < len(flat) - 1:
            p.space_after = Pt(gap)

        pPr = p._p.get_or_add_pPr()
        if n.marker != "none":
            mar_l = emu(n.indent * (level + 1))
            hang = -emu(n.indent * 0.75)
            pPr.set("marL", str(mar_l))
            pPr.set("indent", str(hang))
            if n.marker == "number":
                bu = etree.SubElement(pPr, qn("a:buAutoNum"))
                bu.set("type", "arabicPeriod")
            else:
                bu = etree.SubElement(pPr, qn("a:buChar"))
                bu.set("char", marker_char[:1] if marker_char else "•")
        else:
            pPr.set("marL", str(emu(n.indent * level)))

        paras = eng.paragraphs(text, n.markup)
        runs = paras[0] if paras else [Run("")]
        for run in runs:
            r = p.add_run()
            r.text = run.text
            typeface, bold, italic, rsize = run_face(theme, ts, run)
            r.font.name = typeface
            r.font.bold = bold
            r.font.italic = italic
            r.font.size = Pt(rsize)
            c_rgb = _rgb(theme, run.color or ts.color)
            if c_rgb is not None:
                r.font.color.rgb = c_rgb
            if run.link:
                r.hyperlink.address = run.link


def _render_shape(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Shape = item.node
    box = item.box

    if n.shape == "line":
        y_mid = box.y + box.h / 2
        conn = slide.shapes.add_connector(
            MSO_CONNECTOR.STRAIGHT,
            emu(box.x),
            emu(y_mid),
            emu(box.right),
            emu(y_mid),
        )
        c_rgb = _rgb(theme, n.line or n.fill or "border")
        if c_rgb is not None:
            conn.line.color.rgb = c_rgb
        conn.line.width = Pt(n.line_width or 1.0)
        return

    cs = item.style
    mso = _SHAPE_MAP[n.shape]
    shp = slide.shapes.add_shape(mso, emu(box.x), emu(box.y), emu(box.w), emu(box.h))
    fill_tok = n.fill if "fill" in getattr(n, "model_fields_set", set()) else (cs.background if cs and cs.background is not None else n.fill)
    line_tok = n.line if "line" in getattr(n, "model_fields_set", set()) else (cs.border_color if cs and cs.border_width > 0 else n.line)
    lw = n.line_width or (cs.border_width if cs and cs.border_width > 0 else None)
    rad = n.radius if n.radius is not None else (cs.border_radius if cs else 0.0)
    _apply_fill_line(shp, theme, fill_tok, line_tok, lw, cs=cs)

    if n.shape == "rounded" and rad and min(box.w, box.h) > 0:
        shp.adjustments[0] = min(0.5, rad / min(box.w, box.h))
    elif "adj" in item.data and len(shp.adjustments) > 0:
        shp.adjustments[0] = item.data["adj"]

    if n.text not in (None, ""):
        ts = resolve_style(theme, n, None, align="center", valign="middle")
        padding = eng.padding(n) if n.padding is not None else (4.0, 6.0, 4.0, 6.0)
        wrap = not item.data.get("single_line", False)
        _configure_tf(shp.text_frame, padding, ts.valign, wrap)
        _populate_paragraphs(shp.text_frame, eng.paragraphs(n.text, n.markup), ts, theme)


def _render_divider(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Divider = item.node
    box = item.box
    horiz = n.orientation == "horizontal" or (n.orientation == "auto" and box.w >= box.h)
    if horiz:
        y = box.y + box.h / 2
        x1, y1, x2, y2 = box.x, y, box.right, y
    else:
        x = box.x + box.w / 2
        x1, y1, x2, y2 = x, box.y, x, box.bottom

    conn = slide.shapes.add_connector(MSO_CONNECTOR.STRAIGHT, emu(x1), emu(y1), emu(x2), emu(y2))
    c_rgb = _rgb(theme, n.color)
    if c_rgb is not None:
        conn.line.color.rgb = c_rgb
    conn.line.width = Pt(n.thickness)
    if n.dash:
        conn.line.dash_style = MSO_LINE_DASH_STYLE.DASH


def _render_image(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Image = item.node
    box = item.box
    img_path = eng.resolve_path(n.src)
    iw, ih = eng.image_size(n)

    if n.fit == "stretch" or iw <= 0 or ih <= 0:
        x, y, w, h = box.x, box.y, box.w, box.h
    elif n.fit == "contain":
        s = min(box.w / iw, box.h / ih) if box.w > 0 and box.h > 0 else 1.0
        w, h = iw * s, ih * s
        dx = {"left": 0.0, "center": (box.w - w) / 2, "right": box.w - w}[n.halign]
        dy = {"top": 0.0, "middle": (box.h - h) / 2, "bottom": box.h - h}[n.valign]
        x, y = box.x + dx, box.y + dy
    else:
        # cover: fill box and crop excess
        x, y, w, h = box.x, box.y, box.w, box.h

    pic = slide.shapes.add_picture(str(img_path), emu(x), emu(y), emu(w), emu(h))
    if n.fit == "cover" and iw > 0 and ih > 0 and box.w > 0 and box.h > 0:
        box_ar = box.w / box.h
        img_ar = iw / ih
        if img_ar > box_ar:
            crop = (1.0 - box_ar / img_ar) / 2.0
            pic.crop_left = crop
            pic.crop_right = crop
        elif img_ar < box_ar:
            crop = (1.0 - img_ar / box_ar) / 2.0
            pic.crop_top = crop
            pic.crop_bottom = crop

    if n.line or (item.style and item.style.border_color and item.style.border_width > 0):
        line_tok = n.line or item.style.border_color
        lw = n.line_width or item.style.border_width or 0.75
        c_rgb = _rgb(theme, line_tok)
        if c_rgb is not None:
            pic.line.color.rgb = c_rgb
            pic.line.width = Pt(lw)

    cs = item.style
    rad = n.radius if n.radius is not None else (cs.border_radius if cs else 0.0)
    if rad and min(w, h) > 0:
        spPr = pic._element.spPr
        for el in spPr.findall(qn("a:prstGeom")):
            spPr.remove(el)
        is_circle = rad >= min(w, h) / 2.0 - 0.5
        prst = etree.SubElement(spPr, qn("a:prstGeom"))
        prst.set("prst", "ellipse" if is_circle else "roundRect")
        avLst = etree.SubElement(prst, qn("a:avLst"))
        if not is_circle:
            gd = etree.SubElement(avLst, qn("a:gd"))
            gd.set("name", "adj")
            gd.set("fmla", f"val {int(round(min(0.5, rad / min(w, h)) * 100000))}")
    if cs and cs.rotate:
        pic.rotation = cs.rotate


def _set_cell_border(cell, side: str, rgb_hex: str | None, width_pt: float) -> None:
    tcPr = cell._tc.get_or_add_tcPr()
    tag = qn(f"a:ln{side}")
    for existing in tcPr.findall(tag):
        tcPr.remove(existing)
    ln = etree.SubElement(tcPr, tag)
    if rgb_hex is None:
        etree.SubElement(ln, qn("a:noFill"))
        return
    ln.set("w", str(emu(width_pt)))
    ln.set("cap", "flat")
    ln.set("cmpd", "sng")
    ln.set("algn", "ctr")
    solid = etree.SubElement(ln, qn("a:solidFill"))
    srgb = etree.SubElement(solid, qn("a:srgbClr"))
    srgb.set("val", rgb_hex)


def _render_table(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Table = item.node
    box = item.box
    cols = eng.table_columns(n)
    ncols = len(cols)
    has_header = any(c.header not in (None, "") for c in cols)
    nrows = len(n.rows) + (1 if has_header else 0)
    if nrows == 0 or ncols == 0:
        return

    tbl_shape = slide.shapes.add_table(nrows, ncols, emu(box.x), emu(box.y), emu(box.w), emu(box.h))
    tbl = tbl_shape.table
    tbl.first_row = has_header
    tbl.horz_banding = False

    col_ws = eng.table_widths(n, box.w)
    for ci, cw in enumerate(col_ws):
        tbl.columns[ci].width = emu(cw)

    from ..units import spacing

    pt, pr, pb, pl = spacing(n.cell_padding, box.w, box.h)
    cg = n.column_gap / 2.0
    border_hex = theme.color(n.border_color)

    row_hs = eng.table_row_heights(n, col_ws)
    tot_rh = sum(row_hs)
    if tot_rh > 0 and box.h > tot_rh + 0.5:
        extra_per_row = (box.h - tot_rh) / len(row_hs)
        row_hs = [h + extra_per_row for h in row_hs]
    for ri, rh in enumerate(row_hs):
        if ri < len(tbl.rows):
            tbl.rows[ri].height = emu(rh)

    def fill_cell(ri: int, ci: int, text: Any, is_header: bool) -> None:
        cell = tbl.cell(ri, ci)
        cell.vertical_anchor = _VALIGN.get(n.valign, MSO_ANCHOR.MIDDLE)
        cell.margin_top = emu(pt)
        cell.margin_right = emu(pr + (cg if ci < ncols - 1 else 0.0))
        cell.margin_bottom = emu(pb)
        cell.margin_left = emu(pl + (cg if ci > 0 else 0.0))

        fill_tok = n.header_fill if is_header else (n.zebra if (n.zebra and (ri - (1 if has_header else 0)) % 2 == 1) else n.fill)
        fill_rgb = _rgb(theme, fill_tok)
        if fill_rgb is not None:
            cell.fill.solid()
            cell.fill.fore_color.rgb = fill_rgb
        else:
            cell.fill.background()

        ts = TStyle(
            size=n.header_size or n.size if is_header else n.size,
            weight=n.header_weight if is_header else n.weight,
            font=n.font or ("heading" if is_header else "body"),
            color=n.header_color if is_header else n.color,
            italic=False,
            align=cols[ci].align,
            valign=n.valign,
            line_spacing=n.line_spacing,
            space_after=n.space_after,
        )
        _populate_paragraphs(cell.text_frame, eng.paragraphs(text, True), ts, theme)

        if n.borders == "none":
            for side in ("L", "R", "T", "B"):
                _set_cell_border(cell, side, None, n.border_width)
        elif n.borders == "all":
            for side in ("L", "R", "T", "B"):
                _set_cell_border(cell, side, border_hex, n.border_width)
        elif n.borders == "horizontal":
            _set_cell_border(cell, "L", None, n.border_width)
            _set_cell_border(cell, "R", None, n.border_width)
            top_hex = border_hex if (is_header or ri > 0) else None
            _set_cell_border(cell, "T", top_hex, n.border_width)
            _set_cell_border(cell, "B", border_hex, n.border_width)
        elif n.borders == "body":
            _set_cell_border(cell, "L", None, n.border_width)
            _set_cell_border(cell, "R", None, n.border_width)
            _set_cell_border(cell, "T", None, n.border_width)
            _set_cell_border(cell, "B", border_hex if (is_header or ri == nrows - 1) else None, n.border_width)

    row_offset = 0
    if has_header:
        for ci, col in enumerate(cols):
            fill_cell(0, ci, col.header, True)
        row_offset = 1

    for ri, row in enumerate(n.rows):
        for ci in range(ncols):
            val = row[ci] if ci < len(row) else ""
            fill_cell(ri + row_offset, ci, val, False)


def _set_transparent_chart_spPr(parent_el) -> None:
    for existing in parent_el.findall(qn("c:spPr")):
        parent_el.remove(existing)
    spPr = etree.SubElement(parent_el, qn("c:spPr"))
    etree.SubElement(spPr, qn("a:noFill"))
    ln = etree.SubElement(spPr, qn("a:ln"))
    etree.SubElement(ln, qn("a:noFill"))


def _set_plot_manual_layout(plot_area_el, rect: tuple[float, float, float, float]) -> None:
    x, y, w, h = rect
    for existing in plot_area_el.findall(qn("c:layout")):
        plot_area_el.remove(existing)
    layout_el = etree.Element(qn("c:layout"))
    ml = etree.SubElement(layout_el, qn("c:manualLayout"))
    etree.SubElement(ml, qn("c:layoutTarget")).set("val", "inner")
    etree.SubElement(ml, qn("c:xMode")).set("val", "edge")
    etree.SubElement(ml, qn("c:yMode")).set("val", "edge")
    etree.SubElement(ml, qn("c:x")).set("val", f"{x:.6f}")
    etree.SubElement(ml, qn("c:y")).set("val", f"{y:.6f}")
    etree.SubElement(ml, qn("c:w")).set("val", f"{w:.6f}")
    etree.SubElement(ml, qn("c:h")).set("val", f"{h:.6f}")
    # c:layout must be the first child of c:plotArea per OOXML schema
    plot_area_el.insert(0, layout_el)


def _insert_series_dlbls(
    ser_el,
    *,
    show_val: bool,
    num_fmt: str | None,
    font_size_pt: float,
    bold: bool,
    rgb_hex: str | None,
    delete_indices: list[int],
) -> None:
    for existing in ser_el.findall(qn("c:dLbls")):
        ser_el.remove(existing)
    dlbls = etree.Element(qn("c:dLbls"))
    if show_val:
        for idx in delete_indices:
            dl = etree.SubElement(dlbls, qn("c:dLbl"))
            etree.SubElement(dl, qn("c:idx")).set("val", str(idx))
            etree.SubElement(dl, qn("c:delete")).set("val", "1")
        if num_fmt:
            nf = etree.SubElement(dlbls, qn("c:numFmt"))
            nf.set("formatCode", num_fmt)
            nf.set("sourceLinked", "0")
        txPr = etree.SubElement(dlbls, qn("c:txPr"))
        etree.SubElement(txPr, qn("a:bodyPr"))
        etree.SubElement(txPr, qn("a:lstStyle"))
        p = etree.SubElement(txPr, qn("a:p"))
        pPr = etree.SubElement(p, qn("a:pPr"))
        defRPr = etree.SubElement(pPr, qn("a:defRPr"))
        defRPr.set("sz", str(int(round(font_size_pt * 100))))
        defRPr.set("b", "1" if bold else "0")
        if rgb_hex:
            sf = etree.SubElement(defRPr, qn("a:solidFill"))
            etree.SubElement(sf, qn("a:srgbClr")).set("val", rgb_hex)
        etree.SubElement(p, qn("a:endParaRPr"))
    etree.SubElement(dlbls, qn("c:showLegendKey")).set("val", "0")
    etree.SubElement(dlbls, qn("c:showVal")).set("val", "1" if show_val else "0")
    etree.SubElement(dlbls, qn("c:showCatName")).set("val", "0")
    etree.SubElement(dlbls, qn("c:showSerName")).set("val", "0")
    etree.SubElement(dlbls, qn("c:showPercent")).set("val", "0")
    etree.SubElement(dlbls, qn("c:showBubbleSize")).set("val", "0")

    # Insert right before c:cat or c:val (valid in CT_BarSer & CT_PieSer)
    anchor = ser_el.find(qn("c:cat"))
    if anchor is None:
        anchor = ser_el.find(qn("c:val"))
    if anchor is not None:
        ser_el.insert(list(ser_el).index(anchor), dlbls)
    else:
        ser_el.append(dlbls)


def _render_chart(slide, item: Placed, eng: Engine, theme: Theme) -> None:
    n: S.Chart = item.node
    box = item.box

    chart_data = CategoryChartData()
    chart_data.categories = n.categories
    for s in n.series:
        chart_data.add_series(s.name, s.values)

    chart_type = _CHART_TYPE_MAP[n.kind]
    if n.kind == "line" and n.markers:
        chart_type = XL_CHART_TYPE.LINE_MARKERS

    frame = slide.shapes.add_chart(chart_type, emu(box.x), emu(box.y), emu(box.w), emu(box.h), chart_data)
    chart = frame.chart
    chart.has_title = False

    # Clean chrome: no rounded corners, transparent chartSpace & plotArea
    chart_space = chart._chartSpace
    rc = chart_space.find(qn("c:roundedCorners"))
    if rc is None:
        rc = etree.Element(qn("c:roundedCorners"))
        chart_space.insert(0, rc)
    rc.set("val", "0")
    _set_transparent_chart_spPr(chart_space)
    chart_el = chart_space.find(qn("c:chart"))
    plot_area_el = chart_el.find(qn("c:plotArea")) if chart_el is not None else None
    if plot_area_el is not None:
        _set_transparent_chart_spPr(plot_area_el)
        if n.plot_area is not None:
            _set_plot_manual_layout(plot_area_el, n.plot_area)

    if n.legend == "none":
        chart.has_legend = False
    else:
        chart.has_legend = True
        chart.legend.position = _LEGEND_POS[n.legend]
        chart.legend.include_in_layout = False
        chart.legend.font.size = Pt(n.font_size)
        txt_rgb = _rgb(theme, n.text_color or "muted")
        if txt_rgb:
            chart.legend.font.color.rgb = txt_rgb

    plot = chart.plots[0]
    is_pie_like = n.kind in ("pie", "doughnut")
    if not is_pie_like:
        if hasattr(plot, "gap_width"):
            plot.gap_width = n.gap_width
        if n.overlap is not None and hasattr(plot, "overlap"):
            plot.overlap = n.overlap

    if n.kind == "doughnut":
        doughnut_el = plot._element
        hole_el = doughnut_el.find(qn("c:holeSize"))
        if hole_el is None:
            hole_el = etree.SubElement(doughnut_el, qn("c:holeSize"))
        hole_el.set("val", str(int(round(n.hole))))

        ang_el = doughnut_el.find(qn("c:firstSliceAng"))
        if ang_el is None:
            ang_el = etree.SubElement(doughnut_el, qn("c:firstSliceAng"))
        ang_el.set("val", str(int(round(n.first_angle))))

    # Series & per-point colours
    for si, s_spec in enumerate(n.series):
        if si >= len(plot.series):
            break
        ser = plot.series[si]
        if n.kind == "line":
            ser.smooth = n.smooth
            c_rgb = _rgb(theme, s_spec.color or theme.series_color(si))
            if c_rgb:
                ser.format.line.color.rgb = c_rgb
                ser.format.line.width = Pt(n.line_width)
        elif not is_pie_like:
            c_rgb = _rgb(theme, s_spec.color or theme.series_color(si))
            if c_rgb:
                ser.format.fill.solid()
                ser.format.fill.fore_color.rgb = c_rgb

        if s_spec.point_colors:
            for pi, p_tok in enumerate(s_spec.point_colors):
                if pi < len(ser.points):
                    p_rgb = _rgb(theme, p_tok)
                    if p_rgb:
                        ser.points[pi].format.fill.solid()
                        ser.points[pi].format.fill.fore_color.rgb = p_rgb
                        ser.points[pi].format.line.fill.background()

    # Data labels (per-series when any series overrides or min_label_fraction is set)
    use_per_series = (
        not is_pie_like
        and (
            any(s.show_values is not None or s.label_color is not None for s in n.series)
            or n.min_label_fraction is not None
        )
    )
    if use_per_series:
        plot.has_data_labels = False
        ncats = len(n.categories)
        cat_totals = [
            sum(abs(float(s.values[ci])) for s in n.series if ci < len(s.values) and s.values[ci] is not None)
            for ci in range(ncats)
        ]
        nf_base = n.number_format
        if nf_base:
            nf = nf_base if ";" in nf_base else f"{nf_base};-{nf_base};;"
        else:
            nf = "General;-General;;"
        lsize = n.label_size or n.font_size
        for si, s_spec in enumerate(n.series):
            if si >= len(plot.series):
                break
            show_s = n.show_values if s_spec.show_values is None else s_spec.show_values
            col_tok = s_spec.label_color or n.label_color or "text"
            col_hex = theme.color(col_tok)
            del_idxs: list[int] = []
            if show_s:
                for ci, val in enumerate(s_spec.values):
                    if val is None or val <= 0:
                        del_idxs.append(ci)
                    elif n.min_label_fraction is not None and ci < len(cat_totals) and cat_totals[ci] > 0:
                        if abs(float(val)) / cat_totals[ci] < n.min_label_fraction:
                            del_idxs.append(ci)
            _insert_series_dlbls(
                plot.series[si]._element,
                show_val=bool(show_s),
                num_fmt=nf,
                font_size_pt=lsize,
                bold=n.label_bold,
                rgb_hex=col_hex,
                delete_indices=del_idxs,
            )
    elif n.show_values:
        plot.has_data_labels = True
        dl = plot.data_labels
        dl.show_value = True
        dl.show_category_name = False
        dl.show_series_name = False
        dl.font.size = Pt(n.label_size or n.font_size)
        dl.font.bold = n.label_bold
        l_rgb = _rgb(theme, n.label_color or ("white" if is_pie_like else "text"))
        if l_rgb:
            dl.font.color.rgb = l_rgb
        if n.number_format:
            nf = n.number_format
            if not is_pie_like and ";" not in nf:
                nf = f"{nf};-{nf};;"
            dl.number_format = nf
            dl.number_format_is_linked = False
        elif not is_pie_like:
            dl.number_format = "General;-General;;"
            dl.number_format_is_linked = False
    else:
        plot.has_data_labels = False

    # Axes styling
    if not is_pie_like:
        txt_rgb = _rgb(theme, n.text_color or "muted")
        for axis_attr in ("category_axis", "value_axis"):
            if not hasattr(chart, axis_attr):
                continue
            ax = getattr(chart, axis_attr)
            vis = n.axes if (axis_attr == "category_axis" or n.value_axis is None) else n.value_axis
            ax.visible = vis
            ax.has_major_gridlines = n.gridlines and axis_attr == "value_axis"
            if axis_attr == "category_axis" and n.reverse_categories:
                ax.reverse_order = True
            if vis:
                ax.tick_labels.font.size = Pt(n.font_size)
                if txt_rgb:
                    ax.tick_labels.font.color.rgb = txt_rgb
                if n.value_axis is False:
                    ax.major_tick_mark = XL_TICK_MARK.NONE
                    ax.format.line.fill.background()


_RENDERERS = {
    "text": _render_text,
    "bullets": _render_bullets,
    "shape": _render_shape,
    "divider": _render_divider,
    "image": _render_image,
    "table": _render_table,
    "chart": _render_chart,
}
