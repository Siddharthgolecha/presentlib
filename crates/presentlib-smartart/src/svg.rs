//! Exact vector SVG renderer driven by the shared `SmartArtLayoutResult`.
//!
//! Supports QuickStyle gradients & drop shadows, clipped base64 images, and rich inline `<tspan>`
//! formatting (`<b>`, `<i>`, `<u>`, `<span color>`, `<a href>`).

use std::path::Path;

use presentlib_ir::{Color, HAlign, RichSpan, SmartArtSpec, Theme, VAlign};

use crate::layout::{
    DiagramConnector, DiagramGeom, DiagramImage, DiagramShape, SmartArtLayoutResult,
};
use crate::xml_escape;

/// Render a laid-out SmartArt graphic into SVG elements positioned at `(x, y)`.
#[allow(clippy::too_many_arguments)]
pub fn render_smartart_svg(
    spec: &SmartArtSpec,
    layout: &SmartArtLayoutResult,
    x: f32,
    y: f32,
    _width: f32,
    _height: f32,
    base_dir: Option<&Path>,
    theme: &Theme,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    out.push_str(&format!(
        "  <g class=\"presentlib-smartart\" data-smartart=\"{}\" transform=\"translate({x:.2},{y:.2})\">\n",
        xml_escape(spec.kind.as_str())
    ));

    for conn in &layout.connectors {
        render_connector_svg(conn, out);
    }

    // Pass 1: shape geometries & clipped images
    for sh in &layout.shapes {
        render_shape_geom_svg(sh, defs, def_counter, out);
        if let Some(ref img) = sh.image {
            render_image_svg(img, base_dir, defs, def_counter, out);
        }
    }

    // Pass 2: all rich text labels on top (keeps translucent Venn / Target labels crisp)
    for sh in &layout.shapes {
        render_shape_text_svg(sh, theme, out);
    }

    out.push_str("  </g>\n");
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
        let head_len = 7.5;
        let head_w = 4.2;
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
    base_dir: Option<&Path>,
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

    let href = resolve_image_href(&img.src, base_dir);
    out.push_str(&format!(
        "    <image x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" href=\"{}\" preserveAspectRatio=\"xMidYMid slice\" clip-path=\"url(#{clip_id})\"/>\n",
        img.x,
        img.y,
        img.w,
        img.h,
        xml_escape(&href)
    ));
}

fn resolve_image_href(src: &str, base_dir: Option<&Path>) -> String {
    if src.starts_with("data:") || src.starts_with("http://") || src.starts_with("https://") {
        return src.to_string();
    }
    let path = match base_dir {
        Some(dir) => dir.join(src),
        None => Path::new(src).to_path_buf(),
    };
    if let Ok(bytes) = std::fs::read(&path) {
        let mime = match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase()
            .as_str()
        {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            _ => "image/png",
        };
        let b64 = encode_base64(&bytes);
        return format!("data:{mime};base64,{b64}");
    }
    src.to_string()
}

fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn render_shape_geom_svg(
    sh: &DiagramShape,
    defs: &mut String,
    def_counter: &mut usize,
    out: &mut String,
) {
    let fill = if let Some((c1, c2)) = sh.fill_gradient {
        *def_counter += 1;
        let gid = format!("sa-grad-{}", *def_counter);
        defs.push_str(&format!(
            "    <linearGradient id=\"{gid}\" x1=\"0%\" y1=\"0%\" x2=\"0%\" y2=\"100%\"><stop offset=\"0%\" stop-color=\"{}\"/><stop offset=\"100%\" stop-color=\"{}\"/></linearGradient>\n",
            c1.to_css(),
            c2.to_css()
        ));
        format!("url(#{gid})")
    } else {
        sh.fill.to_css()
    };

    let filter_attr = if let Some((dx, dy, blur)) = sh.shadow {
        *def_counter += 1;
        let fid = format!("sa-shdw-{}", *def_counter);
        let std_dev = (blur * 0.5).max(0.5);
        defs.push_str(&format!(
            "    <filter id=\"{fid}\" x=\"-20%\" y=\"-20%\" width=\"140%\" height=\"140%\"><feDropShadow dx=\"{dx:.1}\" dy=\"{dy:.1}\" stdDeviation=\"{std_dev:.1}\" flood-color=\"#000000\" flood-opacity=\"0.18\"/></filter>\n"
        ));
        format!(" filter=\"url(#{fid})\"")
    } else {
        String::new()
    };

    let fill_op = if sh.fill_opacity < 0.999 {
        format!(" fill-opacity=\"{:.2}\"", sh.fill_opacity)
    } else {
        String::new()
    };
    let stroke_attr = match sh.stroke {
        Some((sc, sw)) => format!(" stroke=\"{}\" stroke-width=\"{sw:.2}\"", sc.to_css()),
        None => " stroke=\"none\"".to_string(),
    };

    if let Some(ref href) = sh.href {
        out.push_str(&format!("    <a href=\"{}\">\n", xml_escape(href)));
    }

    let (x, y, w, h) = (sh.x, sh.y, sh.w, sh.h);
    match sh.geom {
        DiagramGeom::Rect => {
            out.push_str(&format!(
                "    <rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::RoundRect { radius_pt } => {
            let r = radius_pt.min(w * 0.5).min(h * 0.5);
            out.push_str(&format!(
                "    <rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{r:.2}\" ry=\"{r:.2}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::Ellipse => {
            let cx = x + w * 0.5;
            let cy = y + h * 0.5;
            out.push_str(&format!(
                "    <ellipse cx=\"{cx:.2}\" cy=\"{cy:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n",
                w * 0.5,
                h * 0.5
            ));
        }
        DiagramGeom::HomePlate => {
            let tip = (w * 0.14).min(h * 0.45);
            let pts = format!(
                "{x:.2},{y:.2} {:.2},{y:.2} {:.2},{:.2} {:.2},{:.2} {x:.2},{:.2}",
                x + w - tip,
                x + w,
                y + h * 0.5,
                x + w - tip,
                y + h,
                y + h
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::Chevron => {
            let tip = (w * 0.14).min(h * 0.45);
            let pts = format!(
                "{x:.2},{y:.2} {:.2},{y:.2} {:.2},{:.2} {:.2},{:.2} {x:.2},{:.2} {:.2},{:.2}",
                x + w - tip,
                x + w,
                y + h * 0.5,
                x + w - tip,
                y + h,
                y + h,
                x + tip,
                y + h * 0.5
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::Triangle => {
            let pts = format!(
                "{:.2},{y:.2} {:.2},{:.2} {x:.2},{:.2}",
                x + w * 0.5,
                x + w,
                y + h,
                y + h
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::InvertedTriangle => {
            let pts = format!(
                "{x:.2},{y:.2} {:.2},{y:.2} {:.2},{:.2}",
                x + w,
                x + w * 0.5,
                y + h
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::Trapezoid { top_inset_ratio } => {
            let inset = w * top_inset_ratio.clamp(0.0, 0.45);
            let pts = format!(
                "{:.2},{y:.2} {:.2},{y:.2} {:.2},{:.2} {x:.2},{:.2}",
                x + inset,
                x + w - inset,
                x + w,
                y + h,
                y + h
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::InvertedTrapezoid { bottom_inset_ratio } => {
            let inset = w * bottom_inset_ratio.clamp(0.0, 0.45);
            let pts = format!(
                "{x:.2},{y:.2} {:.2},{y:.2} {:.2},{:.2} {:.2},{:.2}",
                x + w,
                x + w - inset,
                y + h,
                x + inset,
                y + h
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
        DiagramGeom::RightArrow => {
            let shaft_h = h * 0.46;
            let sy = y + (h - shaft_h) * 0.5;
            let head_w = (w * 0.35).min(h * 0.7);
            let pts = format!(
                "{x:.2},{sy:.2} {:.2},{sy:.2} {:.2},{y:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {x:.2},{:.2}",
                x + w - head_w,
                x + w - head_w,
                x + w,
                y + h * 0.5,
                x + w - head_w,
                y + h,
                x + w - head_w,
                sy + shaft_h,
                sy + shaft_h
            );
            out.push_str(&format!(
                "    <polygon points=\"{pts}\" fill=\"{fill}\"{fill_op}{stroke_attr}{filter_attr}/>\n"
            ));
        }
    }

    if sh.href.is_some() {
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
            for word in raw.split_whitespace() {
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

fn render_shape_text_svg(sh: &DiagramShape, theme: &Theme, out: &mut String) {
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
    if blocks.is_empty() {
        return;
    }

    let total_h: f32 = blocks.iter().map(|(_, fs)| fs * 1.25).sum();
    let start_y = match sh.v_align {
        VAlign::Top => sh.y + sh.pad_y,
        VAlign::Middle => sh.y + (sh.h - total_h) * 0.5,
        VAlign::Bottom => sh.y + sh.h - sh.pad_y - total_h,
    } + sh.text_offset_y;
    let (tx, anchor) = match sh.h_align {
        HAlign::Left | HAlign::Justify => (sh.x + sh.pad_x + sh.text_offset_x, "start"),
        HAlign::Center => (sh.x + sh.w * 0.5 + sh.text_offset_x, "middle"),
        HAlign::Right => (sh.x + sh.w - sh.pad_x + sh.text_offset_x, "end"),
    };

    let default_clr = sh.text_color.to_css();
    let ff = xml_escape(&sh.font_family);
    let mut cur_y = start_y;
    for (words, fs) in blocks {
        let baseline = cur_y + fs * 0.92;
        out.push_str(&format!(
            "    <text x=\"{tx:.2}\" y=\"{baseline:.2}\" text-anchor=\"{anchor}\" xml:space=\"preserve\" font-family=\"{ff}, sans-serif\" font-size=\"{fs:.1}\" fill=\"{default_clr}\">"
        ));
        // Coalesce adjacent words with identical style into single <tspan> runs
        let mut idx = 0usize;
        while idx < words.len() {
            let w0 = &words[idx];
            let mut merged = w0.text.clone();
            idx += 1;
            while idx < words.len() {
                let wn = &words[idx];
                if wn.bold == w0.bold
                    && wn.italic == w0.italic
                    && wn.underline == w0.underline
                    && wn.color == w0.color
                    && wn.href == w0.href
                {
                    merged.push_str(&wn.text);
                    idx += 1;
                } else {
                    break;
                }
            }
            let fw = if w0.bold { " font-weight=\"700\"" } else { "" };
            let fi = if w0.italic {
                " font-style=\"italic\""
            } else {
                ""
            };
            let fu = if w0.underline {
                " text-decoration=\"underline\""
            } else {
                ""
            };
            let fc = w0
                .color
                .map(|c| format!(" fill=\"{}\"", c.to_css()))
                .unwrap_or_default();
            if let Some(ref href) = w0.href {
                out.push_str(&format!(
                    "<a href=\"{}\"><tspan{fw}{fi}{fu}{fc}>{}</tspan></a>",
                    xml_escape(href),
                    xml_escape(&merged)
                ));
            } else {
                out.push_str(&format!(
                    "<tspan{fw}{fi}{fu}{fc}>{}</tspan>",
                    xml_escape(&merged)
                ));
            }
        }
        out.push_str("</text>\n");
        cur_y += fs * 1.25;
    }
}
