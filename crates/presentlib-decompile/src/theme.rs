//! OOXML theme, color scheme, color modifiers, slide master, and slide layout resolution.

use std::collections::HashMap;

use presentlib_ir::{Color, Gradient, GradientKind, GradientStop};
use presentlib_layout::Rect;
use presentlib_style::Background;

use crate::package::{PptxPackage, resolve_rel_target};
use crate::xml_util::XmlNode;
use presentlib_ir::units::{EMU_PER_PT, OOXML_ANGLE_UNITS_PER_DEG, OOXML_PCT_UNITS};

#[derive(Debug, Clone)]
pub struct PptxTheme {
    pub colors: HashMap<String, Color>,
    pub heading_font: String,
    pub body_font: String,
    pub clr_map: HashMap<String, String>,
}

impl Default for PptxTheme {
    fn default() -> Self {
        let mut colors = HashMap::new();
        colors.insert("dk1".into(), Color::rgb(0, 0, 0));
        colors.insert("lt1".into(), Color::rgb(255, 255, 255));
        colors.insert("dk2".into(), Color::rgb(68, 84, 106));
        colors.insert("lt2".into(), Color::rgb(231, 230, 230));
        colors.insert("accent1".into(), Color::DEFAULT_PRIMARY);
        colors.insert("accent2".into(), Color::rgb(105, 41, 196));
        colors.insert("accent3".into(), Color::rgb(17, 146, 232));
        colors.insert("accent4".into(), Color::rgb(0, 157, 154));
        colors.insert("accent5".into(), Color::rgb(159, 24, 83));
        colors.insert("accent6".into(), Color::rgb(250, 77, 86));
        colors.insert("hlink".into(), Color::DEFAULT_PRIMARY);
        colors.insert("folHlink".into(), Color::rgb(105, 41, 196));

        let mut clr_map = HashMap::new();
        for (k, v) in [
            ("bg1", "lt1"),
            ("tx1", "dk1"),
            ("bg2", "lt2"),
            ("tx2", "dk2"),
            ("accent1", "accent1"),
            ("accent2", "accent2"),
            ("accent3", "accent3"),
            ("accent4", "accent4"),
            ("accent5", "accent5"),
            ("accent6", "accent6"),
            ("hlink", "hlink"),
            ("folHlink", "folHlink"),
        ] {
            clr_map.insert(k.into(), v.into());
        }

        let default_theme = presentlib_ir::Theme::default_theme();
        Self {
            colors,
            heading_font: default_theme.heading_font,
            body_font: default_theme.body_font,
            clr_map,
        }
    }
}

/// Theme and color-map override used to resolve OOXML colors.
#[derive(Clone, Copy)]
pub(crate) struct ColorScope<'a> {
    pub(crate) theme: &'a PptxTheme,
    pub(crate) clr_map_ovr: Option<&'a HashMap<String, String>>,
}

#[derive(Debug, Clone, Default)]
pub struct PlaceholderInfo {
    pub rect: Option<Rect>,
    /// The bullet of each paragraph level, from the master's text styles and the master and
    /// layout placeholders' list styles.
    pub bullets: crate::text::ListBullets,
}

#[derive(Debug, Clone, Default)]
pub struct LayoutInheritance {
    pub layout_path: Option<String>,
    pub background: Option<Background>,
    /// Keyed by `(ph_type, ph_idx)` where `ph_type` is e.g. `"title"`, `"body"`, `""`.
    pub placeholders: HashMap<(String, String), PlaceholderInfo>,
    pub clr_map_override: Option<HashMap<String, String>>,
    pub artwork: Vec<(String, XmlNode)>,
    /// The nearest `<p:bg>` as written, so it can be resolved again through a colour map that
    /// replaces the one it was first resolved with.
    pub background_xml: Option<XmlNode>,
}

