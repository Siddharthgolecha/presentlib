//! Placeholder text styles in a corporate template.
//!
//! PowerPoint gives the text in a slide placeholder the first-level paragraph and run
//! properties of, from weakest to strongest: the presentation's `defaultTextStyle`, the master's
//! `txStyles` entry for the placeholder kind (`titleStyle`, `bodyStyle` or `otherStyle`), the
//! matching master placeholder's `lstStyle` and `bodyPr`, and the layout placeholder's own
//! `lstStyle` and `bodyPr`. This module reads those parts and resolves the result against the
//! theme fonts, colour scheme and colour map.

use std::collections::HashMap;

use presentlib_ir::units::EMU_PER_PT;
use presentlib_ir::{Color, HAlign, TemplateTextStyle, ThemeSlot, VAlign};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

/// Deepest element kept in a [`XmlEl`] tree; deeper content is dropped.
const MAX_TREE_DEPTH: usize = 128;
/// Size PowerPoint gives text no style sets a size for.
const DEFAULT_FONT_SIZE_PT: f32 = 18.0;
/// `<a:bodyPr>` insets PowerPoint uses when none are set: 0.1 in left and right, 0.05 in top
/// and bottom.
const DEFAULT_INSETS_PT: [f32; 4] = [7.2, 3.6, 7.2, 3.6];
const SINGLE_SPACING_PCT: i32 = 100_000;

/// A small element tree for the template parts that are read structurally.
#[derive(Debug, Default, Clone)]
pub(crate) struct XmlEl {
    /// Local name, without namespace prefix.
    pub(crate) name: String,
    attrs: Vec<(String, String)>,
    pub(crate) children: Vec<XmlEl>,
    text: String,
}

impl XmlEl {
    pub(crate) fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn child(&self, name: &str) -> Option<&XmlEl> {
        self.children.iter().find(|c| c.name == name)
    }

    /// Every descendant named `name`, in document order, without descending into matches.
    pub(crate) fn find_all<'a>(&'a self, name: &str, out: &mut Vec<&'a XmlEl>) {
        for child in &self.children {
            if child.name == name {
                out.push(child);
            } else {
                child.find_all(name, out);
            }
        }
    }

    pub(crate) fn path(&self, names: &[&str]) -> Option<&XmlEl> {
        names.iter().try_fold(self, |el, name| el.child(name))
    }
}

fn local(bytes: &[u8]) -> String {
    let s = String::from_utf8_lossy(bytes);
    s.rsplit_once(':')
        .map_or_else(|| s.to_string(), |(_, l)| l.to_string())
}

fn element(e: &BytesStart<'_>) -> XmlEl {
    let attrs = e
        .attributes()
        .flatten()
        .map(|a| {
            let value = a
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .map(|v| v.into_owned())
                .unwrap_or_default();
            (local(a.key.as_ref()), value)
        })
        .collect();
    XmlEl {
        name: local(e.name().as_ref()),
        attrs,
        children: Vec::new(),
        text: String::new(),
    }
}

