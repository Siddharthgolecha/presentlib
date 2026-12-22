//! `presentlib template diff`: how the layouts of one template revision map onto the next.
//!
//! Each layout of the old revision is matched under its master by name, then by placeholder
//! signature, then by position, and every match says how it was found. `template migrate`
//! uses the same mapping, and applies only matches by name or signature unless told to accept
//! another.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Args;
use presentlib_ir::template::FOOTER_PLACEHOLDER_TYPES;
use presentlib_ir::{TemplatePackage, TemplatePlaceholder, TemplateSlideLayout};
use serde::Serialize;

use super::brief::fmt_pt;
use crate::pipeline::CliResult;

#[derive(Args)]
pub(crate) struct DiffArgs {
    /// The revision decks are built on now
    old: PathBuf,
    /// The new revision
    new: PathBuf,
    /// Map a layout by hand, as OLD=NEW (`Master/Name` or a bare name)
    #[arg(long = "accept", value_name = "OLD=NEW")]
    accept: Vec<String>,
    /// Write the mapping as JSON
    #[arg(long)]
    json: bool,
}

pub(crate) fn run(args: DiffArgs) -> CliResult<ExitCode> {
    let old = presentlib_parse::load_template(&args.old)?;
    let new = presentlib_parse::load_template(&args.new)?;
    let accepted = parse_accepts(&args.accept)?;
    let map = LayoutMap::new(&old, &new, &accepted)?;
    let report = Report::new(&old, &new, &map);
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print!(
            "{}",
            report.to_text(
                &args.old.display().to_string(),
                &args.new.display().to_string()
            )
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// `OLD=NEW` pairs from `--accept`.
pub(crate) fn parse_accepts(values: &[String]) -> CliResult<Vec<(String, String)>> {
    values
        .iter()
        .map(|value| {
            value
                .split_once('=')
                .map(|(a, b)| (a.trim().to_owned(), b.trim().to_owned()))
                .filter(|(a, b)| !a.is_empty() && !b.is_empty())
                .ok_or_else(|| format!("--accept takes OLD=NEW, not '{value}'").into())
        })
        .collect()
}

/// How a layout of the old revision was matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum MatchKind {
    /// Same master and name.
    Name,
    /// Same placeholder types and indexes, and the only such layout left in the master.
    Signature,
    /// Same position in the master, and nothing else matched. Needs `--accept`.
    Position,
    /// Mapped with `--accept`.
    Accepted,
}

impl MatchKind {
    /// Whether `migrate --write` applies the match without `--accept`.
    pub(crate) fn applies(self) -> bool {
        !matches!(self, Self::Position)
    }

    fn label(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Signature => "signature",
            Self::Position => "position only: confirm with --accept",
            Self::Accepted => "accepted",
        }
    }
}

/// Where one old layout went.
pub(crate) enum Outcome<'a> {
    Matched(&'a TemplateSlideLayout, MatchKind),
    /// More than one new layout has its signature.
    Ambiguous(Vec<&'a TemplateSlideLayout>),
    Missing,
}

pub(crate) struct LayoutMap<'a> {
    pub(crate) entries: Vec<(&'a TemplateSlideLayout, Outcome<'a>)>,
    /// New layouts nothing maps onto.
    pub(crate) added: Vec<&'a TemplateSlideLayout>,
}