impl PptxTheme {
    pub fn load_from_package(pkg: &mut PptxPackage<'_>) -> Self {
        let mut theme = Self::default();
        if let Ok(Some(root)) = pkg.read_xml("ppt/theme/theme1.xml") {
            theme.parse_theme_xml(&root);
        }
        if let Ok(Some(master)) = pkg.read_xml("ppt/slideMasters/slideMaster1.xml")
            && let Some(clr_map) = master.child("clrMap")
        {
            for (k, v) in &clr_map.attrs {
                theme.clr_map.insert(k.clone(), v.clone());
            }
        }
        theme
    }

    /// The theme of one slide master, with that master's colour map. Falls back to the first
    /// theme when the master has no theme relationship.
    pub fn load_for_master(pkg: &mut PptxPackage<'_>, master_path: &str) -> Self {
        let theme_path = pkg
            .read_rels_for(master_path)
            .values()
            .find(|r| r.rel_type.ends_with("/theme"))
            .map(|r| resolve_rel_target(master_path, &r.target))
            .unwrap_or_else(|| "ppt/theme/theme1.xml".to_owned());
        let mut theme = Self::default();
        if let Ok(Some(root)) = pkg.read_xml(&theme_path) {
            theme.parse_theme_xml(&root);
        }
        if let Ok(Some(master)) = pkg.read_xml(master_path)
            && let Some(clr_map) = master.child("clrMap")
        {
            for (k, v) in &clr_map.attrs {
                theme.clr_map.insert(k.clone(), v.clone());
            }
        }
        theme
    }

    fn parse_theme_xml(&mut self, root: &XmlNode) {
        let Some(elements) = root.child("themeElements") else {
            return;
        };
        if let Some(clr_scheme) = elements.child("clrScheme") {
            for child in clr_scheme.children_elements() {
                if let Some(c) = parse_color_node_raw(child) {
                    self.colors.insert(child.local_name.clone(), c);
                }
            }
        }
        if let Some(font_scheme) = elements.child("fontScheme") {
            if let Some(major) = font_scheme.child("majorFont")
                && let Some(latin) = major.child("latin")
                && let Some(tf) = latin.attr("typeface")
                && !tf.is_empty()
            {
                self.heading_font = tf.to_string();
            }
            if let Some(minor) = font_scheme.child("minorFont")
                && let Some(latin) = minor.child("latin")
                && let Some(tf) = latin.attr("typeface")
                && !tf.is_empty()
            {
                self.body_font = tf.to_string();
            }
        }
    }

    #[cfg(test)]
    pub fn resolve_color(&self, container: &XmlNode) -> Option<Color> {
        self.resolve_color_with_map(container, None)
    }

    pub fn resolve_color_with_map(
        &self,
        container: &XmlNode,
        clr_map_ovr: Option<&HashMap<String, String>>,
    ) -> Option<Color> {
        // Container might itself be a color element (`srgbClr`, `schemeClr`, `prstClr`, `sysClr`)
        // or wrap one (e.g., `solidFill`, `gs`).
        let color_el = if matches!(
            container.local_name.as_str(),
            "srgbClr" | "schemeClr" | "sysClr" | "prstClr"
        ) {
            container
        } else {
            container.children_elements().find(|c| {
                matches!(
                    c.local_name.as_str(),
                    "srgbClr" | "schemeClr" | "sysClr" | "prstClr"
                )
            })?
        };

        let mut base = match color_el.local_name.as_str() {
            "srgbClr" => parse_hex6(color_el.attr("val")?)?,
            "sysClr" => parse_hex6(color_el.attr("lastClr").or_else(|| color_el.attr("val"))?)?,
            "prstClr" => preset_color(color_el.attr("val")?)?,
            "schemeClr" => {
                let raw = color_el.attr("val")?;
                let mapped = clr_map_ovr
                    .and_then(|m| m.get(raw))
                    .or_else(|| self.clr_map.get(raw))
                    .map(|s| s.as_str())
                    .unwrap_or(raw);
                *self
                    .colors
                    .get(mapped)
                    .or_else(|| self.colors.get(raw))
                    .unwrap_or(&Color::BLACK)
            }
            _ => return None,
        };

        // Apply OOXML color modifiers in order
        for m in color_el.children_elements() {
            let val = m.attr_f32("val").unwrap_or(0.0) / OOXML_PCT_UNITS;
            match m.local_name.as_str() {
                "alpha" => base.a = val.clamp(0.0, 1.0),
                "tint" => base = apply_tint(base, val),
                "shade" => base = apply_shade(base, val),
                "lumMod" => base = apply_lum_mod(base, val),
                "lumOff" => base = apply_lum_off(base, val),
                _ => {}
            }
        }
        Some(base)
    }

