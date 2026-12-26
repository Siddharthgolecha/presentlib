//! The template brief: what a writer needs to know about a corporate template before putting
//! slides on it. `template inspect` prints it, and `init --template` writes it as
//! `TEMPLATE.md` (for people and agents) and `template.json` (for tools).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use presentlib_ir::template::{
    GuidanceConvention, GuidanceConventionKind, GuidanceProse, GuidanceSlot, TemplateGuidance,
};
use presentlib_ir::{Color, TemplatePackage, TemplatePlaceholder, TemplateSlideLayout};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub(crate) struct Brief {
    pub(crate) file: String,
    pub(crate) sha256: String,
    pub(crate) width_pt: f32,
    pub(crate) height_pt: f32,
    /// Canvas width over 960 pt, the width presentlib's default sizes are designed for.
    pub(crate) scale: f32,
    pub(crate) sizes: ScaledSizes,
    pub(crate) masters: Vec<MasterBrief>,
    pub(crate) families: Vec<FamilyBrief>,
    pub(crate) layouts: Vec<LayoutBrief>,
    pub(crate) samples: Vec<SampleBrief>,
    pub(crate) quirks: Vec<String>,
}

/// The skill's size guidance on a 960 pt canvas, multiplied by the template's scale.
#[derive(Debug, Serialize)]
pub(crate) struct ScaledSizes {
    pub(crate) margin_min_pt: f32,
    pub(crate) headline_pt: [f32; 2],
    pub(crate) body_pt: [f32; 2],
    pub(crate) label_pt: [f32; 2],
}

#[derive(Debug, Serialize)]
pub(crate) struct MasterBrief {
    pub(crate) name: String,
    pub(crate) part: Option<String>,
    pub(crate) heading_font: Option<String>,
    pub(crate) body_font: Option<String>,
    /// Theme slot (`accent1`, `dk1`, ...) to `#RRGGBB`.
    pub(crate) colors: BTreeMap<String, String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct FamilyBrief {
    pub(crate) master: String,
    /// The placeholders its layouts share, such as `title + 2 content`.
    pub(crate) signature: String,
    /// The `layout="..."` value of each layout in the family.
    pub(crate) layouts: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct LayoutBrief {
    pub(crate) name: String,
    /// The value for `<slide layout="...">` that names only this layout.
    pub(crate) reference: String,
    pub(crate) master: String,
    pub(crate) part: String,
    pub(crate) family: usize,
    pub(crate) background: Option<String>,
    pub(crate) dark: bool,
    pub(crate) placeholders: Vec<PlaceholderBrief>,
    /// Where free content may go, `[x, y, width, height]` in points.
    pub(crate) content_regions: Vec<[f32; 4]>,
    /// Master and layout artwork content must not cover.
    pub(crate) protected_artwork: Vec<[f32; 4]>,
    /// Sample slides on this layout, by number.
    pub(crate) samples: Vec<usize>,
    pub(crate) guidance: LayoutGuidanceBrief,
}

#[derive(Debug, Serialize)]
pub(crate) struct PlaceholderBrief {
    /// The `placeholder="..."` value that binds it.
    pub(crate) binding: String,
    pub(crate) kind: String,
    pub(crate) frame: [f32; 4],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) font_size_pt: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) font_family: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) bold: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) default_text: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct LayoutGuidanceBrief {
    slots: Vec<GuidanceRuleBrief<GuidanceSlot>>,
    prose: Vec<GuidanceProse>,
    conventions: Vec<GuidanceRuleBrief<GuidanceConvention>>,
}

#[derive(Debug, Serialize)]
struct GuidanceRuleBrief<T> {
    #[serde(flatten)]
    rule: T,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    also_bindings: Vec<String>,
}

impl LayoutGuidanceBrief {
    fn new(guidance: TemplateGuidance) -> Self {
        Self {
            slots: group_rules(
                guidance.slots,
                |a, b| {
                    a.role == b.role
                        && a.secondary == b.secondary
                        && a.sizes_pt == b.sizes_pt
                        && a.min_lines == b.min_lines
                        && a.max_lines == b.max_lines
                        && a.sentence_case == b.sentence_case
                },
                |rule| (&rule.binding, rule.sample, &mut rule.also_samples),
            ),
            prose: guidance.prose,
            conventions: group_rules(
                guidance.conventions,
                |a, b| a.kind == b.kind,
                |rule| (&rule.binding, rule.sample, &mut rule.also_samples),
            ),
        }
    }

