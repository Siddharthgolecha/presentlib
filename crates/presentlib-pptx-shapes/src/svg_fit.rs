//! Fits an SVG's `viewBox` to the picture frame PowerPoint draws it in.
//!
//! PowerPoint stretches an `asvg:svgBlip` to fill its frame and ignores `preserveAspectRatio`, so
//! a square drawing in a 26 × 16 pt frame comes out as an ellipse. A browser fits the same drawing
//! by SVG's default `xMidYMid meet`. Growing the root `viewBox` (or, for `slice`, cropping it) to
//! the frame's aspect ratio makes PowerPoint's stretch draw what the browser draws.

use std::ops::Range;

use presentlib_layout::Rect;

use crate::svg_png::MIN_SVG_EXTENT_PT;

/// Relative aspect-ratio difference below which a drawing already fits its frame.
const ASPECT_TOLERANCE: f32 = 1e-3;

/// Place a meet-aligned drawing inside its allocated viewport.
pub(crate) fn meet_frame(svg: &str, frame: Rect) -> Option<Rect> {
    let root = SvgRoot::parse(svg)?;
    let (_, [_, _, w, h]) = root.view_box()?;
    let alignment = root.alignment()?;
    if alignment.fit != AspectFit::Meet || frame.width <= 0.0 || frame.height <= 0.0 {
        return None;
    }
    let scale = (frame.width / w).min(frame.height / h);
    let width = w * scale;
    let height = h * scale;
    Some(Rect {
        x: frame.x + alignment.x * (frame.width - width),
        y: frame.y + alignment.y * (frame.height - height),
        width,
        height,
    })
}

/// Match the root viewport to the picture frame. Very thin frames also need an explicit
/// stretch after fitting, as rounding the intrinsic SVG dimensions in PowerPoint can add
/// letterboxing even when the authored aspect ratio matches.
pub(crate) fn fit_svg_to_frame(svg: &str, width_pt: f32, height_pt: f32) -> Option<String> {
    if !(width_pt.is_finite() && height_pt.is_finite() && width_pt > 0.0 && height_pt > 0.0) {
        return None;
    }
    let root = SvgRoot::parse(svg)?;
    let (view_box, [vx, vy, vw, vh]) = root.view_box()?;
    let alignment = root.alignment()?;
    let sx = width_pt / vw;
    let sy = height_pt / vh;
    let thin = width_pt.min(height_pt) < MIN_SVG_EXTENT_PT;
    let needs_fit = ((sx - sy) / sx.max(sy)).abs() >= ASPECT_TOLERANCE;
    if !needs_fit && !thin {
        return None;
    }

    let mut edits = Vec::new();
    if needs_fit {
        let scale = match alignment.fit {
            AspectFit::Meet => sx.min(sy),
            AspectFit::Slice => sx.max(sy),
        };
        let (nw, nh) = (width_pt / scale, height_pt / scale);
        let (nx, ny) = (vx - (nw - vw) * alignment.x, vy - (nh - vh) * alignment.y);
        edits.push((
            view_box.value_range.clone(),
            format!("{} {} {} {}", num(nx), num(ny), num(nw), num(nh)),
        ));
        for (name, value) in [("width", width_pt), ("height", height_pt)] {
            if let Some(attr) = root.attribute(name) {
                edits.push((attr.value_range.clone(), num(value)));
            }
        }
    }
    if thin {
        if let Some(attr) = root.attribute("preserveAspectRatio") {
            edits.push((attr.value_range.clone(), "none".to_owned()));
        } else {
            let end = root.tag.trim_end().trim_end_matches('/').trim_end().len();
            edits.push((end..end, r#" preserveAspectRatio="none""#.to_owned()));
        }
    }
    Some(root.apply_edits(svg, edits))
}

pub(crate) fn svg_stretches_to_frame(svg: &str) -> bool {
    SvgRoot::parse(svg).is_some_and(|root| {
        root.attrs.iter().any(|attr| {
            attr.name.eq_ignore_ascii_case("preserveAspectRatio")
                && AspectAlignment::parse(attr.value).is_none()
        })
    })
}

struct SvgRoot<'a> {
    start: usize,
    tag: &'a str,
    attrs: Vec<Attribute<'a>>,
}

impl<'a> SvgRoot<'a> {
    fn parse(svg: &'a str) -> Option<Self> {
        let (start, tag) = root_tag(svg)?;
        Some(Self {
            start,
            tag,
            attrs: attributes(tag),
        })
    }

    fn attribute(&self, name: &str) -> Option<&Attribute<'a>> {
        self.attrs
            .iter()
            .find(|attr| attr.name.eq_ignore_ascii_case(name))
    }

    fn view_box(&self) -> Option<(&Attribute<'a>, [f32; 4])> {
        let attr = self.attribute("viewBox")?;
        Some((attr, view_box_numbers(attr.value)?))
    }

    fn alignment(&self) -> Option<AspectAlignment> {
        AspectAlignment::parse(
            self.attribute("preserveAspectRatio")
                .map_or("", |attr| attr.value),
        )
    }

    fn apply_edits(&self, svg: &str, mut edits: Vec<(Range<usize>, String)>) -> String {
        edits.sort_by_key(|(range, _)| range.start);
        let mut out = String::with_capacity(svg.len() + 32);
        let mut at = 0;
        for (range, text) in edits {
            out.push_str(&svg[at..self.start + range.start]);
            out.push_str(&text);
            at = self.start + range.end;
        }
        out.push_str(&svg[at..]);
        out
    }
}