impl<'a> LayoutMap<'a> {
    pub(crate) fn new(
        old: &'a TemplatePackage,
        new: &'a TemplatePackage,
        accepted: &[(String, String)],
    ) -> CliResult<Self> {
        let mut outcomes: Vec<Option<Outcome<'a>>> = old.layouts.iter().map(|_| None).collect();
        let mut taken: HashSet<&str> = HashSet::new();
        for (from, to) in accepted {
            let source = old.resolve_slide_layout(Some(from)).ok_or_else(|| {
                format!("--accept {from}={to}: the old revision has no layout '{from}'")
            })?;
            let target = new.resolve_slide_layout(Some(to)).ok_or_else(|| {
                format!("--accept {from}={to}: the new revision has no layout '{to}'")
            })?;
            let index = old
                .layouts
                .iter()
                .position(|l| l.zip_path == source.zip_path)
                .unwrap_or_default();
            outcomes[index] = Some(Outcome::Matched(target, MatchKind::Accepted));
            taken.insert(&target.zip_path);
        }
        let masters = MasterPairs::new(old, new);
        // Names first, across every master, so a signature or position match never takes a
        // layout that keeps its name.
        for (index, layout) in old.layouts.iter().enumerate() {
            if outcomes[index].is_some() {
                continue;
            }
            let found = masters.layouts_of(new, layout).into_iter().find(|l| {
                l.name.trim() == layout.name.trim() && !taken.contains(l.zip_path.as_str())
            });
            if let Some(found) = found {
                taken.insert(&found.zip_path);
                outcomes[index] = Some(Outcome::Matched(found, MatchKind::Name));
            }
        }
        for (index, layout) in old.layouts.iter().enumerate() {
            if outcomes[index].is_some() {
                continue;
            }
            let wanted = signature(&layout.placeholders);
            let candidates: Vec<&TemplateSlideLayout> = masters
                .layouts_of(new, layout)
                .into_iter()
                .filter(|l| {
                    !taken.contains(l.zip_path.as_str()) && signature(&l.placeholders) == wanted
                })
                .collect();
            match candidates.as_slice() {
                [] => {}
                [only] => {
                    taken.insert(&only.zip_path);
                    outcomes[index] = Some(Outcome::Matched(only, MatchKind::Signature));
                }
                _ => outcomes[index] = Some(Outcome::Ambiguous(candidates)),
            }
        }
        for (index, layout) in old.layouts.iter().enumerate() {
            if outcomes[index].is_some() {
                continue;
            }
            let position = siblings(old, layout)
                .iter()
                .position(|l| l.zip_path == layout.zip_path);
            let found = position
                .and_then(|p| masters.layouts_of(new, layout).get(p).copied())
                .filter(|l| !taken.contains(l.zip_path.as_str()));
            outcomes[index] = Some(match found {
                Some(found) => {
                    taken.insert(&found.zip_path);
                    Outcome::Matched(found, MatchKind::Position)
                }
                None => Outcome::Missing,
            });
        }
        let entries = old
            .layouts
            .iter()
            .zip(outcomes)
            .map(|(layout, outcome)| (layout, outcome.unwrap_or(Outcome::Missing)))
            .collect();
        let added = new
            .layouts
            .iter()
            .filter(|l| !taken.contains(l.zip_path.as_str()))
            .collect();
        Ok(Self { entries, added })
    }

    /// Where the old layout at `zip_path` went.
    pub(crate) fn outcome(&self, zip_path: &str) -> Option<&Outcome<'a>> {
        self.entries
            .iter()
            .find(|(old, _)| old.zip_path == zip_path)
            .map(|(_, outcome)| outcome)
    }
}

/// Which new master each old master's layouts are looked for under: the master of the same
/// name, else the one in the same position.
struct MasterPairs {
    pairs: Vec<(Option<String>, Option<String>)>,
}

impl MasterPairs {
    fn new(old: &TemplatePackage, new: &TemplatePackage) -> Self {
        let old_masters = master_paths(old);
        let new_masters = master_paths(new);
        let pairs = old_masters
            .iter()
            .enumerate()
            .map(|(i, (path, name))| {
                let by_name = name.as_ref().and_then(|name| {
                    new_masters
                        .iter()
                        .find(|(_, n)| n.as_deref() == Some(name.as_str()))
                });
                let target = by_name
                    .or_else(|| new_masters.get(i))
                    .map(|(p, _)| p.clone());
                (path.clone(), target.flatten())
            })
            .collect();
        Self { pairs }
    }

    /// The new revision's layouts under the master that corresponds to the old `layout`'s, in
    /// order.
    fn layouts_of<'t>(
        &self,
        new: &'t TemplatePackage,
        layout: &TemplateSlideLayout,
    ) -> Vec<&'t TemplateSlideLayout> {
        let master = self
            .pairs
            .iter()
            .find(|(old, _)| *old == layout.master_path)
            .and_then(|(_, new)| new.clone());
        new.layouts
            .iter()
            .filter(|l| l.master_path == master)
            .collect()
    }
}

/// The old revision's layouts under `layout`'s own master, in order.
fn siblings<'t>(
    old: &'t TemplatePackage,
    layout: &TemplateSlideLayout,
) -> Vec<&'t TemplateSlideLayout> {
    old.layouts
        .iter()
        .filter(|l| l.master_path == layout.master_path)
        .collect()
}