    fn is_empty(&self) -> bool {
        self.slots.is_empty() && self.prose.is_empty() && self.conventions.is_empty()
    }
}

fn group_rules<T>(
    rules: Vec<T>,
    same_rule: impl Fn(&T, &T) -> bool,
    details: impl Fn(&mut T) -> (&Option<String>, usize, &mut Vec<usize>),
) -> Vec<GuidanceRuleBrief<T>> {
    let mut groups: Vec<GuidanceRuleBrief<T>> = Vec::new();
    for mut rule in rules {
        if let Some(group) = groups
            .iter_mut()
            .find(|group| same_rule(&group.rule, &rule))
        {
            let (binding, first, samples) = details(&mut group.rule);
            let (other, sample, more) = details(&mut rule);
            if let Some(other) = other
                && binding.as_ref() != Some(other)
                && !group.also_bindings.contains(other)
            {
                group.also_bindings.push(other.clone());
            }
            samples.extend(
                std::iter::once(sample)
                    .chain(more.drain(..))
                    .filter(|n| *n != first),
            );
            samples.sort_unstable();
            samples.dedup();
        } else {
            groups.push(GuidanceRuleBrief {
                rule,
                also_bindings: Vec::new(),
            });
        }
    }
    groups
}

#[derive(Debug, Serialize)]
pub(crate) struct SampleBrief {
    pub(crate) number: usize,
    pub(crate) part: String,
    pub(crate) layout: Option<String>,
    pub(crate) title: Option<String>,
    pub(crate) contents: BTreeMap<String, usize>,
    pub(crate) font_sizes_pt: Vec<f32>,
    pub(crate) content_sha256: String,
    pub(crate) guidance: TemplateGuidance,
}

impl Brief {
    pub(crate) fn new(file: &str, tpl: &TemplatePackage) -> Self {
        Self::with_policy(file, tpl, None)
    }

    pub(crate) fn with_policy(
        file: &str,
        tpl: &TemplatePackage,
        policy: Option<&presentlib_ir::TemplatePolicy>,
    ) -> Self {
        let scale = tpl.scale();
        let (w, h) = (tpl.width_pt, tpl.height_pt);
        let masters = masters(tpl);
        let mut families: Vec<FamilyBrief> = Vec::new();
        let mut layouts = Vec::new();
        for layout in &tpl.layouts {
            let master = master_name(tpl, layout);
            let signature = signature(&layout.placeholders);
            let reference = reference(tpl, layout);
            let family = match families
                .iter()
                .position(|f| f.master == master && f.signature == signature)
            {
                Some(i) => i,
                None => {
                    families.push(FamilyBrief {
                        master: master.clone(),
                        signature,
                        layouts: Vec::new(),
                    });
                    families.len() - 1
                }
            };
            families[family].layouts.push(reference.clone());
            layouts.push(LayoutBrief {
                name: layout.name.clone(),
                reference,
                master,
                part: layout.zip_path.clone(),
                family,
                background: layout.background.map(hex),
                dark: layout.background.is_some_and(|c| luminance(c) < 0.4),
                placeholders: layout
                    .placeholders
                    .iter()
                    .map(|ph| PlaceholderBrief {
                        binding: ph.binding_spec(),
                        kind: ph.ph_type.clone().unwrap_or_else(|| "obj".into()),
                        frame: ph.frame().map(round),
                        font_size_pt: ph.text.font_size_pt,
                        font_family: ph.text.font_family.clone(),
                        bold: ph.text.bold,
                        default_text: ph.default_text.clone(),
                    })
                    .collect(),
                content_regions: layout
                    .content_regions(w, h)
                    .into_iter()
                    .map(|r| r.map(round))
                    .collect(),
                protected_artwork: layout
                    .protected_artwork(w, h)
                    .into_iter()
                    .map(|r| r.map(round))
                    .collect(),
                guidance: LayoutGuidanceBrief::new(tpl.layout_guidance(layout, policy)),
                samples: tpl
                    .samples
                    .iter()
                    .filter(|s| s.layout_path.as_deref() == Some(layout.zip_path.as_str()))
                    .map(|s| s.number)
                    .collect(),
            });
        }
        let samples = tpl
            .samples
            .iter()
            .map(|s| SampleBrief {
                number: s.number,
                part: s.part.clone(),
                layout: s.layout_path.as_deref().and_then(|path| {
                    layouts
                        .iter()
                        .find(|l| l.part == path)
                        .map(|l| l.reference.clone())
                }),
                title: s.title.clone(),
                contents: s.contents.clone(),
                font_sizes_pt: s.font_sizes_pt.clone(),
                content_sha256: s.content_sha256.clone(),
                guidance: s.guidance.clone(),
            })
            .collect();
        let quirks = quirks(tpl, &masters, &layouts);
        Self {
            file: file.to_owned(),
            sha256: tpl.sha256.clone(),
            width_pt: w,
            height_pt: h,
            scale,
            sizes: ScaledSizes {
                margin_min_pt: round(32.0 * scale),
                headline_pt: [28.0, 40.0].map(|v| round(v * scale)),
                body_pt: [14.0, 18.0].map(|v| round(v * scale)),
                label_pt: [8.0, 11.0].map(|v| round(v * scale)),
            },
            masters,
            families,
            layouts,
            samples,
            quirks,
        }
    }