/// One `name="value"` pair of a start tag; `value_range` is relative to the tag.
struct Attribute<'a> {
    name: &'a str,
    value: &'a str,
    value_range: Range<usize>,
}

/// The byte offset and text (without the closing `>`) of the first `<svg` start tag.
fn root_tag(svg: &str) -> Option<(usize, &str)> {
    let mut from = 0;
    let start = loop {
        let at = from + svg[from..].find("<svg")?;
        let next = svg[at + 4..].chars().next()?;
        if next.is_ascii_whitespace() || next == '>' || next == '/' {
            break at;
        }
        from = at + 4;
    };
    let mut quote = None;
    for (i, c) in svg[start..].char_indices() {
        match (quote, c) {
            (None, '"' | '\'') => quote = Some(c),
            (Some(q), _) if c == q => quote = None,
            (None, '>') => return Some((start, &svg[start..start + i])),
            _ => {}
        }
    }
    None
}

/// The quoted attributes of a start tag, in order. Unquoted or valueless names are skipped.
fn attributes(tag: &str) -> Vec<Attribute<'_>> {
    let bytes = tag.as_bytes();
    let mut out = Vec::new();
    let mut i = tag
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(tag.len());
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'=' | b'/')
        {
            i += 1;
        }
        let name = &tag[name_start..i];
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'=' {
            continue;
        }
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let Some(&quote) = bytes.get(i).filter(|b| matches!(b, b'"' | b'\'')) else {
            continue;
        };
        let value_start = i + 1;
        let Some(len) = tag[value_start..].find(quote as char) else {
            break;
        };
        let value_range = value_start..value_start + len;
        out.push(Attribute {
            name,
            value: &tag[value_range.clone()],
            value_range,
        });
        i = value_start + len + 1;
    }
    out
}

/// `min-x min-y width height` of a `viewBox` with a positive, finite size.
fn view_box_numbers(value: &str) -> Option<[f32; 4]> {
    let nums: Vec<f32> = value
        .split(|c: char| c.is_ascii_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok().filter(|v| v.is_finite()))
        .collect();
    match nums[..] {
        [x, y, w, h] if w > 0.0 && h > 0.0 => Some([x, y, w, h]),
        _ => None,
    }
}

#[derive(PartialEq, Eq)]
enum AspectFit {
    Meet,
    Slice,
}

/// Alignment within the viewport, as fractions of the available space.
struct AspectAlignment {
    x: f32,
    y: f32,
    fit: AspectFit,
}

impl AspectAlignment {
    fn parse(value: &str) -> Option<Self> {
        let mut tokens = value.split_ascii_whitespace().peekable();
        if tokens.peek() == Some(&"defer") {
            tokens.next();
        }
        let align = tokens.next().unwrap_or("xMidYMid");
        if align == "none" {
            return None;
        }
        let place = |min: &str, max: &str| {
            if align.contains(min) {
                0.0
            } else if align.contains(max) {
                1.0
            } else {
                0.5
            }
        };
        let fit = if tokens.next() == Some("slice") {
            AspectFit::Slice
        } else {
            AspectFit::Meet
        };
        Some(Self {
            x: place("xMin", "xMax"),
            y: place("YMin", "YMax"),
            fit,
        })
    }
}