    pub fn resolve_fill(
        &self,
        parent: &XmlNode,
        clr_map_ovr: Option<&HashMap<String, String>>,
    ) -> Option<Background> {
        if parent.child("noFill").is_some() {
            return None;
        }
        if let Some(solid) = parent.child("solidFill") {
            return self
                .resolve_color_with_map(solid, clr_map_ovr)
                .map(Background::Solid);
        }
        if let Some(grad) = parent.child("gradFill")
            && let Some(gs_lst) = grad.child("gsLst")
        {
            let mut stops = Vec::new();
            for gs in gs_lst.children_named("gs") {
                let pos = gs.attr_f32("pos").unwrap_or(0.0) / OOXML_PCT_UNITS;
                if let Some(c) = self.resolve_color_with_map(gs, clr_map_ovr) {
                    stops.push(GradientStop {
                        color: c,
                        pos: pos.clamp(0.0, 1.0),
                    });
                }
            }
            if !stops.is_empty() {
                if let Some(path) = grad.child("path")
                    && path.attr("path").is_some_and(|p| p == "circle")
                {
                    let ftr = path.child("fillToRect");
                    let cx = ftr
                        .and_then(|f| f.attr_f32("l"))
                        .map(|v| (v / OOXML_PCT_UNITS).clamp(0.0, 1.0))
                        .unwrap_or(0.5);
                    let cy = ftr
                        .and_then(|f| f.attr_f32("t"))
                        .map(|v| (v / OOXML_PCT_UNITS).clamp(0.0, 1.0))
                        .unwrap_or(0.5);
                    return Some(Background::Gradient(Gradient {
                        kind: GradientKind::Radial { cx, cy },
                        angle: 0.0,
                        corner: None,
                        stops,
                    }));
                }
                let angle = grad
                    .child("lin")
                    .and_then(|l| l.attr_f32("ang"))
                    .map(|a| (a / OOXML_ANGLE_UNITS_PER_DEG + 90.0).rem_euclid(360.0))
                    .unwrap_or(180.0);
                return Some(Background::Gradient(Gradient {
                    kind: GradientKind::Linear,
                    angle,
                    corner: None,
                    stops,
                }));
            }
        }
        None
    }
}

pub fn load_slide_inheritance(
    pkg: &mut PptxPackage<'_>,
    slide_path: &str,
    slide_rels: &HashMap<String, crate::package::Relationship>,
    theme: &PptxTheme,
    show_master_shapes: bool,
) -> LayoutInheritance {
    let mut info = LayoutInheritance::default();

    // Find slideLayout relationship
    let layout_path = slide_rels
        .values()
        .find(|r| r.rel_type.ends_with("/slideLayout"))
        .map(|r| resolve_rel_target(slide_path, &r.target));

    let Some(layout_path) = layout_path else {
        return info;
    };

    info.layout_path = Some(layout_path.clone());

    // Find slideMaster from slideLayout's rels
    let layout_rels = pkg.read_rels_for(&layout_path);
    let master_path = layout_rels
        .values()
        .find(|r| r.rel_type.ends_with("/slideMaster"))
        .map(|r| resolve_rel_target(&layout_path, &r.target));

    let layout_xml = pkg.read_xml(&layout_path).ok().flatten();
    let show_master_shapes = show_master_shapes
        && layout_xml
            .as_ref()
            .is_none_or(|xml| !matches!(xml.attr("showMasterSp"), Some("0" | "false")));
    // Apply master first, then layout overrides
    if let Some(mp) = master_path
        && let Ok(Some(master_xml)) = pkg.read_xml(&mp)
    {
        if let Some(clr_map) = master_xml.child("clrMap") {
            let mut m = HashMap::new();
            for (k, v) in &clr_map.attrs {
                m.insert(k.clone(), v.clone());
            }
            info.clr_map_override = Some(m);
        }
        extract_bg_and_placeholders(&master_xml, theme, &mut info);
        if show_master_shapes {
            collect_artwork(&master_xml, &mp, &mut info);
        }
    }

    if let Some(layout_xml) = layout_xml {
        // A layout can replace the master's colour map; its background and everything on the
        // slide then resolve through the replacement.
        if let Some(mapping) = clr_map_override_of(&layout_xml) {
            info.clr_map_override = Some(mapping);
            // An inherited master background resolves through the layout's colour map.
            if let Some(bg) = &info.background_xml {
                info.background = resolve_background(bg, theme, info.clr_map_override.as_ref())
                    .or(info.background.take());
            }
        }
        extract_bg_and_placeholders(&layout_xml, theme, &mut info);
        collect_artwork(&layout_xml, &layout_path, &mut info);
    }

    info
}