    /// The layout a family is best shown with: the first one in the template's order.
    pub(crate) fn family_layout(&self, family: usize) -> Option<&LayoutBrief> {
        self.layouts.iter().find(|l| l.family == family)
    }

    pub(crate) fn to_markdown(&self) -> String {
        let mut md = String::new();
        let _ = writeln!(md, "# Template brief: {}\n", self.file);
        let _ = writeln!(
            md,
            "sha256 `{}` · {} × {} pt · {} master{} · {} layouts in {} families · {} sample slide{}\n",
            self.sha256,
            fmt_pt(self.width_pt),
            fmt_pt(self.height_pt),
            self.masters.len(),
            plural(self.masters.len()),
            self.layouts.len(),
            self.families.len(),
            self.samples.len(),
            plural(self.samples.len()),
        );
        md.push_str("## Working on this template\n\n");
        md.push_str(
            "1. Put each slide on one of the layouts below (`<slide layout=\"...\">`) and bind its \
             text to the placeholders, or let `<deck bind=\"auto\">` bind it. Leave font size, \
             font and colour unset in placeholders; the layout supplies them.\n\
             2. When a sample slide already shows the content, start from it: \
             `presentlib template extract-slide <template> N`.\n\
             3. When no layout fits, add one to an extended copy of the template \
             (`template-source.html`, `presentlib template build`), never to the original.\n\
             4. As a last resort, declare the departure where it happens: \
             `template-exception=\"rule: reason\"`.\n\n",
        );
        let _ = writeln!(
            md,
            "Colours: write the theme tokens bare, such as `color: accent1` (`accent1` to \
             `accent6`, `text`, `background`, `muted`, `surface`); they are written as theme \
             references and follow theme edits. A hex colour stays fixed, and `var(--accent1)` \
             resolves only if the deck declares it. Fonts: leave `font-family` unset, or write \
             `heading` or `body`.\n"
        );
        let s = &self.sizes;
        if (self.scale - 1.0).abs() > 0.01 {
            let _ = writeln!(
                md,
                "Sizes: this canvas is {}× the 960 pt slide presentlib's defaults and the skill's \
                 numbers assume. Default text sizes scale on their own; scale the sizes you write:",
                fmt_pt(self.scale)
            );
        } else {
            md.push_str("Sizes for free content:\n");
        }
        let _ = writeln!(
            md,
            "margins at least {} pt, headlines {}–{} pt, body {}–{} pt, labels {}–{} pt.\n",
            fmt_pt(s.margin_min_pt),
            fmt_pt(s.headline_pt[0]),
            fmt_pt(s.headline_pt[1]),
            fmt_pt(s.body_pt[0]),
            fmt_pt(s.body_pt[1]),
            fmt_pt(s.label_pt[0]),
            fmt_pt(s.label_pt[1]),
        );

        self.write_masters(&mut md);
        self.write_guidance(&mut md);
        self.write_layouts(&mut md);
        self.write_samples(&mut md);
        md
    }

