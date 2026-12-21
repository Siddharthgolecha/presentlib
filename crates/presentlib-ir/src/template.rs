//! Corporate `.pptx` / `.potx` template data: theme, layouts, placeholders and the parts that
//! are copied through to the output package.
//!
//! Loading a template from a file lives in `presentlib-parse`; this module only holds the data
//! and the lookups over it.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::theme::{Color, Theme};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplatePlaceholder {
    pub ph_type: Option<String>,
    pub ph_idx: Option<String>,
    pub x_pt: f32,
    pub y_pt: f32,
    pub width_pt: f32,
    pub height_pt: f32,
}

impl TemplatePlaceholder {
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
}

impl TemplatePackage {
    pub fn apply_to_theme(&self, theme: &mut Theme) {
        theme.apply_template_theme(
            &self.theme_colors,
            self.heading_font.as_deref(),
            self.body_font.as_deref(),
        );
    }

    pub fn find_layout(&self, name: &str) -> Option<&TemplateSlideLayout> {
        let needle = name.trim();
        if needle.is_empty() {
            return None;
        }
        if let Some(layout) = self.layouts.iter().find(|layout| layout.zip_path == needle) {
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
