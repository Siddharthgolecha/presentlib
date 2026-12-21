//! Exact vector SVG renderer driven by the shared `SmartArtLayoutResult`.
//!
//! Supports QuickStyle gradients & drop shadows, clipped base64 images, and rich inline `<tspan>`
//! formatting (`<b>`, `<i>`, `<u>`, `<span color>`, `<a href>`).

use std::path::Path;

use presentlib_ir::{
    AssetSource, Color, FontResolver, HAlign, RichSpan, SmartArtSpec, Theme, VAlign,
};

use crate::layout::{
    DiagramAddress, DiagramConnector, DiagramGeom, DiagramImage, DiagramShape, SmartArtLayoutResult,
};
use presentlib_ir::text::xml_escape;

/// Parameters for rendering a laid-out SmartArt graphic into SVG.
#[derive(Debug, Clone, Copy)]
pub struct SmartArtSvgParams<'a> {
    pub spec: &'a SmartArtSpec,
    pub layout: &'a SmartArtLayoutResult,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub base_dir: Option<&'a Path>,
    /// Where images come from. A provider takes precedence over `base_dir`; the default reads the
    /// filesystem relative to `base_dir`.
    pub assets: AssetSource<'a>,
    /// When set, `font-family` becomes the resolver's stack `resolved, requested, generic`.
    pub font_resolver: Option<&'a dyn FontResolver>,
    pub theme: &'a Theme,
}

impl<'a> SmartArtSvgParams<'a> {
    fn asset_source(&self) -> AssetSource<'a> {
        match self.assets {
            AssetSource::Provider(_) => self.assets,
            AssetSource::Dir(dir) => AssetSource::Dir(self.base_dir.or(dir)),
        }
    }
}

/// Render a laid-out SmartArt graphic into SVG elements positioned at `(x, y)`.
pub fn render_smartart_svg_with_params(
    params: &SmartArtSvgParams<'_>,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    render_smartart_svg_bounded(params, defs, def_counter, out, false, usize::MAX);
}

pub fn render_animated_smartart_svg(
    params: &SmartArtSvgParams<'_>,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    render_smartart_svg_bounded(params, defs, def_counter, out, true, usize::MAX);
}

/// Stop emitting after the combined output and definitions pass the caller's byte limit.
pub fn render_smartart_svg_bounded(
    params: &SmartArtSvgParams<'_>,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
    addressable: bool,
    byte_limit: usize,
) {
    out.push_str(&format!(
        "  <g class=\"presentlib-smartart\" data-smartart=\"{}\" transform=\"translate({:.2},{:.2})\">\n",
        xml_escape(params.spec.kind.as_str()),
        params.x,
        params.y,
    ));

    for conn in &params.layout.connectors {
        if out.len().saturating_add(defs.len()) > byte_limit {
            break;
        }
        let marked = open_build_mark(out, addressable, conn.animation_address);
        render_connector_svg(conn, out);
        if marked {
            out.push_str("</g>");
        }
    }

    // Pass 1: shape geometries & clipped images
    for sh in &params.layout.shapes {
        if out.len().saturating_add(defs.len()) > byte_limit {
            break;
        }
        let marked = open_build_mark(out, addressable, sh.animation_address);
        render_shape_geom_svg(sh, defs, def_counter, out);
        if let Some(ref img) = sh.image {
            render_image_svg(img, params.asset_source(), defs, def_counter, out);
        }
        if marked {
            out.push_str("</g>");
        }
    }

    // Pass 2: all rich text labels on top (keeps translucent Venn / Target labels crisp)
    for sh in &params.layout.shapes {
        if out.len().saturating_add(defs.len()) > byte_limit {
            break;
        }
        let marked = open_build_mark(out, addressable, sh.animation_address);
        render_shape_text_svg(sh, params.theme, params.font_resolver, out);
        if marked {
            out.push_str("</g>");
        }
    }

    out.push_str("  </g>\n");
}

fn open_build_mark(out: &mut String, addressable: bool, address: Option<DiagramAddress>) -> bool {
    use std::fmt::Write;
    let Some(address) = address.filter(|_| addressable) else {
        return false;
    };
    let _ = write!(
        out,
        "<g data-pl-diagram-item=\"{}\" data-pl-diagram-level=\"{}\" data-pl-diagram-branch=\"{}\">",
        address.item, address.level, address.branch,
    );
    true
}