/// Parse `xml` into a tree. Malformed input yields the part read before the error.
pub(crate) fn parse_tree(xml: &str) -> Option<XmlEl> {
    let node_limit = presentlib_ir::security::limits().template_nodes;
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<XmlEl> = Vec::new();
    let mut skipped_depth = 0usize;
    let mut nodes = 0usize;
    let mut root = None;
    let attach = |stack: &mut Vec<XmlEl>, root: &mut Option<XmlEl>, el: XmlEl| {
        if let Some(parent) = stack.last_mut() {
            parent.children.push(el);
        } else if root.is_none() {
            *root = Some(el);
        }
    };
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                nodes += 1;
                if skipped_depth > 0 || stack.len() >= MAX_TREE_DEPTH || nodes > node_limit {
                    skipped_depth += 1;
                } else {
                    stack.push(element(&e));
                }
            }
            Ok(Event::Empty(e)) => {
                nodes += 1;
                if skipped_depth == 0 && stack.len() < MAX_TREE_DEPTH && nodes <= node_limit {
                    attach(&mut stack, &mut root, element(&e));
                }
            }
            Ok(Event::Text(t)) if skipped_depth == 0 => {
                if let Some(el) = stack.last_mut() {
                    el.text.push_str(&String::from_utf8_lossy(t.as_ref()));
                }
            }
            Ok(Event::GeneralRef(r)) if skipped_depth == 0 => {
                if let Some(el) = stack.last_mut() {
                    let literal = format!("&{};", String::from_utf8_lossy(r.as_ref()));
                    let text = quick_xml::escape::unescape(&literal)
                        .map(|t| t.into_owned())
                        .unwrap_or(literal);
                    el.text.push_str(&text);
                }
            }
            Ok(Event::End(_)) => {
                if skipped_depth > 0 {
                    skipped_depth -= 1;
                } else if let Some(done) = stack.pop() {
                    attach(&mut stack, &mut root, done);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
    }
    while let Some(done) = stack.pop() {
        attach(&mut stack, &mut root, done);
    }
    root
}

/// A colour as written: sRGB, or a scheme slot resolved later through the colour map, each with
/// its luminance and tint modifiers.
#[derive(Debug, Clone, PartialEq)]
enum RawColor {
    Rgb(Color, Vec<(String, f32)>),
    Scheme(String, Vec<(String, f32)>),
}

/// The solid colour of a master's or layout's `<p:bg>`, resolved through `theme`'s colour map.
/// `None` for gradient and picture backgrounds, and when the part sets none.
pub(crate) fn background_color(bg: &XmlEl, theme: &ThemeRefs<'_>) -> Option<Color> {
    let fill = bg
        .path(&["bgPr", "solidFill"])
        .or_else(|| bg.child("bgRef"))?;
    RawColor::from_fill(fill)?.resolve(theme)
}

impl RawColor {
    fn from_fill(fill: &XmlEl) -> Option<Self> {
        let el = fill.children.first()?;
        let mods = el
            .children
            .iter()
            .filter_map(|m| {
                let val = m.attr("val")?.parse::<f32>().ok()?;
                Some((m.name.clone(), val / 100_000.0))
            })
            .collect();
        match el.name.as_str() {
            "srgbClr" => Some(Self::Rgb(hex(el.attr("val")?)?, mods)),
            "sysClr" => Some(Self::Rgb(
                hex(el.attr("lastClr").or_else(|| el.attr("val"))?)?,
                mods,
            )),
            "schemeClr" => {
                let slot = el.attr("val")?;
                (slot != "phClr").then(|| Self::Scheme(slot.to_owned(), mods))
            }
            _ => None,
        }
    }

    fn resolve(&self, theme: &ThemeRefs<'_>) -> Option<Color> {
        let (base, mods) = match self {
            Self::Rgb(color, mods) => (*color, mods),
            Self::Scheme(slot, mods) => {
                // The colour map PowerPoint writes for a new master, for parts that omit one.
                let standard = match slot.as_str() {
                    "tx1" => "dk1",
                    "bg1" => "lt1",
                    "tx2" => "dk2",
                    "bg2" => "lt2",
                    other => other,
                };
                let mapped = theme.clr_map.get(slot).map_or(standard, String::as_str);
                let value = *theme.colors.get(&mapped.to_ascii_lowercase())?;
                // Unmodified, the colour stays linked to the slot the part names.
                if mods.is_empty() {
                    return Some(match ThemeSlot::from_scheme_val(slot) {
                        Some(linked) => value.with_theme(linked),
                        None => value.literal(),
                    });
                }
                (value, mods)
            }
        };
        Some(apply_color_mods(base, mods).literal())
    }
}

fn hex(raw: &str) -> Option<Color> {
    Color::from_hex(&format!("#{}", raw.trim_start_matches('#')))
}

