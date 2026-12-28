//! Corporate `.pptx` / `.potx` template data: theme, layouts, placeholders and the parts that
//! are copied through to the output package.
//!
//! Loading a template from a file lives in `presentlib-parse`; this module only holds the data
//! and the lookups over it.

use std::collections::{BTreeMap, HashMap};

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
    /// A font size carried by the layout's own footer text or field. Materialize it on the slide.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub font_size_from_content: bool,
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
    /// Text style of paragraph levels 2–9 (nested list items), in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<TemplateTextStyle>,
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

    /// The text style of paragraph `depth` (0 for the first level).
    pub fn level_text(&self, depth: usize) -> Option<&TemplateTextStyle> {
        match depth {
            0 => Some(&self.text),
            n => self.levels.get(n - 1),
        }
    }

    /// The frame `[x, y, width, height]` in points.
    pub fn frame(&self) -> [f32; 4] {
        [self.x_pt, self.y_pt, self.width_pt, self.height_pt]
    }

    /// A slide title (`title` or `ctrTitle`).
    pub fn is_title(&self) -> bool {
        matches!(self.ph_type.as_deref(), Some("title" | "ctrTitle"))
    }

    /// A title or subtitle.
    pub fn is_title_slot(&self) -> bool {
        self.is_title() || self.ph_type.as_deref() == Some("subTitle")
    }

    /// A footer, slide-number, date or header placeholder.
    pub fn is_footer_slot(&self) -> bool {
        self.ph_type
            .as_deref()
            .is_some_and(|t| FOOTER_PLACEHOLDER_TYPES.contains(&t))
    }

    /// A slot for slide content: neither a title, subtitle nor footer.
    pub fn is_content_slot(&self) -> bool {
        !self.is_title_slot() && !self.is_footer_slot()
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
    /// Frames `[x, y, width, height]` in points of the master and layout shapes that are not
    /// placeholders (logos, rules, panels) and that slides on this layout show.
    #[serde(default)]
    pub artwork: Vec<[f32; 4]>,
    #[serde(default, skip_serializing_if = "TemplateGuidance::is_empty")]
    pub copied_guidance: TemplateGuidance,
}

/// Placeholder types that carry footer chrome rather than slide content.
pub const FOOTER_PLACEHOLDER_TYPES: [&str; 4] = ["ftr", "sldNum", "dt", "hdr"];

impl TemplateSlideLayout {
    /// The rectangles content may occupy on this layout, in points: each content slot (not a
    /// title, subtitle or footer), or, on a layout without one, the area between the title band
    /// and the footers inside 5% side margins.
    pub fn content_regions(&self, slide_width: f32, slide_height: f32) -> Vec<[f32; 4]> {
        let slots: Vec<[f32; 4]> = self
            .placeholders
            .iter()
            .filter(|ph| ph.is_content_slot())
            .map(TemplatePlaceholder::frame)
            .collect();
        if !slots.is_empty() {
            return slots;
        }
        let margin_x = slide_width * 0.05;
        let top = self
            .placeholders
            .iter()
            .filter(|ph| ph.is_title_slot())
            .map(|ph| ph.y_pt + ph.height_pt)
            .fold(slide_height * 0.05, f32::max)
            + slide_height * 0.02;
        let bottom = self
            .placeholders
            .iter()
            .filter(|ph| ph.is_footer_slot())
            .map(|ph| ph.y_pt)
            .fold(slide_height * 0.95, f32::min)
            - slide_height * 0.02;
        if bottom > top {
            vec![[margin_x, top, slide_width - 2.0 * margin_x, bottom - top]]
        } else {
            Vec::new()
        }
    }

    /// Artwork a slide must not cover: every [`Self::artwork`] frame smaller than 90% of the
    /// slide. Larger shapes are background.
    pub fn protected_artwork(&self, slide_width: f32, slide_height: f32) -> Vec<[f32; 4]> {
        let slide_area = (slide_width * slide_height).max(1.0);
        self.artwork
            .iter()
            .copied()
            .filter(|[_, _, w, h]| w * h < 0.9 * slide_area)
            .collect()
    }

    /// Whether the layout has a title slot.
    pub fn has_title(&self) -> bool {
        self.placeholders.iter().any(TemplatePlaceholder::is_title)
    }
    /// The placeholder a `placeholder="..."` value binds on this layout.
    pub fn placeholder(&self, spec: &str) -> Result<&TemplatePlaceholder, &'static str> {
        match_placeholder_in_layout(self, spec)
    }
}