fn render_connector_svg(conn: &DiagramConnector, out: &mut String) {
    if conn.points.len() < 2 {
        return;
    }
    let clr = conn.color.to_css();
    let pts: Vec<String> = conn
        .points
        .iter()
        .map(|(px, py)| format!("{px:.2},{py:.2}"))
        .collect();
    out.push_str(&format!(
        "    <polyline points=\"{}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\" stroke-linecap=\"round\"/>\n",
        pts.join(" "),
        conn.width_pt
    ));

    if conn.arrow_end {
        let n = conn.points.len();
        let (x1, y1) = conn.points[n - 2];
        let (x2, y2) = conn.points[n - 1];
        let dx = x2 - x1;
        let dy = y2 - y1;
        let len = (dx * dx + dy * dy).sqrt().max(0.001);
        let ux = dx / len;
        let uy = dy / len;
        let head_len = crate::ARROWHEAD_LENGTH_PT;
        let head_w = crate::ARROWHEAD_WIDTH_PT * 0.5;
        let bx = x2 - ux * head_len;
        let by = y2 - uy * head_len;
        let p1x = bx - uy * head_w;
        let p1y = by + ux * head_w;
        let p2x = bx + uy * head_w;
        let p2y = by - ux * head_w;
        out.push_str(&format!(
            "    <polygon points=\"{x2:.2},{y2:.2} {p1x:.2},{p1y:.2} {p2x:.2},{p2y:.2}\" fill=\"{clr}\"/>\n"
        ));
    }
}

fn render_image_svg(
    img: &DiagramImage,
    assets: AssetSource<'_>,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    *def_counter += 1;
    let clip_id = format!("sa-clip-{}", *def_counter);
    if img.circular {
        let cx = img.x + img.w * 0.5;
        let cy = img.y + img.h * 0.5;
        let rx = img.w * 0.5;
        let ry = img.h * 0.5;
        defs.push_str(&format!(
            "    <clipPath id=\"{clip_id}\"><ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{rx:.2}\" ry=\"{ry:.2}\"/></clipPath>\n"
        ));
    } else {
        let r = img.radius_pt.min(img.w * 0.5).min(img.h * 0.5);
        defs.push_str(&format!(
            "    <clipPath id=\"{clip_id}\"><rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{r:.2}\" ry=\"{r:.2}\"/></clipPath>\n",
            img.x, img.y, img.w, img.h
        ));
    }

    let Some(href) = assets.image_data_url(&img.src) else {
        return;
    };
    out.push_str(&format!(
        "    <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"xMidYMid slice\" clip-path=\"url(#{clip_id})\"/>\n",
        img.x,
        img.y,
        img.w,
        img.h,
        xml_escape(&href)
    ));
}

/// Head width of home-plate/chevron tips, as a fraction of the shape width (capped by height).
const POINTER_TIP_WIDTH_RATIO: f32 = 0.14;
const POINTER_TIP_HEIGHT_CAP: f32 = 0.45;
/// Maximum trapezoid inset as a fraction of the shape width.
const MAX_TRAPEZOID_INSET_RATIO: f32 = 0.45;
const ARROW_SHAFT_HEIGHT_RATIO: f32 = 0.46;
const ARROW_HEAD_WIDTH_RATIO: f32 = 0.35;
const ARROW_HEAD_HEIGHT_CAP: f32 = 0.7;

/// Register a vertical linear gradient in `<defs>` and return its `url(#id)` paint.
fn gradient_paint(c1: Color, c2: Color, defs: &mut String, def_counter: &mut usize) -> String {
    *def_counter += 1;
    let gid = format!("sa-grad-{}", *def_counter);
    defs.push_str(&format!(
        "    <linearGradient id=\"{gid}\" x1=\"0%\" y1=\"0%\" x2=\"0%\" y2=\"100%\"><stop offset=\"0%\" stop-color=\"{}\"/><stop offset=\"100%\" stop-color=\"{}\"/></linearGradient>\n",
        c1.to_css(),
        c2.to_css()
    ));
    format!("url(#{gid})")
}

