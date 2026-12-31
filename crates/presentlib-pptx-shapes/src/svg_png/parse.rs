//! SVG attribute, viewBox, and color parsing for the raster fallback generator.

use image::Rgba;
use presentlib_ir::Color;
use quick_xml::events::BytesStart;

/// Extracts `(min_x, min_y, width, height)` from an SVG's `viewBox` attribute.
pub(super) fn parse_viewbox(svg: &str) -> Option<(f32, f32, f32, f32)> {
    let lower = svg.to_ascii_lowercase();
    let idx = lower.find("viewbox=")?;
    let rest = svg[idx + 8..].trim_start();
    let q = rest.chars().next()?;
    let inner = rest.get(1..)?.split(q).next()?;
    let nums: Vec<f32> = inner
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect();
    (nums.len() == 4 && nums[2] > 0.0 && nums[3] > 0.0)
        .then(|| (nums[0], nums[1], nums[2], nums[3]))
}

pub(super) fn local_name(bytes: &[u8]) -> String {
    let s = std::str::from_utf8(bytes).unwrap_or("");
    s.rsplit_once(':').map(|(_, l)| l).unwrap_or(s).to_string()
}

pub(super) fn attr_str(e: &BytesStart<'_>, key: &str) -> Option<String> {
    for a in e.attributes().flatten() {
        if std::str::from_utf8(a.key.as_ref()).ok()? == key {
            return a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
                .map(|s| s.into_owned());
        }
    }
    None
}

pub(super) fn attr_f32(e: &BytesStart<'_>, key: &str) -> Option<f32> {
    attr_str(e, key)?
        .trim()
        .trim_end_matches("px")
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite())
}

pub(super) fn parse_svg_color(raw: &str) -> Option<Rgba<u8>> {
    let t = raw.trim();
    if t.eq_ignore_ascii_case("none") || t.eq_ignore_ascii_case("transparent") {
        return None;
    }
    if let Some(c) = Color::from_hex(t) {
        return Some(Rgba([c.r, c.g, c.b, (c.a * 255.0).round() as u8]));
    }
    if let Some(hex) = t.strip_prefix("#") {
        if hex.len() == 3 {
            let mut out = [0u8; 4];
            for (i, ch) in hex.chars().enumerate() {
                let n = ch.to_digit(16)? as u8;
                out[i] = n * 17;
            }
            out[3] = 255;
            return Some(Rgba(out));
        }
        if hex.len() == 4 {
            let mut out = [0u8; 4];
            for (i, ch) in hex.chars().enumerate() {
                let n = ch.to_digit(16)? as u8;
                out[i] = n * 17;
            }
            return Some(Rgba(out));
        }
        if hex.len() == 8 {
            let mut out = [0u8; 4];
            for i in 0..4 {
                out[i] = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
            }
            return Some(Rgba(out));
        }
    }
    match t.to_ascii_lowercase().as_str() {
        "black" | "currentcolor" => Some(Rgba([0, 0, 0, 255])),
        "white" => Some(Rgba([255, 255, 255, 255])),
        "red" => Some(Rgba([220, 38, 38, 255])),
        "blue" => Some(Rgba([37, 99, 235, 255])),
        "green" => Some(Rgba([22, 163, 74, 255])),
        _ => None,
    }
}