    pub(crate) fn announce_guidance(&self) {
        let count = self
            .samples
            .iter()
            .filter(|sample| !sample.guidance.is_empty())
            .count();
        if count > 0 {
            eprintln!(
                "note: {count} sample slides carry authoring rules. Read \"Rules in the sample slides\" in TEMPLATE.md before planning slides."
            );
        } else if self
            .layouts
            .iter()
            .any(|layout| !layout.guidance.is_empty())
        {
            eprintln!(
                "note: this template carries authoring rules. Read \"Rules in the sample slides\" in TEMPLATE.md before planning slides."
            );
        }
    }

    fn write_guidance(&self, md: &mut String) {
        md.push_str("\n## Rules in the sample slides\n\n");
        md.push_str("Rules below apply to the listed layouts. A sample that has no clear layout target is listed separately.\n");
        for layout in &self.layouts {
            let guidance = &layout.guidance;
            let _ = writeln!(md, "\n### {}\n", layout.reference);
            if guidance.is_empty() {
                md.push_str("No sample size or line rules apply to this layout.\n");
                continue;
            }
            for entry in &guidance.slots {
                let slot = &entry.rule;
                let sizes = slot
                    .sizes_pt
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join("/");
                let binding = slot
                    .binding
                    .iter()
                    .chain(&entry.also_bindings)
                    .map(|binding| format!("`{binding}`"))
                    .collect::<Vec<_>>()
                    .join(", ");
                let binding = if binding.is_empty() {
                    "slot not identified"
                } else {
                    &binding
                };
                let secondary = if slot.secondary {
                    ", inside the placeholder"
                } else {
                    ""
                };
                let lines = match (slot.min_lines, slot.max_lines) {
                    (Some(min), Some(max)) => format!(", {min}–{max} lines"),
                    (_, Some(max)) => format!(", {max} lines maximum"),
                    _ => String::new(),
                };
                let case = if slot.sentence_case {
                    ", sentence case"
                } else {
                    ""
                };
                let _ = writeln!(
                    md,
                    "- {binding} {}: {sizes} pt{lines}{case}{secondary} ({})",
                    slot.role,
                    guidance_sources(slot.sample, &slot.also_samples)
                );
            }
            for rule in &guidance.prose {
                let _ = writeln!(
                    md,
                    "- “{}” ({})",
                    rule.text,
                    guidance_sources(rule.sample, &rule.also_samples)
                );
            }
            for entry in &guidance.conventions {
                let rule = &entry.rule;
                let description = match rule.kind {
                    GuidanceConventionKind::SourceLine => "Put a Source line in the footer band",
                    GuidanceConventionKind::NumberedSources => {
                        "End claims with superscript numbers and put numbered source URLs in the speaker notes"
                    }
                    GuidanceConventionKind::AsProvided => "Use the layout as provided",
                    GuidanceConventionKind::LeaveSpace => {
                        "Keep the space the sample asks you to leave"
                    }
                };
                let _ = writeln!(
                    md,
                    "- {description} ({})",
                    guidance_sources(rule.sample, &rule.also_samples)
                );
            }
        }
        for sample in &self.samples {
            for prose in &sample.guidance.prose {
                if self.layouts.iter().all(|layout| {
                    !layout.guidance.prose.iter().any(|rule| {
                        rule.text == prose.text
                            && (rule.sample == prose.sample
                                || rule.also_samples.contains(&prose.sample))
                    })
                }) {
                    let _ = writeln!(
                        md,
                        "\nUnmapped rule from sample {}: “{}”",
                        prose.sample, prose.text
                    );
                }
            }
        }
    }

