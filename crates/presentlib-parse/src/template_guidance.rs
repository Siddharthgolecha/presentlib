use std::collections::BTreeMap;
use std::sync::LazyLock;

use presentlib_ir::template::{
    GUIDANCE_EXTENSION_URI, GuidanceConvention, GuidanceConventionKind, GuidanceProse,
    GuidanceSlot, SampleText, SampleTextRun, TemplateGuidance, TemplateSlideLayout,
};
use regex::Regex;

use crate::template_style::{XmlEl, parse_tree};

static SIZES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b([0-9]+(?:\s*/\s*[0-9]+)*)\s*pt\b|\blabel\s+(\d+)\b").unwrap()
});
static ROLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
    r"(?i)^\s*[,;]?\s*(?:[0-9]+\s+lines?\s+)?(?:[\p{L}-]+\s+){0,2}?(headline|title|text|subhead(?:ing)?|eyebrow|quote|callout|attribution|label|contents|section divider)\b"
).unwrap()
});
static LINES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(?:(\d+)\s*(?:[-–—]|to)\s*)?(\d+)\s+lines?\b(?:\s+(maximum|max)\b)?")
        .unwrap()
});
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^source:\s*1[.)]").unwrap());

pub(crate) fn copied(root: &XmlEl) -> Option<TemplateGuidance> {
    let ext = root
        .child("extLst")?
        .children
        .iter()
        .find(|node| node.name == "ext" && node.attr("uri") == Some(GUIDANCE_EXTENSION_URI))?;
    serde_json::from_str(ext.child("guidance")?.text()).ok()
}

pub(crate) fn sample(
    xml: &str,
    number: usize,
    layout: Option<&TemplateSlideLayout>,
    canvas_height: f32,
    contents: &BTreeMap<String, usize>,
) -> (Vec<SampleText>, TemplateGuidance) {
    let Some(root) = parse_tree(xml) else {
        return Default::default();
    };
    let mut shapes = Vec::new();
    collect_text_shapes(&root, &mut shapes);
    let chart_or_diagram = ["chart", "diagram"]
        .iter()
        .any(|kind| contents.contains_key(*kind));
    let mut text = Vec::new();
    let mut guidance = TemplateGuidance::default();
    let mut numbered_block = false;
    let mut numbered_claims = Vec::new();
    for (shape, body) in shapes {
        let nv = shape
            .child("nvSpPr")
            .or_else(|| shape.child("nvCxnSpPr"))
            .or_else(|| shape.child("nvGraphicFramePr"));
        let ph = nv.and_then(|nv| nv.path(&["nvPr", "ph"]));
        let binding = ph.map(|ph| {
            ph.attr("idx").map_or_else(
                || ph.attr("type").unwrap_or("idx:0").to_owned(),
                |idx| format!("idx:{idx}"),
            )
        });
        let name = nv
            .and_then(|nv| nv.child("cNvPr"))
            .and_then(|nv| nv.attr("name"));
        let footer = ph.is_some_and(|ph| matches!(ph.attr("type"), Some("ftr" | "sldNum")))
            || shape
                .path(&["spPr", "xfrm", "off"])
                .and_then(|off| off.attr("y"))
                .and_then(|y| y.parse::<f32>().ok())
                .is_some_and(|y| y / presentlib_ir::units::EMU_PER_PT >= canvas_height * 0.65);
        let mut saved = SampleText {
            shape: name.map(str::to_owned),
            binding: binding.clone(),
            runs: Vec::new(),
        };
        let mut shape_text = String::new();
        for paragraph in body.children.iter().filter(|node| node.name == "p") {
            let runs = sample_runs(paragraph);
            let footnote = runs
                .iter()
                .rposition(|run| !run.text.trim().is_empty())
                .filter(|&idx| {
                    runs[idx].superscript
                        && runs[idx].text.trim().chars().all(|ch| ch.is_ascii_digit())
                });
            let joined: String = runs
                .iter()
                .enumerate()
                .filter(|(idx, _)| Some(*idx) != footnote)
                .map(|(_, run)| run.text.as_str())
                .collect();
            if footnote.is_some() {
                numbered_claims.push(binding.clone());
            }
            saved.runs.extend(runs);
            if !saved.runs.is_empty() {
                saved.runs.push(SampleTextRun {
                    text: "\n".into(),
                    superscript: false,
                });
            }
            shape_text.push_str(&joined);
            shape_text.push('\n');
            for line in joined
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
            {
                let lower = line.to_lowercase();
                if NUMBERED.is_match(line) {
                    numbered_block = true;
                }
                if lower.starts_with("source:")
                    && (lower.contains("if applicable") || footer && chart_or_diagram)
                {
                    add_convention(
                        &mut guidance,
                        number,
                        GuidanceConventionKind::SourceLine,
                        binding.clone(),
                    );
                }
            }
        }
        if !saved.runs.is_empty() {
            classify(
                shape_text.trim(),
                number,
                binding.as_deref(),
                layout,
                &mut guidance,
            );
            text.push(saved);
        }
    }
    if numbered_block {
        for binding in numbered_claims {
            add_convention(
                &mut guidance,
                number,
                GuidanceConventionKind::NumberedSources,
                binding,
            );
        }
    }
    (text, guidance)
}