/// DrawingML `lumMod`, `lumOff`, `tint` and `shade`, applied in order. Other modifiers are
/// ignored; the result is used for preview and measurement, not written back.
fn apply_color_mods(color: Color, mods: &[(String, f32)]) -> Color {
    let (mut h, mut s, mut l) = rgb_to_hsl(color);
    let mut rgb = [color.r, color.g, color.b].map(|c| f32::from(c) / 255.0);
    for (name, value) in mods {
        match name.as_str() {
            "lumMod" => {
                l = (l * value).clamp(0.0, 1.0);
                rgb = hsl_to_rgb(h, s, l);
            }
            "lumOff" => {
                l = (l + value).clamp(0.0, 1.0);
                rgb = hsl_to_rgb(h, s, l);
            }
            "tint" => {
                rgb = rgb.map(|c| c * value + (1.0 - value));
                (h, s, l) = rgb_to_hsl(to_color(rgb, color.a));
            }
            "shade" => {
                rgb = rgb.map(|c| c * value);
                (h, s, l) = rgb_to_hsl(to_color(rgb, color.a));
            }
            _ => {}
        }
    }
    to_color(rgb, color.a)
}

fn to_color(rgb: [f32; 3], alpha: f32) -> Color {
    let [r, g, b] = rgb.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8);
    Color::rgba(r, g, b, alpha)
}

fn rgb_to_hsl(color: Color) -> (f32, f32, f32) {
    let [r, g, b] = [color.r, color.g, color.b].map(|c| f32::from(c) / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d.abs() < f32::EPSILON {
        return (0.0, 0.0, l);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = h * 6.0;
    let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match hp as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    [r + m, g + m, b + m]
}

/// Theme values that placeholder styles refer to.
pub(crate) struct ThemeRefs<'a> {
    pub(crate) colors: &'a HashMap<String, Color>,
    pub(crate) clr_map: &'a HashMap<String, String>,
    pub(crate) major_font: Option<&'a str>,
    pub(crate) minor_font: Option<&'a str>,
}

/// One level of the placeholder text-style chain, as written in the part.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct RawTextStyle {
    size_pt: Option<f32>,
    bold: Option<bool>,
    italic: Option<bool>,
    typeface: Option<String>,
    color: Option<RawColor>,
    align: Option<HAlign>,
    anchor: Option<VAlign>,
    spacing_pct: Option<i32>,
    spacing_pt: Option<f32>,
    insets: [Option<f32>; 4],
    wrap: Option<bool>,
}

fn flag(value: &str) -> Option<bool> {
    match value {
        "1" | "true" | "on" => Some(true),
        "0" | "false" | "off" => Some(false),
        _ => None,
    }
}

impl RawTextStyle {
    pub(crate) fn font_size(&self) -> Option<f32> {
        self.size_pt
    }

    /// Values set in `over` replace those in `self`.
    pub(crate) fn merge(&mut self, over: &Self) {
        fn take<T: Clone>(slot: &mut Option<T>, over: &Option<T>) {
            if over.is_some() {
                slot.clone_from(over);
            }
        }
        take(&mut self.size_pt, &over.size_pt);
        take(&mut self.bold, &over.bold);
        take(&mut self.italic, &over.italic);
        take(&mut self.typeface, &over.typeface);
        take(&mut self.color, &over.color);
        take(&mut self.align, &over.align);
        take(&mut self.anchor, &over.anchor);
        if over.spacing_pct.is_some() || over.spacing_pt.is_some() {
            self.spacing_pct = over.spacing_pct;
            self.spacing_pt = over.spacing_pt;
        }
        for (slot, value) in self.insets.iter_mut().zip(over.insets) {
            take(slot, &value);
        }
        take(&mut self.wrap, &over.wrap);
    }