    fn write_masters(&self, md: &mut String) {
        md.push_str(
            "## Masters\n\n| Master | Heading font | Body font | Colours |\n|---|---|---|---|\n",
        );
        for m in &self.masters {
            let colors: Vec<String> = THEME_SLOTS
                .iter()
                .filter_map(|slot| m.colors.get(*slot).map(|hex| format!("{slot} `{hex}`")))
                .collect();
            let _ = writeln!(
                md,
                "| {} | {} | {} | {} |",
                m.name,
                m.heading_font.as_deref().unwrap_or("–"),
                m.body_font.as_deref().unwrap_or("–"),
                colors.join(", ")
            );
        }
    }

    fn write_layouts(&self, md: &mut String) {
        md.push_str("\n## Layout families\n\n");
        md.push_str(
            "Frames are `[x, y, width, height]` in points. Regions are where free content may go; \
             protected artwork is what it must not cover.\n",
        );
        for (i, family) in self.families.iter().enumerate() {
            let _ = writeln!(md, "\n### {} · {}\n", family.master, family.signature);
            for layout in self.layouts.iter().filter(|l| l.family == i) {
                let mut line = format!("- `layout=\"{}\"`", layout.reference);
                if let Some(bg) = &layout.background {
                    let _ = write!(
                        line,
                        ", background `{bg}`{}",
                        if layout.dark { " (dark)" } else { "" }
                    );
                }
                if !layout.samples.is_empty() {
                    let list: Vec<String> =
                        layout.samples.iter().map(ToString::to_string).collect();
                    let _ = write!(line, ", sample slide {}", list.join(", "));
                }
                md.push_str(&line);
                md.push('\n');
                for ph in &layout.placeholders {
                    let mut text = Vec::new();
                    if let Some(size) = ph.font_size_pt {
                        text.push(format!("{} pt", fmt_pt(size)));
                    }
                    if let Some(face) = &ph.font_family {
                        text.push(face.clone());
                    }
                    if ph.bold == Some(true) {
                        text.push("bold".into());
                    }
                    if let Some(default) = &ph.default_text {
                        text.push(format!("\"{default}\""));
                    }
                    let _ = writeln!(
                        md,
                        "  - `placeholder=\"{}\"` {} {}{}",
                        ph.binding,
                        ph.kind,
                        frame(ph.frame),
                        if text.is_empty() {
                            String::new()
                        } else {
                            format!(", {}", text.join(", "))
                        }
                    );
                }
                let regions: Vec<String> =
                    layout.content_regions.iter().map(|r| frame(*r)).collect();
                if !regions.is_empty() {
                    let _ = writeln!(md, "  - regions {}", regions.join(", "));
                }
                if !layout.protected_artwork.is_empty() {
                    let art: Vec<String> =
                        layout.protected_artwork.iter().map(|r| frame(*r)).collect();
                    let _ = writeln!(md, "  - protected artwork {}", art.join(", "));
                }
            }
        }
    }

    fn write_samples(&self, md: &mut String) {
        md.push_str("\n## Sample slides\n\n");
        if self.samples.is_empty() {
            md.push_str("The template ships no sample slides.\n");
        } else {
            md.push_str(
                "Start from one with `presentlib template extract-slide`. Reusing one verbatim \
                 (`<slide pptx=...>`) needs the owner's approval in `template-policy.json`; ask \
                 before adding one. See [Rules in the sample slides](#rules-in-the-sample-slides) for their authoring guidance.\n\n| # | Layout | Title | Contents | Sizes (pt) |\n|---|---|---|---|---|\n",
            );
            for s in &self.samples {
                let contents: Vec<String> = s
                    .contents
                    .iter()
                    .map(|(kind, n)| {
                        if *n == 1 {
                            kind.clone()
                        } else {
                            format!("{n} {kind}")
                        }
                    })
                    .collect();
                let sizes: Vec<String> = s.font_sizes_pt.iter().map(|v| fmt_pt(*v)).collect();
                let _ = writeln!(
                    md,
                    "| {} | {} | {} | {} | {} |",
                    s.number,
                    s.layout.as_deref().unwrap_or("–"),
                    s.title.as_deref().map_or("–".into(), |t| clip(t, 60)),
                    contents.join(", "),
                    if sizes.is_empty() {
                        "inherited".into()
                    } else {
                        sizes.join(", ")
                    }
                );
            }
        }

        if !self.quirks.is_empty() {
            md.push_str("\n## Quirks\n\n");
            for quirk in &self.quirks {
                let _ = writeln!(md, "- {quirk}");
            }
        }
    }
}