fn master_paths(tpl: &TemplatePackage) -> Vec<(Option<String>, Option<String>)> {
    let mut out: Vec<(Option<String>, Option<String>)> = Vec::new();
    for layout in &tpl.layouts {
        if !out.iter().any(|(path, _)| *path == layout.master_path) {
            out.push((layout.master_path.clone(), layout.master_name.clone()));
        }
    }
    out
}

/// Content placeholders by type and index; footers are left out, since revisions move them
/// freely.
fn signature(placeholders: &[TemplatePlaceholder]) -> Vec<(String, String)> {
    let mut sig: Vec<(String, String)> = placeholders
        .iter()
        .filter(|ph| {
            !ph.ph_type
                .as_deref()
                .is_some_and(|t| FOOTER_PLACEHOLDER_TYPES.contains(&t))
        })
        .map(|ph| {
            (
                ph.ph_type.clone().unwrap_or_else(|| "obj".into()),
                ph.ph_idx.clone().unwrap_or_default(),
            )
        })
        .collect();
    sig.sort();
    sig
}

/// The new placeholder an old one becomes: the same type and index, else the only one of its
/// type, else none.
pub(crate) fn map_placeholder<'a>(
    old: &TemplatePlaceholder,
    new_layout: &'a TemplateSlideLayout,
) -> Option<&'a TemplatePlaceholder> {
    let same_type = |ph: &&TemplatePlaceholder| ph.ph_type == old.ph_type;
    new_layout
        .placeholders
        .iter()
        .find(|ph| same_type(ph) && ph.ph_idx == old.ph_idx)
        .or_else(|| {
            let mut of_type = new_layout.placeholders.iter().filter(same_type);
            match (of_type.next(), of_type.next()) {
                (Some(only), None) => Some(only),
                _ => None,
            }
        })
}