    /// Paragraph and run defaults of an `<a:lvl1pPr>`.
    pub(crate) fn from_level(ppr: &XmlEl) -> Self {
        let mut style = Self {
            align: ppr.attr("algn").and_then(|a| match a {
                "l" => Some(HAlign::Left),
                "ctr" => Some(HAlign::Center),
                "r" => Some(HAlign::Right),
                "just" | "dist" | "thaiDist" | "justLow" => Some(HAlign::Justify),
                _ => None,
            }),
            ..Self::default()
        };
        if let Some(spacing) = ppr.child("lnSpc") {
            style.spacing_pct = spacing
                .child("spcPct")
                .and_then(|p| p.attr("val"))
                .and_then(|v| v.trim_end_matches('%').parse::<i32>().ok());
            style.spacing_pt = spacing
                .child("spcPts")
                .and_then(|p| p.attr("val"))
                .and_then(|v| v.parse::<f32>().ok())
                .map(|v| v / 100.0);
        }
        if let Some(rpr) = ppr.child("defRPr") {
            style.size_pt = rpr
                .attr("sz")
                .and_then(|v| v.parse::<f32>().ok())
                .map(|v| v / 100.0);
            style.bold = rpr.attr("b").and_then(flag);
            style.italic = rpr.attr("i").and_then(flag);
            style.typeface = rpr
                .child("latin")
                .and_then(|l| l.attr("typeface"))
                .filter(|t| !t.is_empty())
                .map(str::to_owned);
            style.color = rpr.child("solidFill").and_then(RawColor::from_fill);
        }
        style
    }

    /// Anchor, insets and wrapping of an `<a:bodyPr>`.
    fn from_body(body: &XmlEl) -> Self {
        let inset = |key| {
            body.attr(key)
                .and_then(|v| v.parse::<i64>().ok())
                .map(|emu| emu as f32 / EMU_PER_PT)
        };
        Self {
            anchor: body.attr("anchor").and_then(|a| match a {
                "t" => Some(VAlign::Top),
                "ctr" | "just" | "dist" => Some(VAlign::Middle),
                "b" => Some(VAlign::Bottom),
                _ => None,
            }),
            insets: [inset("lIns"), inset("tIns"), inset("rIns"), inset("bIns")],
            wrap: body.attr("wrap").and_then(|w| match w {
                "square" => Some(true),
                "none" => Some(false),
                _ => None,
            }),
            ..Self::default()
        }
    }

    /// The `lstStyle` levels 2–9 a placeholder shape sets itself, in order.
    pub(crate) fn deeper_levels_of_shape(sp: &XmlEl) -> Vec<Self> {
        let list = sp.child("txBody").and_then(|body| body.child("lstStyle"));
        (2..=LIST_LEVELS)
            .map(|n| {
                list.and_then(|l| l.child(&format!("lvl{n}pPr")))
                    .map(Self::from_level)
                    .unwrap_or_default()
            })
            .collect()
    }

    /// The style a placeholder shape sets itself: its `<a:bodyPr>` and first `lstStyle` level.
    pub(crate) fn of_shape(sp: &XmlEl) -> Self {
        let Some(body) = sp.child("txBody") else {
            return Self::default();
        };
        let mut style = body
            .child("bodyPr")
            .map(Self::from_body)
            .unwrap_or_default();
        if let Some(list) = body.child("lstStyle") {
            for level in ["defPPr", "lvl1pPr"] {
                if let Some(props) = list.child(level) {
                    style.merge(&Self::from_level(props));
                }
            }
        }
        style
    }