fn collect_text_shapes<'a>(node: &'a XmlEl, out: &mut Vec<(&'a XmlEl, &'a XmlEl)>) {
    if matches!(node.name.as_str(), "sp" | "cxnSp" | "graphicFrame") {
        let mut bodies = Vec::new();
        node.find_all("txBody", &mut bodies);
        out.extend(bodies.into_iter().map(|body| (node, body)));
        return;
    }
    for child in &node.children {
        collect_text_shapes(child, out);
    }
}

fn sample_runs(paragraph: &XmlEl) -> Vec<SampleTextRun> {
    paragraph
        .children
        .iter()
        .filter_map(|run| {
            let text = if run.name == "br" {
                "\n"
            } else {
                run.child("t")?.text()
            };
            let superscript = run
                .child("rPr")
                .and_then(|pr| pr.attr("baseline"))
                .and_then(|value| value.parse::<i32>().ok())
                .is_some_and(|n| n > 0);
            Some(SampleTextRun {
                text: text.to_owned(),
                superscript,
            })
        })
        .collect()
}

fn classify(
    text: &str,
    sample: usize,
    binding: Option<&str>,
    layout: Option<&TemplateSlideLayout>,
    guidance: &mut TemplateGuidance,
) {
    let matches: Vec<_> = SIZES.captures_iter(text).collect();
    let mut previous_binding = None;
    let mut previous_rule = false;
    for (index, rule) in matches.iter().enumerate() {
        let prefix = text[..rule.get(0).unwrap().start()]
            .rsplit('\n')
            .next()
            .unwrap_or_default();
        if !previous_rule
            && rule.get(2).is_none()
            && !prefix
                .trim_matches(|ch: char| ch.is_whitespace() || matches!(ch, '“' | '"' | '('))
                .is_empty()
        {
            continue;
        }
        let end = matches
            .get(index + 1)
            .map_or(text.len(), |next| next.get(0).unwrap().start());
        let residue = &text[rule.get(0).unwrap().end()..end];
        let role = ROLE
            .captures(residue)
            .and_then(|captures| captures.get(1))
            .map(|role| role.as_str());
        let slot = binding.and_then(|key| layout?.placeholder(key).ok());
        let role = role.or_else(|| {
            if rule.get(2).is_some() {
                Some("label")
            } else if slot.is_some_and(|ph| ph.is_title()) || binding == Some("title") {
                Some("title")
            } else {
                binding.map(|_| "text")
            }
        });
        let Some(role) = role else { continue };
        let role = role.to_ascii_lowercase();
        let sizes_pt: Vec<_> = rule
            .get(1)
            .or_else(|| rule.get(2))
            .unwrap()
            .as_str()
            .split('/')
            .filter_map(|value| value.trim().parse().ok())
            .collect();
        let line_rule = LINES.captures(residue);
        let min_lines = line_rule
            .as_ref()
            .and_then(|m| m.get(1)?.as_str().parse().ok());
        let max_lines = line_rule
            .as_ref()
            .and_then(|m| m.get(2)?.as_str().parse().ok());
        let secondary =
            matches!(
                role.as_str(),
                "subhead" | "subheading" | "eyebrow" | "attribution"
            ) && (index > 0 || slot.is_some_and(|ph| ph.is_title()) || binding == Some("title"));
        let target = binding
            .map(str::to_owned)
            .or_else(|| {
                if secondary {
                    previous_binding.clone()
                } else {
                    None
                }
            })
            .or_else(|| infer_binding(layout?, &role));
        if !secondary && target.is_some() {
            previous_binding.clone_from(&target);
        }
        if !sizes_pt.is_empty() {
            previous_rule = true;
            guidance.slots.push(GuidanceSlot {
                sample,
                also_samples: Vec::new(),
                binding: target,
                role,
                secondary,
                sizes_pt,
                min_lines,
                max_lines,
                sentence_case: residue.to_lowercase().contains("sentence case"),
            });
        }
    }
    classify_prose(text, sample, binding, guidance);
}