const THEME_SLOTS: [&str; 10] = [
    "dk1", "lt1", "dk2", "lt2", "accent1", "accent2", "accent3", "accent4", "accent5", "accent6",
];

fn masters(tpl: &TemplatePackage) -> Vec<MasterBrief> {
    let mut out: Vec<MasterBrief> = Vec::new();
    for layout in &tpl.layouts {
        let name = master_name(tpl, layout);
        if out.iter().any(|m| m.name == name) {
            continue;
        }
        let colors = if layout.theme_colors.is_empty() {
            &tpl.theme_colors
        } else {
            &layout.theme_colors
        };
        out.push(MasterBrief {
            name,
            part: layout.master_path.clone(),
            heading_font: layout.heading_font.clone().or(tpl.heading_font.clone()),
            body_font: layout.body_font.clone().or(tpl.body_font.clone()),
            colors: THEME_SLOTS
                .iter()
                .filter_map(|slot| colors.get(*slot).map(|c| ((*slot).to_owned(), hex(*c))))
                .collect(),
        });
    }
    out
}

pub(super) fn master_name(tpl: &TemplatePackage, layout: &TemplateSlideLayout) -> String {
    if let Some(name) = layout
        .master_name
        .as_deref()
        .filter(|n| !n.trim().is_empty())
    {
        return name.trim().to_owned();
    }
    let n = layout
        .master_path
        .as_ref()
        .and_then(|p| tpl.master_paths.iter().position(|m| m == p))
        .unwrap_or(0);
    format!("Master {}", n + 1)
}

/// The shortest `layout="..."` value that names only this layout: its name, `Master/Layout`
/// when another master has a layout of that name, or its part path.
fn reference(tpl: &TemplatePackage, layout: &TemplateSlideLayout) -> String {
    let name = layout.name.trim();
    let candidates = tpl.layout_candidates(name);
    if candidates.len() == 1 {
        return name.to_owned();
    }
    if let Some(master) = layout.master_name.as_deref().map(str::trim) {
        let qualified = format!("{master}/{name}");
        if tpl.layout_candidates(&qualified).len() == 1 {
            return qualified;
        }
    }
    layout.zip_path.clone()
}

/// The placeholders a layout offers, footers left out: `title + 2 content`.
pub(crate) fn signature(placeholders: &[TemplatePlaceholder]) -> String {
    const ORDER: [&str; 11] = [
        "cover title",
        "title",
        "subtitle",
        "content",
        "text",
        "picture",
        "chart",
        "table",
        "diagram",
        "media",
        "object",
    ];
    let mut counts: BTreeMap<usize, (String, usize)> = BTreeMap::new();
    for ph in placeholders.iter().filter(|ph| !ph.is_footer_slot()) {
        let kind = match ph.ph_type.as_deref() {
            Some("ctrTitle") => "cover title",
            Some("title") => "title",
            Some("subTitle") => "subtitle",
            None | Some("obj") => "content",
            Some("body") => "text",
            Some("pic" | "clipArt") => "picture",
            Some("chart") => "chart",
            Some("tbl") => "table",
            Some("dgm") => "diagram",
            Some("media") => "media",
            Some(_) => "object",
        };
        let key = ORDER.iter().position(|k| *k == kind).unwrap_or(ORDER.len());
        counts.entry(key).or_insert_with(|| (kind.to_owned(), 0)).1 += 1;
    }
    if counts.is_empty() {
        return "no placeholders".into();
    }
    counts
        .into_values()
        .map(|(kind, n)| if n == 1 { kind } else { format!("{n} {kind}") })
        .collect::<Vec<_>>()
        .join(" + ")
}