/// The `layout="..."` value that names `layout` in `tpl`: its bare name when that is unique,
/// else `Master/Name`, else its part name.
pub(crate) fn reference(tpl: &TemplatePackage, layout: &TemplateSlideLayout) -> String {
    let name = layout.name.trim();
    if tpl.layout_candidates(name).len() == 1 {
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

fn label(layout: &TemplateSlideLayout) -> String {
    match &layout.master_name {
        Some(master) => format!("{master}/{}", layout.name),
        None => layout.name.clone(),
    }
}

#[derive(Serialize)]
struct Report {
    layouts: Vec<LayoutRow>,
    added: Vec<String>,
    theme: Vec<String>,
}

#[derive(Serialize)]
struct LayoutRow {
    old: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    new: Option<String>,
    /// `name`, `signature`, `position`, `accepted`, `ambiguous` or `missing`.
    matched_by: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    candidates: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    changes: Vec<String>,
}

impl Report {
    fn new(old: &TemplatePackage, new: &TemplatePackage, map: &LayoutMap<'_>) -> Self {
        let layouts = map
            .entries
            .iter()
            .map(|(layout, outcome)| match outcome {
                Outcome::Matched(found, kind) => LayoutRow {
                    old: label(layout),
                    new: Some(label(found)),
                    matched_by: serde_json::to_value(kind)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default(),
                    candidates: Vec::new(),
                    changes: placeholder_changes(layout, found),
                },
                Outcome::Ambiguous(candidates) => LayoutRow {
                    old: label(layout),
                    new: None,
                    matched_by: "ambiguous".into(),
                    candidates: candidates.iter().map(|l| label(l)).collect(),
                    changes: Vec::new(),
                },
                Outcome::Missing => LayoutRow {
                    old: label(layout),
                    new: None,
                    matched_by: "missing".into(),
                    candidates: Vec::new(),
                    changes: Vec::new(),
                },
            })
            .collect();
        Self {
            layouts,
            added: map.added.iter().map(|l| label(l)).collect(),
            theme: theme_changes(old, new),
        }
    }

    fn to_text(&self, old: &str, new: &str) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Layouts of {old} in {new}:");
        for row in &self.layouts {
            match &row.new {
                Some(found) => {
                    let how = match row.matched_by.as_str() {
                        "position" => MatchKind::Position.label(),
                        other => other,
                    };
                    let _ = writeln!(out, "  {} -> {found} ({how})", row.old);
                }
                None if row.matched_by == "ambiguous" => {
                    let _ = writeln!(
                        out,
                        "  {} -> ambiguous: {}; choose with --accept",
                        row.old,
                        row.candidates.join(", ")
                    );
                }
                None => {
                    let _ = writeln!(out, "  {} -> no match; map it with --accept", row.old);
                }
            }
            for change in &row.changes {
                let _ = writeln!(out, "      {change}");
            }
        }
        if !self.added.is_empty() {
            let _ = writeln!(out, "New layouts: {}", self.added.join(", "));
        }
        if !self.theme.is_empty() {
            let _ = writeln!(out, "Theme:");
            for change in &self.theme {
                let _ = writeln!(out, "  {change}");
            }
        }
        out
    }
}

fn placeholder_changes(old: &TemplateSlideLayout, new: &TemplateSlideLayout) -> Vec<String> {
    let mut changes = Vec::new();
    for ph in &old.placeholders {
        let name = placeholder_name(ph);
        let Some(found) = map_placeholder(ph, new) else {
            changes.push(format!("{name}: removed"));
            continue;
        };
        if found.ph_idx != ph.ph_idx {
            changes.push(format!("{name}: now {}", placeholder_name(found)));
        }
        let frame = |p: &TemplatePlaceholder| [p.x_pt, p.y_pt, p.width_pt, p.height_pt];
        if frame(ph)
            .iter()
            .zip(frame(found))
            .any(|(a, b)| (a - b).abs() > 0.5)
        {
            changes.push(format!(
                "{name}: frame {} -> {}",
                fmt_frame(frame(ph)),
                fmt_frame(frame(found))
            ));
        }
        if let (Some(a), Some(b)) = (ph.text.font_size_pt, found.text.font_size_pt)
            && (a - b).abs() > 0.05
        {
            changes.push(format!("{name}: {} -> {} pt", fmt_pt(a), fmt_pt(b)));
        }
        if ph.text.font_family != found.text.font_family
            && let (Some(a), Some(b)) = (&ph.text.font_family, &found.text.font_family)
        {
            changes.push(format!("{name}: {a} -> {b}"));
        }
    }
    for ph in &new.placeholders {
        if !old
            .placeholders
            .iter()
            .any(|o| map_placeholder(o, new).is_some_and(|f| std::ptr::eq(f, ph)))
        {
            changes.push(format!("{}: added", placeholder_name(ph)));
        }
    }
    changes
}

fn placeholder_name(ph: &TemplatePlaceholder) -> String {
    let kind = ph.ph_type.as_deref().unwrap_or("content");
    match &ph.ph_idx {
        Some(idx) => format!("{kind} (idx {idx})"),
        None => kind.to_owned(),
    }
}

fn fmt_frame(frame: [f32; 4]) -> String {
    let parts: Vec<String> = frame.iter().map(|v| fmt_pt(*v)).collect();
    format!("[{}]", parts.join(", "))
}

/// Colour and font changes per master, from its first layout's effective theme.
fn theme_changes(old: &TemplatePackage, new: &TemplatePackage) -> Vec<String> {
    let masters = MasterPairs::new(old, new);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for layout in &old.layouts {
        if !seen.insert(layout.master_path.clone()) {
            continue;
        }
        let Some(other) = masters.layouts_of(new, layout).first().copied() else {
            continue;
        };
        let master = layout
            .master_name
            .clone()
            .unwrap_or_else(|| "master".into());
        let mut keys: Vec<&String> = layout.theme_colors.keys().collect();
        keys.sort();
        for key in keys {
            if !(key.starts_with("accent") || matches!(key.as_str(), "dk1" | "lt1" | "dk2" | "lt2"))
            {
                continue;
            }
            let (a, b) = (layout.theme_colors.get(key), other.theme_colors.get(key));
            if let (Some(a), Some(b)) = (a, b)
                && a != b
            {
                out.push(format!(
                    "{master}: {key} #{} -> #{}",
                    a.to_ooxml_hex(),
                    b.to_ooxml_hex()
                ));
            }
        }
        for (what, a, b) in [
            ("heading font", &layout.heading_font, &other.heading_font),
            ("body font", &layout.body_font, &other.body_font),
        ] {
            if a != b
                && let (Some(a), Some(b)) = (a, b)
            {
                out.push(format!("{master}: {what} {a} -> {b}"));
            }
        }
    }
    out
}