/// `template-policy.json`: what a project accepts from its template, kept with the deck.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TemplateFidelityProfile {
    Strict,
    Guided,
    BrandOnly,
}

impl Default for TemplateFidelityProfile {
    fn default() -> Self {
        Self::Strict
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TemplatePolicy {
    /// sha256 of every template revision the deck is accepted against.
    pub accepted_revisions: Vec<String>,
    /// Default template conformance profile for commands that run fidelity checks.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fidelity_profile: Option<TemplateFidelityProfile>,
    /// Font sizes in points approved for a placeholder type (`title`, `body`, ...) or `*`
    /// for any, in addition to the size the layout gives it.
    pub approved_sizes: HashMap<String, Vec<f32>>,
    /// Sample slides approved for verbatim reuse.
    pub approved_slides: Vec<ApprovedSlide>,
    /// Sample number to an explicit list of target layout references.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub guidance: BTreeMap<usize, Vec<String>>,
}

/// A template sample slide approved for verbatim reuse, tied to the template revision and to
/// the slide's content, so a changed template or slide needs a new approval.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ApprovedSlide {
    /// sha256 of the template file.
    pub template_sha256: String,
    /// The slide's part, `ppt/slides/slideN.xml`.
    pub slide: String,
    /// sha256 of the slide part's XML.
    pub content_sha256: String,
    /// What the slide is for, as the approver described it.
    pub purpose: String,
}

impl TemplatePolicy {
    /// Whether `size_pt` is approved for a placeholder of `ph_type`.
    pub fn approves_size(&self, ph_type: Option<&str>, size_pt: f32) -> bool {
        let kind = ph_type.unwrap_or("body");
        [kind, "*"].iter().any(|key| {
            self.approved_sizes
                .get(*key)
                .is_some_and(|sizes| sizes.iter().any(|s| (s - size_pt).abs() < 0.05))
        })
    }
}

/// A slide inside the template package: an example of how the brand uses a layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateSample {
    /// 1-based position in the template's slide order.
    pub number: usize,
    /// The slide part, `ppt/slides/slideN.xml`.
    pub part: String,
    /// The layout part the slide uses.
    pub layout_path: Option<String>,
    /// sha256 of the slide part's XML, which an approval for verbatim reuse is tied to.
    pub content_sha256: String,
    /// The text of its title placeholder.
    pub title: Option<String>,
    /// How many objects of each kind it holds: `title`, `text`, `table`, `chart`, `picture`,
    /// `diagram`, `group`, `shape`, `connector`.
    pub contents: BTreeMap<String, usize>,
    /// The distinct font sizes its text sets, in points, smallest first.
    pub font_sizes_pt: Vec<f32>,
    #[serde(default)]
    pub guidance: TemplateGuidance,
    #[serde(default)]
    pub text: Vec<SampleText>,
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
    /// sha256 of the template file, as hex. A project's `template-policy.json` accepts
    /// revisions by this hash.
    pub sha256: String,
    /// The slides the template ships with, in its slide order.
    pub samples: Vec<TemplateSample>,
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

/// The placeholder a `placeholder=` spec selects on `layout`, if it selects exactly one.
pub fn match_spec<'a>(
    layout: &'a TemplateSlideLayout,
    spec: &str,
) -> Option<&'a TemplatePlaceholder> {
    match_placeholder_in_layout(layout, spec).ok()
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

/// Stable sample-slide authoring guidance. Each rule keeps its source slide number.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TemplateGuidance {
    pub slots: Vec<GuidanceSlot>,
    pub prose: Vec<GuidanceProse>,
    pub conventions: Vec<GuidanceConvention>,
}

impl TemplateGuidance {
    pub fn is_empty(&self) -> bool {
        self.slots.is_empty() && self.prose.is_empty() && self.conventions.is_empty()
    }