fn quirks(tpl: &TemplatePackage, masters: &[MasterBrief], layouts: &[LayoutBrief]) -> Vec<String> {
    let mut out = Vec::new();
    if (tpl.scale() - 1.0).abs() > 0.01 {
        out.push(format!(
            "The canvas is {} pt wide, {}× the 960 pt presentlib's default sizes assume. Default \
             text sizes scale with it; sizes you write do not.",
            fmt_pt(tpl.width_pt),
            fmt_pt(tpl.scale())
        ));
    }
    for m in masters {
        let lum = |slot: &str| {
            m.colors
                .get(slot)
                .and_then(|hex| Color::from_hex(hex))
                .map(luminance)
        };
        if let (Some(dk1), Some(lt1)) = (lum("dk1"), lum("lt1"))
            && dk1 > lt1
        {
            out.push(format!(
                "{}'s theme stores dk1 as the light colour and lt1 as the dark one, and its colour \
                 map swaps them back. Use the `text` and `background` tokens, which follow the \
                 map, never dk1 or lt1.",
                m.name
            ));
        }
    }
    let dark: Vec<&str> = layouts
        .iter()
        .filter(|l| l.dark)
        .map(|l| l.reference.as_str())
        .collect();
    if !dark.is_empty() {
        out.push(format!(
            "{} layout{} have a dark background: {}. Text in the `text` token follows each layout's \
             colour map; check the contrast of any colour you write.",
            dark.len(),
            plural(dark.len()),
            list(&dark, 8)
        ));
    }
    let mut seen: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for l in layouts {
        seen.entry(l.name.trim().to_owned())
            .or_default()
            .push(l.master.as_str());
    }
    for (name, in_masters) in &seen {
        if in_masters.len() < 2 {
            continue;
        }
        let mut distinct = in_masters.clone();
        distinct.dedup();
        if distinct.len() == in_masters.len() {
            out.push(format!(
                "'{name}' is a layout in {}; name it with its master, such as `{}/{name}`.",
                list(&distinct, 6),
                distinct[0]
            ));
        } else {
            out.push(format!(
                "More than one layout in a master is named '{name}'; name it by its part path."
            ));
        }
    }
    let untitled: Vec<&str> = layouts
        .iter()
        .filter(|l| {
            !l.placeholders
                .iter()
                .any(|ph| matches!(ph.kind.as_str(), "title" | "ctrTitle"))
                && l.placeholders.iter().any(|ph| {
                    !presentlib_ir::template::FOOTER_PLACEHOLDER_TYPES.contains(&ph.kind.as_str())
                })
        })
        .map(|l| l.reference.as_str())
        .collect();
    if !untitled.is_empty() {
        out.push(format!(
            "{} layout{} with content slots have no title: {}. A slide on one still needs a \
             title for accessibility and the outline.",
            untitled.len(),
            plural(untitled.len()),
            list(&untitled, 8)
        ));
    }
    if tpl.samples.is_empty() {
        out.push("The template ships no sample slides.".into());
    }
    out
}

fn hex(c: Color) -> String {
    format!("#{}", c.to_ooxml_hex())
}

/// Relative luminance, 0 (black) to 1 (white).
fn luminance(c: Color) -> f32 {
    let lin = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.040_45 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b)
}

fn round(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

pub(crate) fn fmt_pt(v: f32) -> String {
    let r = round(v);
    if (r - r.round()).abs() < 0.01 {
        format!("{}", r.round())
    } else {
        format!("{r}")
    }
}

fn frame(r: [f32; 4]) -> String {
    format!(
        "[{}, {}, {}, {}]",
        fmt_pt(r[0]),
        fmt_pt(r[1]),
        fmt_pt(r[2]),
        fmt_pt(r[3])
    )
}

fn guidance_sources(first: usize, also: &[usize]) -> String {
    let sources = std::iter::once(first)
        .chain(also.iter().copied())
        .map(|sample| sample.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!("sample{} {sources}", plural(1 + also.len()))
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn list(items: &[&str], max: usize) -> String {
    if items.len() <= max {
        items.join(", ")
    } else {
        format!(
            "{}, and {} more",
            items[..max].join(", "),
            items.len() - max
        )
    }
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.replace('|', "\\|")
    } else {
        let cut: String = text.chars().take(max - 1).collect();
        format!("{}…", cut.replace('|', "\\|"))
    }
}