    /// Resolve theme references and fill PowerPoint's defaults for anything left unset.
    pub(crate) fn resolve(&self, theme: &ThemeRefs<'_>) -> TemplateTextStyle {
        let typeface = self.typeface.as_deref().unwrap_or("+mn-lt");
        let font_family = match typeface {
            "+mj-lt" => theme.major_font.map(str::to_owned),
            "+mn-lt" => theme.minor_font.map(str::to_owned),
            other if other.starts_with('+') => None,
            other => Some(other.to_owned()),
        };
        let color = self
            .color
            .clone()
            .unwrap_or_else(|| RawColor::Scheme("tx1".into(), Vec::new()))
            .resolve(theme);
        let (line_spacing_pct, line_spacing_pt) = match (self.spacing_pct, self.spacing_pt) {
            (None, None) => (Some(SINGLE_SPACING_PCT), None),
            other => other,
        };
        let mut insets = DEFAULT_INSETS_PT;
        for (slot, value) in insets.iter_mut().zip(self.insets) {
            if let Some(value) = value {
                *slot = value;
            }
        }
        TemplateTextStyle {
            font_size_pt: Some(self.size_pt.unwrap_or(DEFAULT_FONT_SIZE_PT)),
            font_size_from_content: false,
            bold: Some(self.bold.unwrap_or(false)),
            italic: Some(self.italic.unwrap_or(false)),
            font_family,
            color,
            align: Some(self.align.unwrap_or(HAlign::Left)),
            anchor: Some(self.anchor.unwrap_or(VAlign::Top)),
            line_spacing_pct,
            line_spacing_pt,
            insets_pt: Some(insets),
            wrap: Some(self.wrap.unwrap_or(true)),
        }
    }
}

/// The paragraph levels a text style defines, `lvl1pPr` to `lvl9pPr`.
pub(crate) const LIST_LEVELS: usize = 9;

/// The master's colour map and `txStyles` levels.
#[derive(Debug, Default)]
pub(crate) struct MasterStyles {
    pub(crate) clr_map: HashMap<String, String>,
    /// Levels 1–9 of each style, in order.
    title: Vec<RawTextStyle>,
    body: Vec<RawTextStyle>,
    other: Vec<RawTextStyle>,
}

impl MasterStyles {
    pub(crate) fn from_tree(master: &XmlEl) -> Self {
        let levels = |name| {
            (1..=LIST_LEVELS)
                .map(|n| {
                    master
                        .path(&["txStyles", name, &format!("lvl{n}pPr")])
                        .map(RawTextStyle::from_level)
                        .unwrap_or_default()
                })
                .collect()
        };
        Self {
            clr_map: master.child("clrMap").map(clr_map_of).unwrap_or_default(),
            title: levels("titleStyle"),
            body: levels("bodyStyle"),
            other: levels("otherStyle"),
        }
    }

    /// The `txStyles` entry for a placeholder of `kind` at paragraph `level` (1–9).
    pub(crate) fn for_kind_level(&self, kind: Option<&str>, level: usize) -> Option<&RawTextStyle> {
        let levels = match kind {
            Some("title" | "ctrTitle") => &self.title,
            Some("dt" | "ftr" | "hdr" | "sldNum") => &self.other,
            _ => &self.body,
        };
        levels.get(level.checked_sub(1)?)
    }
}

pub(crate) fn clr_map_of(el: &XmlEl) -> HashMap<String, String> {
    el.attrs.iter().cloned().collect()
}

/// A layout's `<p:clrMapOvr><a:overrideClrMapping>`, when it replaces the master's colour map.
pub(crate) fn clr_map_override(layout: &XmlEl) -> Option<HashMap<String, String>> {
    layout
        .path(&["clrMapOvr", "overrideClrMapping"])
        .map(clr_map_of)
}

/// The presentation's `defaultTextStyle` levels 1–9, in order.
pub(crate) fn presentation_default(presentation: &XmlEl) -> Vec<RawTextStyle> {
    (1..=LIST_LEVELS)
        .map(|n| {
            presentation
                .path(&["defaultTextStyle", &format!("lvl{n}pPr")])
                .map(RawTextStyle::from_level)
                .unwrap_or_default()
        })
        .collect()
}