/// A part's `<p:clrMapOvr><a:overrideClrMapping>`, when it replaces the colour map.
pub(crate) fn clr_map_override_of(part: &XmlNode) -> Option<HashMap<String, String>> {
    let mapping = part.child("clrMapOvr")?.child("overrideClrMapping")?;
    Some(mapping.attrs.iter().cloned().collect())
}

/// The slide master a slide's layout belongs to.
pub(crate) fn slide_master_path(pkg: &mut PptxPackage<'_>, slide_path: &str) -> Option<String> {
    let layout = pkg
        .read_rels_for(slide_path)
        .values()
        .find(|r| r.rel_type.ends_with("/slideLayout"))
        .map(|r| resolve_rel_target(slide_path, &r.target))?;
    pkg.read_rels_for(&layout)
        .values()
        .find(|r| r.rel_type.ends_with("/slideMaster"))
        .map(|r| resolve_rel_target(&layout, &r.target))
}

fn collect_artwork(root: &XmlNode, part: &str, info: &mut LayoutInheritance) {
    let Some(tree) = root.child("cSld").and_then(|slide| slide.child("spTree")) else {
        return;
    };
    let mut tree = tree.clone();
    tree.children.retain(|child| {
        let crate::xml_util::XmlChild::Element(shape) = child else {
            return false;
        };
        matches!(
            shape.local_name.as_str(),
            "sp" | "grpSp" | "pic" | "graphicFrame" | "cxnSp" | "AlternateContent"
        ) && !shape
            .children_elements()
            .any(|nv| nv.child("nvPr").and_then(|pr| pr.child("ph")).is_some())
    });
    if !tree.children.is_empty() {
        info.artwork.push((part.to_owned(), tree));
    }
}

/// A `<p:bg>`'s fill, resolved through `clr_map`.
pub(crate) fn resolve_background(
    bg: &XmlNode,
    theme: &PptxTheme,
    clr_map: Option<&HashMap<String, String>>,
) -> Option<Background> {
    if let Some(bg_pr) = bg.child("bgPr") {
        return theme.resolve_fill(bg_pr, clr_map);
    }
    let bg_ref = bg.child("bgRef")?;
    theme
        .resolve_color_with_map(bg_ref, clr_map)
        .map(Background::Solid)
}