    fn extend(&mut self, other: &Self) {
        self.slots.extend(other.slots.iter().cloned());
        self.prose.extend(other.prose.iter().cloned());
        self.conventions.extend(other.conventions.iter().cloned());
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GuidanceSlot {
    pub sample: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_samples: Vec<usize>,
    pub binding: Option<String>,
    pub role: String,
    pub secondary: bool,
    pub sizes_pt: Vec<u32>,
    pub min_lines: Option<usize>,
    pub max_lines: Option<usize>,
    pub sentence_case: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuidanceProse {
    pub sample: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_samples: Vec<usize>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuidanceConvention {
    pub sample: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub also_samples: Vec<usize>,
    pub kind: GuidanceConventionKind,
    pub binding: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GuidanceConventionKind {
    SourceLine,
    NumberedSources,
    AsProvided,
    LeaveSpace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleText {
    pub shape: Option<String>,
    pub binding: Option<String>,
    pub runs: Vec<SampleTextRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SampleTextRun {
    pub text: String,
    pub superscript: bool,
}

pub const GUIDANCE_EXTENSION_URI: &str = "{0C1D217D-6436-4D05-AA7A-B75D4F23F362}";

impl TemplatePackage {
    /// Combine guidance on samples for this layout with any guidance copied by template build.
    pub fn layout_guidance(
        &self,
        layout: &TemplateSlideLayout,
        policy: Option<&TemplatePolicy>,
    ) -> TemplateGuidance {
        let mut guidance = layout.copied_guidance.clone();
        for sample in &self.samples {
            let mapped = |targets: &[String]| {
                targets.iter().any(|target| {
                    self.layout_candidates(target)
                        .iter()
                        .any(|candidate| candidate.zip_path == layout.zip_path)
                })
            };
            if let Some(targets) = policy.and_then(|p| p.guidance.get(&sample.number)) {
                if mapped(targets) {
                    guidance.extend(&sample.guidance);
                }
                continue;
            }
            let provided_rule = sample
                .guidance
                .prose
                .iter()
                .find(|rule| rule.text.to_lowercase().contains("exactly as provided"));
            let generic_sample = sample
                .layout_path
                .as_deref()
                .and_then(|path| self.layouts.iter().find(|l| l.zip_path == path))
                .is_none_or(|l| {
                    l.name.to_lowercase().starts_with("blank")
                        || (!l.has_title()
                            && !l
                                .placeholders
                                .iter()
                                .any(TemplatePlaceholder::is_content_slot))
                });
            if let Some(rule) = provided_rule
                && generic_sample
            {
                if names_layout(&rule.text, &layout.name) {
                    guidance.prose.extend(sample.guidance.prose.iter().cloned());
                    guidance.conventions.extend(
                        sample
                            .guidance
                            .conventions
                            .iter()
                            .filter(|rule| rule.kind == GuidanceConventionKind::AsProvided)
                            .cloned(),
                    );
                }
            } else if sample.layout_path.as_deref() == Some(&layout.zip_path) {
                guidance.extend(&sample.guidance);
            }
        }
        dedup_guidance(
            &mut guidance.slots,
            |a, b| {
                a.binding == b.binding
                    && a.role == b.role
                    && a.secondary == b.secondary
                    && a.sizes_pt == b.sizes_pt
                    && a.min_lines == b.min_lines
                    && a.max_lines == b.max_lines
                    && a.sentence_case == b.sentence_case
            },
            |rule| (rule.sample, &mut rule.also_samples),
        );
        dedup_guidance(
            &mut guidance.prose,
            |a, b| a.text == b.text,
            |rule| (rule.sample, &mut rule.also_samples),
        );
        dedup_guidance(
            &mut guidance.conventions,
            |a, b| a.kind == b.kind && a.binding == b.binding,
            |rule| (rule.sample, &mut rule.also_samples),
        );
        guidance
    }
}

fn dedup_guidance<T>(
    rules: &mut Vec<T>,
    same_rule: impl Fn(&T, &T) -> bool,
    provenance: impl Fn(&mut T) -> (usize, &mut Vec<usize>),
) {
    let mut unique: Vec<T> = Vec::new();
    for mut rule in std::mem::take(rules) {
        if let Some(existing) = unique.iter_mut().find(|item| same_rule(item, &rule)) {
            let (first, sources) = provenance(existing);
            let (sample, also) = provenance(&mut rule);
            sources.extend(
                std::iter::once(sample)
                    .chain(also.drain(..))
                    .filter(|n| *n != first),
            );
            sources.sort_unstable();
            sources.dedup();
        } else {
            unique.push(rule);
        }
    }
    *rules = unique;
}

/// Layout variants usually share a noun before their first comma. Match that phrase in prose,
/// with common English plurals normalized. Policy can resolve ambiguous or brand-specific names.
fn names_layout(prose: &str, name: &str) -> bool {
    let words = |value: &str| {
        value
            .to_lowercase()
            .split(|ch: char| !ch.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .map(|word| {
                word.strip_suffix("ies").map_or_else(
                    || word.strip_suffix('s').unwrap_or(word).to_owned(),
                    |stem| format!("{stem}y"),
                )
            })
            .collect::<Vec<_>>()
    };
    let name = words(name.split(',').next().unwrap_or(name));
    let prose = words(prose);
    !name.is_empty() && prose.windows(name.len()).any(|words| words == name)
}