fn classify_prose(
    text: &str,
    sample: usize,
    binding: Option<&str>,
    guidance: &mut TemplateGuidance,
) {
    let lower = text.replace('’', "'").replace('\n', " ").to_lowercase();
    for sentence in text.split_inclusive(['.', '!', '?']).map(str::trim) {
        let normalized = sentence.to_lowercase().replace('’', "'").replace('\n', " ");
        let imperative = [
            "use ", "don't ", "do not ", "always ", "add ", "copy ", "leave ",
        ]
        .iter()
        .any(|prefix| normalized.starts_with(prefix));
        let convention = [
            "superscript number",
            "source url",
            "speaker notes",
            "exactly as provided",
        ]
        .iter()
        .any(|phrase| normalized.contains(phrase));
        if imperative || convention {
            guidance.prose.push(GuidanceProse {
                sample,
                also_samples: Vec::new(),
                text: sentence.to_owned(),
            });
        }
    }
    for (when, kind) in [
        (
            lower.contains("exactly as provided"),
            GuidanceConventionKind::AsProvided,
        ),
        (
            lower.contains("superscript number")
                && (lower.contains("source") || lower.contains("notes")),
            GuidanceConventionKind::NumberedSources,
        ),
        (
            lower.starts_with("leave ") && (lower.contains("space") || lower.contains("empty")),
            GuidanceConventionKind::LeaveSpace,
        ),
    ] {
        if when {
            add_convention(guidance, sample, kind, binding.map(str::to_owned));
        }
    }
}

fn infer_binding(layout: &TemplateSlideLayout, role: &str) -> Option<String> {
    let mut candidates = layout.placeholders.iter().filter(|ph| match role {
        "headline" | "title" | "contents" => ph.is_title(),
        "subhead" | "subheading" | "attribution" => ph.ph_type.as_deref() == Some("subTitle"),
        _ => ph.is_content_slot(),
    });
    let first = candidates.next()?;
    candidates.next().is_none().then(|| first.binding_spec())
}

fn add_convention(
    guidance: &mut TemplateGuidance,
    sample: usize,
    kind: GuidanceConventionKind,
    binding: Option<String>,
) {
    let rule = GuidanceConvention {
        sample,
        also_samples: Vec::new(),
        kind,
        binding,
    };
    if !guidance.conventions.contains(&rule) {
        guidance.conventions.push(rule);
    }
}