fn extract_bg_and_placeholders(root: &XmlNode, theme: &PptxTheme, info: &mut LayoutInheritance) {
    let Some(csld) = root.child("cSld") else {
        return;
    };
    if let Some(bg) = csld.child("bg") {
        info.background_xml = Some(bg.clone());
        if let Some(fill) = resolve_background(bg, theme, info.clr_map_override.as_ref()) {
            info.background = Some(fill);
        }
    }

    let tx_styles = root.child("txStyles");
    if let Some(sp_tree) = csld.child("spTree") {
        for sp in sp_tree.children_named("sp") {
            let Some(ph) = sp
                .child("nvSpPr")
                .and_then(|n| n.child("nvPr"))
                .and_then(|n| n.child("ph"))
            else {
                continue;
            };
            let ph_type = ph.attr("type").unwrap_or("").to_string();
            let ph_idx = ph.attr("idx").unwrap_or("").to_string();
            // A layout placeholder without its own frame keeps the master's, matched by type
            // (a layout footer idx="12" inherits the master footer idx="3"). A master has only
            // title, body and footer placeholders: a cover title inherits the title, and a
            // subtitle or content slot of any type (an untyped `obj` too) inherits the body.
            let master_kind = master_placeholder_type(&ph_type);
            let rect = sp
                .child("spPr")
                .and_then(|p| p.child("xfrm"))
                .and_then(parse_xfrm_rect)
                .or_else(|| {
                    let inherited = |(kind, _): &&(String, String)| {
                        !kind.is_empty() && (*kind == ph_type || kind == master_kind)
                    };
                    info.placeholders
                        .iter()
                        .filter(|(key, entry)| inherited(key) && entry.rect.is_some())
                        .min_by_key(|(key, _)| key.1.clone())
                        .and_then(|(_, entry)| entry.rect)
                });

            // Bullets: the shape's own list style, over the master placeholder it inherits from
            // (on a layout) or the master's text style for its kind (on the master).
            let base = match tx_styles {
                Some(styles) => crate::text::list_bullets(styles.child(match master_kind {
                    "title" => "titleStyle",
                    "body" => "bodyStyle",
                    _ => "otherStyle",
                })),
                None => info
                    .placeholders
                    .get(&(ph_type.clone(), ph_idx.clone()))
                    .or_else(|| {
                        info.placeholders
                            .iter()
                            .filter(|((kind, _), _)| {
                                !kind.is_empty() && (*kind == ph_type || kind == master_kind)
                            })
                            .min_by_key(|((_, idx), _)| idx.clone())
                            .map(|(_, entry)| entry)
                    })
                    .map(|entry| entry.bullets)
                    .unwrap_or_default(),
            };
            let own = crate::text::list_bullets(
                sp.child("txBody").and_then(|body| body.child("lstStyle")),
            );
            let mut bullets = base;
            for (slot, value) in bullets.iter_mut().zip(own) {
                if value.is_some() {
                    *slot = value;
                }
            }

            let entry = info.placeholders.entry((ph_type, ph_idx)).or_default();
            if rect.is_some() {
                entry.rect = rect;
            }
            entry.bullets = bullets;
        }
    }
}

/// The slide master placeholder type a layout placeholder of `ph_type` inherits from.
fn master_placeholder_type(ph_type: &str) -> &str {
    match ph_type {
        "title" | "ctrTitle" => "title",
        "dt" | "ftr" | "sldNum" | "hdr" => ph_type,
        _ => "body",
    }
}

