//! Corporate `.pptx` / `.potx` template data: theme, layouts, placeholders and the parts that
//! are copied through to the output package.
//!
//! Loading a template from a file lives in `presentlib-parse`; this module only holds the data
//! and the lookups over it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::theme::{Color, Theme};
use crate::{HAlign, VAlign};

/// The first-level text style a layout placeholder gives its text once the layout, master
/// placeholder, master `txStyles` and presentation defaults are resolved.
///
/// `None` means the template did not say (or the value could not be resolved, such as a colour
/// with an unknown scheme slot); slides then keep presentlib's own value and write it out.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TemplateTextStyle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    /// Latin typeface with theme references (`+mj-lt`, `+mn-lt`) resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align: Option<HAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub anchor: Option<VAlign>,
    /// `<a:lnSpc><a:spcPct val>` in 1/100,000ths of single spacing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_spacing_pct: Option<i32>,
    /// `<a:lnSpc><a:spcPts val>` in points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_spacing_pt: Option<f32>,
    /// `<a:bodyPr>` insets in points: left, top, right, bottom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insets_pt: Option<[f32; 4]>,
    /// `<a:bodyPr wrap>`: `true` for `square`, `false` for `none`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
}

impl TemplateTextStyle {
    /// Whether no property is known.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplatePlaceholder {
    pub ph_type: Option<String>,
    pub ph_idx: Option<String>,
    pub x_pt: f32,
    pub y_pt: f32,
    pub width_pt: f32,
    pub height_pt: f32,
    /// Text style slides inherit from this placeholder.
    #[serde(default, skip_serializing_if = "TemplateTextStyle::is_empty")]
    pub text: TemplateTextStyle,
    /// Literal text of a footer, header or date placeholder on the layout, such as a company
    /// name in the footer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_text: Option<String>,
}

impl TemplatePlaceholder {
    /// The `placeholder="..."` value that binds exactly this placeholder on its layout.
    pub fn binding_spec(&self) -> String {
        match (&self.ph_idx, self.ph_type.as_deref()) {
            (Some(idx), _) => format!("idx:{idx}"),
            (None, Some(kind)) => kind.to_owned(),
            (None, None) => "idx:0".to_owned(),
        }
    }

    /// Whether two placeholders are the same layout slot.
    pub fn same_slot(&self, other: &Self) -> bool {
        self.ph_type == other.ph_type && self.ph_idx == other.ph_idx
    }