/// Footer text and slide-number fields can carry their size on the paragraph or run itself.
pub(crate) fn chrome_font_size(sp: &XmlEl) -> Option<f32> {
    let body = sp.child("txBody")?;
    let paragraph = body
        .children
        .iter()
        .filter(|p| p.name == "p")
        .find(|p| {
            p.children
                .iter()
                .any(|run| matches!(run.name.as_str(), "r" | "fld"))
        })
        .or_else(|| body.child("p"))?;
    let first_run = paragraph.children.iter().find(|run| {
        matches!(run.name.as_str(), "r" | "fld")
            && run.child("t").is_some_and(|t| !t.text.is_empty())
    });
    first_run
        .and_then(|run| run.child("rPr")?.attr("sz"))
        .or_else(|| paragraph.path(&["pPr", "defRPr"])?.attr("sz"))
        .or_else(|| {
            if first_run.is_some() {
                return None;
            }
            paragraph.child("endParaRPr")?.attr("sz")
        })
        .and_then(|sz| sz.parse::<u32>().ok())
        .filter(|&sz| (100..=400_000).contains(&sz))
        .map(|sz| sz as f32 / 100.0)
}

/// The literal text of a placeholder shape, paragraphs separated by line breaks.
pub(crate) fn shape_text(sp: &XmlEl) -> Option<String> {
    let body = sp.child("txBody")?;
    let paragraphs: Vec<String> = body
        .children
        .iter()
        .filter(|p| p.name == "p")
        .map(|p| {
            let mut runs = Vec::new();
            p.find_all("t", &mut runs);
            runs.iter().map(|t| t.text.as_str()).collect::<String>()
        })
        .collect();
    let text = paragraphs.join("\n");
    (!text.trim().is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(xml: &str) -> XmlEl {
        parse_tree(xml).unwrap()
    }

    #[test]
    fn a_level_reads_size_weight_face_colour_and_spacing() {
        let level = tree(
            r#"<a:lvl1pPr xmlns:a="a" algn="ctr"><a:lnSpc><a:spcPct val="90000"/></a:lnSpc>
            <a:defRPr sz="6400" b="0" i="1"><a:solidFill><a:schemeClr val="tx2"/></a:solidFill>
            <a:latin typeface="+mj-lt"/></a:defRPr></a:lvl1pPr>"#,
        );
        let style = RawTextStyle::from_level(&level);
        let colors = HashMap::from([("lt2".to_owned(), Color::rgb(1, 2, 3))]);
        let clr_map = HashMap::from([("tx2".to_owned(), "lt2".to_owned())]);
        let resolved = style.resolve(&ThemeRefs {
            colors: &colors,
            clr_map: &clr_map,
            major_font: Some("Heading Face"),
            minor_font: Some("Body Face"),
        });
        assert_eq!(resolved.font_size_pt, Some(64.0));
        assert_eq!(resolved.bold, Some(false));
        assert_eq!(resolved.italic, Some(true));
        assert_eq!(resolved.font_family.as_deref(), Some("Heading Face"));
        assert_eq!(resolved.color, Some(Color::rgb(1, 2, 3)));
        assert_eq!(resolved.align, Some(HAlign::Center));
        assert_eq!(resolved.line_spacing_pct, Some(90_000));
        assert_eq!(resolved.insets_pt, Some(DEFAULT_INSETS_PT));
    }

    #[test]
    fn luminance_modifiers_darken_a_scheme_colour() {
        let white = Color::rgb(255, 255, 255);
        let darker = apply_color_mods(white, &[("lumMod".into(), 0.5)]);
        assert_eq!((darker.r, darker.g, darker.b), (128, 128, 128));
    }

    #[test]
    fn shape_text_joins_runs_and_fields() {
        let sp = tree(
            r#"<p:sp xmlns:p="p" xmlns:a="a"><p:txBody><a:bodyPr/><a:lstStyle/>
            <a:p><a:r><a:t>IBM </a:t></a:r><a:r><a:t>Quantum &amp; Co</a:t></a:r></a:p>
            </p:txBody></p:sp>"#,
        );
        assert_eq!(shape_text(&sp).as_deref(), Some("IBM Quantum & Co"));
    }
}