/// Register a drop-shadow filter in `<defs>` and return its ` filter="..."` attribute.
fn shadow_filter_attr(
    (dx, dy, blur): (f32, f32, f32),
    defs: &mut String,
    def_counter: &mut usize,
) -> String {
    *def_counter += 1;
    let fid = format!("sa-shdw-{}", *def_counter);
    let std_dev = (blur * 0.5).max(0.5);
    defs.push_str(&format!(
        "    <filter id=\"{fid}\" x=\"-20%\" y=\"-20%\" width=\"140%\" height=\"140%\"><feDropShadow dx=\"{dx:.1}\" dy=\"{dy:.1}\" stdDeviation=\"{std_dev:.1}\" flood-color=\"#000000\" flood-opacity=\"0.18\"/></filter>\n"
    ));
    format!(" filter=\"url(#{fid})\"")
}

/// Axis-aligned bounding box of a shape.
#[derive(Clone, Copy)]
struct Bounds {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn right_arrow_vertices(b: Bounds) -> Vec<(f32, f32)> {
    let Bounds { x, y, w, h } = b;
    let shaft_h = h * ARROW_SHAFT_HEIGHT_RATIO;
    let sy = y + (h - shaft_h) * 0.5;
    let head_w = (w * ARROW_HEAD_WIDTH_RATIO).min(h * ARROW_HEAD_HEIGHT_CAP);
    vec![
        (x, sy),
        (x + w - head_w, sy),
        (x + w - head_w, y),
        (x + w, y + h * 0.5),
        (x + w - head_w, y + h),
        (x + w - head_w, sy + shaft_h),
        (x, sy + shaft_h),
    ]
}

/// Polygon vertices for the non-rect geometries; `None` for rect/ellipse primitives.
fn polygon_vertices(geom: DiagramGeom, b: Bounds) -> Option<Vec<(f32, f32)>> {
    let Bounds { x, y, w, h } = b;
    let tip = (w * POINTER_TIP_WIDTH_RATIO).min(h * POINTER_TIP_HEIGHT_CAP);
    Some(match geom {
        DiagramGeom::Rect | DiagramGeom::RoundRect { .. } | DiagramGeom::Ellipse => return None,
        DiagramGeom::HomePlate => vec![
            (x, y),
            (x + w - tip, y),
            (x + w, y + h * 0.5),
            (x + w - tip, y + h),
            (x, y + h),
        ],
        DiagramGeom::Chevron => vec![
            (x, y),
            (x + w - tip, y),
            (x + w, y + h * 0.5),
            (x + w - tip, y + h),
            (x, y + h),
            (x + tip, y + h * 0.5),
        ],
        DiagramGeom::Triangle => vec![(x + w * 0.5, y), (x + w, y + h), (x, y + h)],
        DiagramGeom::InvertedTriangle => vec![(x, y), (x + w, y), (x + w * 0.5, y + h)],
        DiagramGeom::Trapezoid { top_inset_ratio } => {
            let inset = w * top_inset_ratio.clamp(0.0, MAX_TRAPEZOID_INSET_RATIO);
            vec![
                (x + inset, y),
                (x + w - inset, y),
                (x + w, y + h),
                (x, y + h),
            ]
        }
        DiagramGeom::InvertedTrapezoid { bottom_inset_ratio } => {
            let inset = w * bottom_inset_ratio.clamp(0.0, MAX_TRAPEZOID_INSET_RATIO);
            vec![
                (x, y),
                (x + w, y),
                (x + w - inset, y + h),
                (x + inset, y + h),
            ]
        }
        DiagramGeom::RightArrow => right_arrow_vertices(b),
    })
}

/// Build the `fill`/`stroke`/`filter` attribute string, registering any needed `<defs>`.
fn shape_paint_attrs(sh: &DiagramShape, defs: &mut String, def_counter: &mut usize) -> String {
    let fill = match sh.fill_gradient {
        Some((c1, c2)) => gradient_paint(c1, c2, defs, def_counter),
        None => sh.fill.to_css(),
    };
    let filter_attr = sh
        .shadow
        .map(|shadow| shadow_filter_attr(shadow, defs, def_counter))
        .unwrap_or_default();
    let fill_op = if sh.fill_opacity < 0.999 {
        format!(" fill-opacity=\"{:.2}\"", sh.fill_opacity)
    } else {
        String::new()
    };
    let stroke_attr = match sh.stroke {
        Some((sc, sw)) => format!(" stroke=\"{}\" stroke-width=\"{sw:.2}\"", sc.to_css()),
        None => " stroke=\"none\"".to_string(),
    };
    format!("fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}")
}

/// Emit the geometry element (`polygon`, `rect`, or `ellipse`) for a shape.
fn push_geom_element(sh: &DiagramShape, paint: &str, out: &mut String) {
    let bounds = Bounds {
        x: sh.x,
        y: sh.y,
        w: sh.w,
        h: sh.h,
    };
    if let Some(vertices) = polygon_vertices(sh.geom, bounds) {
        let pts = vertices
            .iter()
            .map(|(px, py)| format!("{px:.2},{py:.2}"))
            .collect::<Vec<_>>()
            .join(" ");
        out.push_str(&format!("    <polygon points=\"{pts}\" {paint}/>\n"));
        return;
    }
    let Bounds { x, y, w, h } = bounds;
    match sh.geom {
        DiagramGeom::RoundRect { radius_pt } => {
            let r = radius_pt.min(w * 0.5).min(h * 0.5);
            out.push_str(&format!(
                "    <rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{r:.2}\" ry=\"{r:.2}\" {paint}/>\n"
            ));
        }
        DiagramGeom::Ellipse => {
            let cx = x + w * 0.5;
            let cy = y + h * 0.5;
            out.push_str(&format!(
                "    <ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" {paint}/>\n",
                w * 0.5,
                h * 0.5
            ));
        }
        _ => out.push_str(&format!(
            "    <rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" {paint}/>\n"
        )),
    }
}

fn render_shape_geom_svg(
    sh: &DiagramShape,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    let paint = shape_paint_attrs(sh, defs, def_counter);

    let href = sh
        .href
        .as_deref()
        .filter(|href| presentlib_ir::security::safe_hyperlink(href));
    if let Some(href) = href {
        out.push_str(&format!("    <a href=\"{}\">\n", xml_escape(href)));
    }
    push_geom_element(sh, &paint, out);
    if href.is_some() {
        out.push_str("    </a>\n");
    }
}

#[derive(Clone)]
struct StyledWord {
    text: String,
    bold: bool,
    italic: bool,
    underline: bool,
    color: Option<Color>,
    href: Option<String>,
}

fn wrap_rich_spans(
    spans: &[RichSpan],
    default_bold: bool,
    font_size: f32,
    max_w: f32,
    theme: &Theme,
) -> Vec<Vec<StyledWord>> {
    let avg_char = (font_size * 0.54).max(1.0);
    let max_chars = (max_w / avg_char).floor().max(4.0) as usize;

    let mut lines: Vec<Vec<StyledWord>> = Vec::new();
    let mut cur_line: Vec<StyledWord> = Vec::new();
    let mut cur_len = 0usize;

    for sp in spans {
        let bold = sp.bold.unwrap_or(default_bold);
        let italic = sp.italic.unwrap_or(false);
        let underline = sp.underline.unwrap_or(sp.href.is_some());
        let color = sp.color.as_deref().and_then(|c| theme.resolve_color(c));
        let href = sp.href.clone();

        if sp.text == "\n" {
            if !cur_line.is_empty() {
                lines.push(std::mem::take(&mut cur_line));
                cur_len = 0;
            }
            continue;
        }

        for (seg_idx, raw) in sp.text.split('\n').enumerate() {
            if seg_idx > 0 && !cur_line.is_empty() {
                lines.push(std::mem::take(&mut cur_line));
                cur_len = 0;
            }
            for word in raw
                .split(crate::layout::text_fit::is_breaking_space)
                .filter(|word| !word.is_empty())
            {
                let wlen = word.chars().count();
                if cur_len > 0 && cur_len + 1 + wlen > max_chars {
                    lines.push(std::mem::take(&mut cur_line));
                    cur_len = 0;
                }
                let text = if cur_len == 0 {
                    word.to_string()
                } else {
                    format!(" {word}")
                };
                cur_len += text.chars().count();
                cur_line.push(StyledWord {
                    text,
                    bold,
                    italic,
                    underline,
                    color,
                    href: href.clone(),
                });
            }
        }
    }
    if !cur_line.is_empty() {
        lines.push(cur_line);
    }
    lines
}

/// Wrapped title + body lines of a shape, each paired with its font size.
fn collect_text_blocks(sh: &DiagramShape, theme: &Theme) -> Vec<(Vec<StyledWord>, f32)> {
    let usable_w = (sh.w - 2.0 * sh.pad_x).max(16.0);
    let mut blocks: Vec<(Vec<StyledWord>, f32)> = Vec::new();

    if !sh.title.is_empty() {
        for line in wrap_rich_spans(&sh.title, true, sh.title_size_pt, usable_w, theme) {
            blocks.push((line, sh.title_size_pt));
        }
    }
    for para in &sh.body {
        for line in wrap_rich_spans(para, false, sh.font_size_pt, usable_w, theme) {
            blocks.push((line, sh.font_size_pt));
        }
    }
    blocks
}

fn text_start_y(sh: &DiagramShape, total_h: f32) -> f32 {
    let top = match sh.v_align {
        VAlign::Top => sh.y + sh.pad_y,
        VAlign::Middle => sh.y + (sh.h - total_h) * 0.5,
        VAlign::Bottom => sh.y + sh.h - sh.pad_y - total_h,
    };
    top + sh.text_offset_y
}

fn text_anchor(sh: &DiagramShape) -> (f32, &'static str) {
    match sh.h_align {
        HAlign::Left | HAlign::Justify => (sh.x + sh.pad_x + sh.text_offset_x, "start"),
        HAlign::Center => (sh.x + sh.w * 0.5 + sh.text_offset_x, "middle"),
        HAlign::Right => (sh.x + sh.w - sh.pad_x + sh.text_offset_x, "end"),
    }
}

fn same_text_style(a: &StyledWord, b: &StyledWord) -> bool {
    a.bold == b.bold
        && a.italic == b.italic
        && a.underline == b.underline
        && a.color == b.color
        && a.href == b.href
}

/// Emit one `<tspan>` (wrapped in `<a>` when linked) carrying `style`'s formatting.
fn push_tspan(style: &StyledWord, text: &str, out: &mut String) {
    let fw = if style.bold {
        " font-weight=\"700\""
    } else {
        ""
    };
    let fi = if style.italic {
        " font-style=\"italic\""
    } else {
        ""
    };
    let fu = if style.underline {
        " text-decoration=\"underline\""
    } else {
        ""
    };
    let fc = style
        .color
        .map(|c| format!(" fill=\"{}\"", c.to_css()))
        .unwrap_or_default();
    match style
        .href
        .as_deref()
        .filter(|href| presentlib_ir::security::safe_hyperlink(href))
    {
        Some(href) => out.push_str(&format!(
            "<a href=\"{}\"><tspan{fw}{fi}{fu}{fc}>{}</tspan></a>",
            xml_escape(href),
            xml_escape(text)
        )),
        None => out.push_str(&format!(
            "<tspan{fw}{fi}{fu}{fc}>{}</tspan>",
            xml_escape(text)
        )),
    }
}

/// Coalesce adjacent words with identical style into single `<tspan>` runs.
fn push_styled_runs(words: &[StyledWord], out: &mut String) {
    let mut idx = 0usize;
    while idx < words.len() {
        let first = &words[idx];
        let mut merged = first.text.clone();
        idx += 1;
        while idx < words.len() && same_text_style(&words[idx], first) {
            merged.push_str(&words[idx].text);
            idx += 1;
        }
        push_tspan(first, &merged, out);
    }
}

fn render_shape_text_svg(
    sh: &DiagramShape,
    theme: &Theme,
    resolver: Option<&dyn FontResolver>,
    out: &mut String,
) {
    let blocks = collect_text_blocks(sh, theme);
    if blocks.is_empty() {
        return;
    }

    let total_h: f32 = blocks.iter().map(|(_, fs)| fs * 1.25).sum();
    let (tx, anchor) = text_anchor(sh);
    let default_clr = sh.text_color.to_css();
    let ff = match resolver {
        Some(resolver) => xml_escape(&resolver.resolve(&sh.font_family).css_stack()),
        None => format!("{}, sans-serif", xml_escape(&sh.font_family)),
    };
    let mut cur_y = text_start_y(sh, total_h);
    for (words, fs) in blocks {
        let baseline = cur_y + fs * 0.92;
        out.push_str(&format!(
            "    <text x=\"{tx:.2}\" y=\"{baseline:.2}\" text-anchor=\"{anchor}\" xml:space=\"preserve\" font-family=\"{ff}\" font-size=\"{fs:.1}\" fill=\"{default_clr}\">"
        ));
        push_styled_runs(&words, out);
        out.push_str("</text>\n");
        cur_y += fs * 1.25;
    }
}