    /// Whether the emitter can preserve this placeholder on the authored object.
    pub fn accepts(&self, kind: &crate::NodeKind) -> bool {
        use crate::NodeKind;
        match self.ph_type.as_deref() {
            Some("chart") => matches!(kind, NodeKind::Chart(_)),
            Some("tbl") => matches!(kind, NodeKind::Table { .. }),
            Some("pic") => matches!(kind, NodeKind::Image { .. }),
            Some("media") => matches!(kind, NodeKind::Media { .. }),
            Some("ftr" | "hdr" | "dt" | "sldNum") => matches!(kind, NodeKind::Text { .. }),
            _ => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateSlideLayout {
    pub name: String,
    pub zip_path: String,
    pub layout_num: usize,
    pub placeholders: Vec<TemplatePlaceholder>,
    /// The slide master the layout belongs to, and that master's name.
    #[serde(default)]
    pub master_path: Option<String>,
    #[serde(default)]
    pub master_name: Option<String>,
    /// The layout's effective theme colours: its master's theme, with presentlib's tokens
    /// resolved through the layout's colour map (its own override, else the master's).
    /// Empty when the layout's master could not be read; the package-level colours apply.
    #[serde(default)]
    pub theme_colors: HashMap<String, Color>,
    /// Its master's theme fonts.
    #[serde(default)]
    pub heading_font: Option<String>,
    #[serde(default)]
    pub body_font: Option<String>,
    /// The layout's effective solid background (its own, else its master's), through its
    /// colour map. `None` for picture or gradient backgrounds.
    #[serde(default)]
    pub background: Option<Color>,
}

impl TemplateSlideLayout {
    /// The placeholder a `placeholder="..."` value binds on this layout.
    pub fn placeholder(&self, spec: &str) -> Result<&TemplatePlaceholder, &'static str> {
        match_placeholder_in_layout(self, spec)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateZipEntry {
    pub zip_path: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct TemplatePackage {
    pub theme_colors: HashMap<String, Color>,
    pub heading_font: Option<String>,
    pub body_font: Option<String>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub layouts: Vec<TemplateSlideLayout>,
    pub master_paths: Vec<String>,
    pub preserved_entries: Vec<TemplateZipEntry>,
    pub extra_default_types: Vec<(String, String)>,
    pub extra_override_types: Vec<(String, String)>,
    pub max_media_index: usize,
    /// The template's `<p:defaultTextStyle>` element, verbatim, for the output's
    /// `presentation.xml`. Text styles that only this element sets (often the footer size)
    /// would otherwise fall back to PowerPoint's 18 pt default.
    pub default_text_style: Option<String>,
}

impl TemplatePackage {
    pub fn apply_to_theme(&self, theme: &mut Theme) {
        theme.apply_template_theme(
            &self.theme_colors,
            self.heading_font.as_deref(),
            self.body_font.as_deref(),
        );
    }

    /// How much larger the template's canvas is than the 960 pt width presentlib's default
    /// sizes are designed for (2.0 for a 1920 pt template).
    pub fn scale(&self) -> f32 {
        if self.width_pt > 0.0 {
            self.width_pt / 960.0
        } else {
            1.0
        }
    }

    /// Apply the effective theme of the layout a slide uses: its master's colours (through the
    /// layout's colour map) and fonts. Falls back to the package theme.
    pub fn apply_layout_theme(&self, layout: Option<&str>, theme: &mut Theme) {
        match self.resolve_slide_layout(layout) {
            Some(layout) if !layout.theme_colors.is_empty() => theme.apply_template_theme(
                &layout.theme_colors,
                layout
                    .heading_font
                    .as_deref()
                    .or(self.heading_font.as_deref()),
                layout.body_font.as_deref().or(self.body_font.as_deref()),
            ),
            _ => self.apply_to_theme(theme),
        }
    }

    /// Every layout a name could mean: a zip path, `Master/Layout`, a layout name (in any
    /// master) or a file stem. More than one means the name is ambiguous.
    pub fn layout_candidates(&self, name: &str) -> Vec<&TemplateSlideLayout> {
        let needle = name.trim();
        if needle.is_empty() {
            return Vec::new();
        }
        if let Some(layout) = self.layouts.iter().find(|layout| layout.zip_path == needle) {
            return vec![layout];
        }
        if let Some((master, layout_name)) = needle.split_once('/') {
            let qualified: Vec<_> = self
                .layouts
                .iter()
                .filter(|l| {
                    l.master_name
                        .as_deref()
                        .is_some_and(|m| m.trim().eq_ignore_ascii_case(master.trim()))
                        && l.name.trim().eq_ignore_ascii_case(layout_name.trim())
                })
                .collect();
            if !qualified.is_empty() {
                return qualified;
            }
        }
        let named: Vec<_> = self
            .layouts
            .iter()
            .filter(|l| l.name.trim().eq_ignore_ascii_case(needle))
            .collect();
        if !named.is_empty() {
            return named;
        }
        self.find_layout(needle).into_iter().collect()
    }

    pub fn find_layout(&self, name: &str) -> Option<&TemplateSlideLayout> {
        let needle = name.trim();
        if needle.is_empty() {
            return None;
        }
        if let Some(layout) = self.layouts.iter().find(|layout| layout.zip_path == needle) {
            return Some(layout);
        }
        if let Some((master, layout_name)) = needle.split_once('/')
            && let Some(layout) = self.layouts.iter().find(|l| {
                l.master_name
                    .as_deref()
                    .is_some_and(|m| m.trim().eq_ignore_ascii_case(master.trim()))
                    && l.name.trim().eq_ignore_ascii_case(layout_name.trim())
            })
        {
            return Some(layout);
        }
        self.layouts
            .iter()
            .find(|l| l.name.trim().eq_ignore_ascii_case(needle))
            .or_else(|| {
                self.layouts.iter().find(|l| {
                    l.zip_path
                        .rsplit('/')
                        .next()
                        .and_then(|f| f.strip_suffix(".xml"))
                        .is_some_and(|stem| stem.eq_ignore_ascii_case(needle))
                })
            })
    }

    /// Resolve the corporate layout used for both slide relationships and placeholders.
    pub fn resolve_slide_layout(&self, name: Option<&str>) -> Option<&TemplateSlideLayout> {
        name.and_then(|name| self.find_layout(name))
            .or_else(|| self.find_layout("Title and Content"))
            .or_else(|| self.layouts.first())
    }

    pub fn find_placeholder(
        &self,
        layout_name: Option<&str>,
        spec: &str,
    ) -> Option<&TemplatePlaceholder> {
        self.resolve_placeholder(layout_name, spec).ok()
    }

    pub fn resolve_placeholder(
        &self,
        layout_name: Option<&str>,
        spec: &str,
    ) -> Result<&TemplatePlaceholder, &'static str> {
        let layout = self
            .resolve_slide_layout(layout_name)
            .ok_or("no template layout available")?;
        match_placeholder_in_layout(layout, spec)
    }
}

fn match_placeholder_in_layout<'a>(
    layout: &'a TemplateSlideLayout,
    spec: &str,
) -> Result<&'a TemplatePlaceholder, &'static str> {
    let trimmed = spec.trim();
    let unique = |accept: &dyn Fn(&TemplatePlaceholder) -> bool| {
        let mut matches = layout.placeholders.iter().filter(|ph| accept(ph));
        match (matches.next(), matches.next()) {
            (Some(_), Some(_)) => Err("matches several placeholders; use an explicit idx:N"),
            (Some(found), None) => Ok(found),
            _ => Err("no match on the selected layout"),
        }
    };
    if let Some(idx) = trimmed.strip_prefix("idx:").or_else(|| {
        trimmed
            .chars()
            .all(|c| c.is_ascii_digit())
            .then_some(trimmed)
    }) {
        return unique(&|ph| {
            ph.ph_idx.as_deref() == Some(idx.trim()) || idx.trim() == "0" && ph.ph_idx.is_none()
        });
    }
    let lower = trimmed.to_ascii_lowercase();
    let kind = match lower.as_str() {
        "object" | "content" => "obj",
        "picture" => "pic",
        "table" => "tbl",
        "footer" => "ftr",
        "header" => "hdr",
        "date" => "dt",
        "slide-number" => "sldnum",
        other => other,
    };
    let of_type = |ph: &TemplatePlaceholder, kind: &str| {
        ph.ph_type
            .as_deref()
            .is_some_and(|value| value.eq_ignore_ascii_case(kind))
    };
    if layout.placeholders.iter().any(|ph| of_type(ph, kind)) {
        return unique(&|ph| of_type(ph, kind));
    }
    match kind {
        "title" => unique(&|ph| of_type(ph, "ctrTitle")),
        "subtitle" => unique(&|ph| of_type(ph, "body")),
        "obj" => unique(&|ph| ph.ph_type.is_none()),
        "body" => unique(&|ph| {
            of_type(ph, "obj") || ph.ph_type.is_none() && ph.ph_idx.as_deref() == Some("1")
        }),
        _ => Err("no match on the selected layout"),
    }
}