/// A user-space number with at most three decimals and no trailing zeros.
fn num(v: f32) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::fit_svg_to_frame;

    const MOON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 200"><circle cx="100" cy="100" r="98"/></svg>"#;

    #[test]
    fn thin_pictures_disable_powerpoint_letterboxing_after_fitting() {
        let ribbon = r#"<svg width="266pt" height="3.9pt" viewBox="474 120 266 3.9"><path/></svg>"#;
        let fit = fit_svg_to_frame(ribbon, 266.0, 3.9).unwrap();
        assert!(fit.contains(r#"viewBox="474 120 266 3.9""#));
        assert!(fit.contains(r#"preserveAspectRatio="none""#));

        let aligned = r#"<svg viewBox="10 20 16 16" preserveAspectRatio="xMinYMid"/>"#;
        let fit = fit_svg_to_frame(aligned, 18.0, 4.0).unwrap();
        assert_eq!(
            fit,
            r#"<svg viewBox="10 20 72 16" preserveAspectRatio="none"/>"#
        );
    }

    #[test]
    fn square_drawing_in_wide_frame_is_centred_not_stretched() {
        let out = fit_svg_to_frame(MOON, 26.0, 16.0).expect("refit");
        assert!(out.contains(r#"viewBox="-62.5 0 325 200""#), "{out}");
        assert!(out.ends_with(r#"<circle cx="100" cy="100" r="98"/></svg>"#));
    }

    #[test]
    fn tall_frame_grows_the_view_box_vertically() {
        let out = fit_svg_to_frame(MOON, 16.0, 32.0).expect("refit");
        assert!(out.contains(r#"viewBox="0 -100 200 400""#), "{out}");
    }

    #[test]
    fn matching_aspect_and_none_are_left_alone() {
        assert!(fit_svg_to_frame(MOON, 30.0, 30.0).is_none());
        let none = MOON.replace("viewBox", r#"preserveAspectRatio="none" viewBox"#);
        assert!(fit_svg_to_frame(&none, 26.0, 16.0).is_none());
        assert!(fit_svg_to_frame("<svg><rect/></svg>", 26.0, 16.0).is_none());
        assert!(fit_svg_to_frame(MOON, f32::NAN, 16.0).is_none());
    }

    #[test]
    fn alignment_and_slice_follow_preserve_aspect_ratio() {
        let min = MOON.replace("viewBox", r#"preserveAspectRatio="xMinYMid" viewBox"#);
        let out = fit_svg_to_frame(&min, 26.0, 16.0).expect("refit");
        assert!(out.contains(r#"viewBox="0 0 325 200""#), "{out}");
        let slice = MOON.replace("viewBox", r#"preserveAspectRatio="xMidYMax slice" viewBox"#);
        let out = fit_svg_to_frame(&slice, 26.0, 16.0).expect("refit");
        assert!(out.contains(r#"viewBox="0 76.923 200 123.077""#), "{out}");
    }

    #[test]
    fn width_and_height_follow_the_frame() {
        let icon = r#"<svg xmlns="http://www.w3.org/2000/svg" width="16.00" height="16.00" viewBox="0 0 24 24"><path d="M2 2h20"/></svg>"#;
        let out = fit_svg_to_frame(icon, 32.0, 16.0).expect("refit");
        assert!(
            out.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="-12 0 48 24">"#),
            "{out}"
        );
    }

    #[test]
    fn quoted_angle_brackets_do_not_end_the_root_tag() {
        let svg =
            r#"<?xml version="1.0"?><svg aria-label="a > b" viewBox="0 0 10 10"><svgx/></svg>"#;
        let out = fit_svg_to_frame(svg, 20.0, 10.0).expect("refit");
        assert!(
            out.contains(r#"aria-label="a > b" viewBox="-5 0 20 10""#),
            "{out}"
        );
    }
}