pub fn parse_xfrm_rect(xfrm: &XmlNode) -> Option<Rect> {
    let off = xfrm.child("off")?;
    let ext = xfrm.child("ext")?;
    let x = off.attr_i64("x")? as f32 / EMU_PER_PT;
    let y = off.attr_i64("y")? as f32 / EMU_PER_PT;
    let width = ext.attr_i64("cx")? as f32 / EMU_PER_PT;
    let height = ext.attr_i64("cy")? as f32 / EMU_PER_PT;
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

fn parse_color_node_raw(parent: &XmlNode) -> Option<Color> {
    if let Some(srgb) = parent.child("srgbClr") {
        return parse_hex6(srgb.attr("val")?);
    }
    if let Some(sys) = parent.child("sysClr") {
        return parse_hex6(sys.attr("lastClr").or_else(|| sys.attr("val"))?);
    }
    None
}

pub fn parse_hex6(s: &str) -> Option<Color> {
    let hex = s.trim().trim_start_matches('#');
    if !hex.is_ascii() || hex.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some(Color::rgb(r, g, b))
}

fn preset_color(name: &str) -> Option<Color> {
    match name.to_ascii_lowercase().as_str() {
        "black" => Some(Color::BLACK),
        "white" => Some(Color::WHITE),
        "red" => Some(Color::rgb(255, 0, 0)),
        "green" => Some(Color::rgb(0, 128, 0)),
        "blue" => Some(Color::rgb(0, 0, 255)),
        "gray" | "grey" => Some(Color::rgb(128, 128, 128)),
        "yellow" => Some(Color::rgb(255, 255, 0)),
        "orange" => Some(Color::rgb(255, 165, 0)),
        "purple" => Some(Color::rgb(128, 0, 128)),
        _ => None,
    }
}

fn apply_tint(c: Color, tint: f32) -> Color {
    let t = tint.clamp(0.0, 1.0);
    let mix = |ch: u8| -> u8 {
        let v = (ch as f32) * t + 255.0 * (1.0 - t);
        v.round().clamp(0.0, 255.0) as u8
    };
    Color::rgba(mix(c.r), mix(c.g), mix(c.b), c.a)
}

fn apply_shade(c: Color, shade: f32) -> Color {
    let s = shade.clamp(0.0, 1.0);
    let mix = |ch: u8| -> u8 { ((ch as f32) * s).round().clamp(0.0, 255.0) as u8 };
    Color::rgba(mix(c.r), mix(c.g), mix(c.b), c.a)
}

fn rgb_to_hsl(c: Color) -> (f32, f32, f32) {
    let r = c.r as f32 / 255.0;
    let g = c.g as f32 / 255.0;
    let b = c.b as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 {
        d / (2.0 - max - min)
    } else {
        d / (max + min)
    };
    let h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    } / 6.0;
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32, a: f32) -> Color {
    let l = l.clamp(0.0, 1.0);
    let s = s.clamp(0.0, 1.0);
    if s < 1e-6 {
        let v = (l * 255.0).round().clamp(0.0, 255.0) as u8;
        return Color::rgba(v, v, v, a);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    let hue2rgb = |mut t: f32| -> u8 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        let v = if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        };
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    Color::rgba(
        hue2rgb(h + 1.0 / 3.0),
        hue2rgb(h),
        hue2rgb(h - 1.0 / 3.0),
        a,
    )
}

fn apply_lum_mod(c: Color, factor: f32) -> Color {
    let (h, s, l) = rgb_to_hsl(c);
    hsl_to_rgb(h, s, (l * factor).clamp(0.0, 1.0), c.a)
}

fn apply_lum_off(c: Color, offset: f32) -> Color {
    let (h, s, l) = rgb_to_hsl(c);
    hsl_to_rgb(h, s, (l + offset).clamp(0.0, 1.0), c.a)
}

#[cfg(test)]
mod placeholder_tests {
    use super::*;

    #[test]
    fn a_layout_placeholder_without_a_frame_keeps_the_master_frame_of_its_type() {
        let part = |root: &str, idx: &str, xfrm: &str| {
            crate::xml_util::parse_xml(&format!(
                r#"<p:{root} xmlns:p="p" xmlns:a="a"><p:cSld><p:spTree><p:sp>
                <p:nvSpPr><p:nvPr><p:ph type="ftr" idx="{idx}"/></p:nvPr></p:nvSpPr>
                <p:spPr>{xfrm}</p:spPr></p:sp></p:spTree></p:cSld></p:{root}>"#
            ))
            .unwrap()
        };
        let master = part(
            "sldMaster",
            "3",
            r#"<a:xfrm><a:off x="12700" y="25400"/><a:ext cx="127000" cy="254000"/></a:xfrm>"#,
        );
        let layout = part("sldLayout", "12", "");
        let theme = PptxTheme::default();
        let mut info = LayoutInheritance::default();
        extract_bg_and_placeholders(&master, &theme, &mut info);
        extract_bg_and_placeholders(&layout, &theme, &mut info);
        let rect = info.placeholders[&("ftr".to_owned(), "12".to_owned())]
            .rect
            .unwrap();
        assert_eq!(
            (rect.x, rect.y, rect.width, rect.height),
            (1.0, 2.0, 10.0, 20.0)
        );
    }
}
