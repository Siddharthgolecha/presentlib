//! `presentlib template migrate`: move a deck from the template revision it is built on to a
//! new one.
//!
//! The dry run (the default) prints how each slide's layout and placeholders map onto the new
//! revision, writes a before/after contact sheet and re-checks conformance on the new
//! revision. `--write` edits the deck's sources in place (only the attribute values that
//! change, so formatting and comments survive) and moves the accepted revision forward in
//! `template-policy.json`. Matches found only by position, ambiguous matches and layouts with
//! no match stop the run until `--accept OLD=NEW` settles them.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::Args;
use presentlib_ir::{Deck, Node, TemplatePackage, TemplatePolicy};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutOptions};
use presentlib_style::AuthoredText;
use presentlib_svg::{DEFAULT_PREVIEW_BYTE_LIMIT, SvgOptions, render_deck_svgs_bounded};

use super::diff::{LayoutMap, Outcome, map_placeholder, parse_accepts, reference};
use crate::commands::build::template_preview;
use crate::pipeline::{CliResult, load_template_policy};

#[derive(Args)]
pub(crate) struct MigrateArgs {
    /// The deck to move. It names its current template with `template="..."`
    deck: PathBuf,
    /// The new template revision
    #[arg(long)]
    to: PathBuf,
    /// Edit the deck's files and the policy. Without it, only report
    #[arg(long)]
    write: bool,
    /// Map a layout by hand, as OLD=NEW; needed for a match found only by position
    #[arg(long = "accept", value_name = "OLD=NEW")]
    accept: Vec<String>,
    /// Where to write the before/after contact sheet [default: build/migrate next to the deck]
    #[arg(long)]
    sheet: Option<PathBuf>,
    /// Do not write the contact sheet
    #[arg(long)]
    no_sheet: bool,
}

pub(crate) fn run(args: MigrateArgs) -> CliResult<ExitCode> {
    let deck_dir = crate::pipeline::parent_or_cwd(&args.deck).to_path_buf();
    let deck = presentlib_parse::parse_deck_file_with_options(
        &args.deck,
        &presentlib_parse::native_host_options(None),
    )?;
    let (Some(old_ref), Some(old)) = (deck.template.clone(), deck.template_pkg.clone()) else {
        return Err(format!(
            "{} has no template=\"...\" to migrate from",
            args.deck.display()
        )
        .into());
    };
    let new = presentlib_parse::load_template(&args.to)?;
    if new.sha256 == old.sha256 {
        println!("{} is already built on this revision", args.deck.display());
        return Ok(ExitCode::SUCCESS);
    }
    let accepted = parse_accepts(&args.accept)?;
    let map = LayoutMap::new(&old, &new, &accepted)?;
    let plan = Plan::new(&deck, &old, &new, &map);

    let new_ref = template_reference(&deck_dir, &args.to);
    let mut edits = plan.edits.clone();
    edits.push(Edit {
        file: args.deck.clone(),
        at: Location::Deck,
        attr: "template",
        old: old_ref.clone(),
        new: new_ref.clone(),
        what: "the deck's template".into(),
    });
    let (resolved, manual_edits) = locate_edits(&edits, &args.deck)?;

    let mut before = lay_out(&deck);
    let mut after_deck = plan.apply(&deck, &new);
    after_deck.template = Some(new_ref.clone());
    let mut after = lay_out(&after_deck);
    let policy = load_template_policy(&args.deck)?;
    // Check the new revision as the policy will stand after the migration.
    let advanced = policy.map(|mut p| {
        advance_revision(&mut p, &old.sha256, &new.sha256);
        p
    });
    let conformance =
        presentlib_layout::template_fidelity::template_conformance(&after, advanced.as_ref());

    print!("{}", plan.report(&old_ref, &new_ref));
    let shown_dir = deck_dir.canonicalize().unwrap_or_else(|_| deck_dir.clone());
    for (edit, _) in &resolved {
        let canonical = edit
            .file
            .canonicalize()
            .unwrap_or_else(|_| edit.file.clone());
        let file = canonical.strip_prefix(&shown_dir).unwrap_or(&edit.file);
        println!(
            "  edit {}: {} {}=\"{}\" -> \"{}\"",
            file.display(),
            edit.what,
            edit.attr,
            edit.old,
            edit.new
        );
    }
    let mut manual = plan.manual.clone();
    manual.extend(manual_edits);
    for item in &manual {
        println!("  change by hand: {item}");
    }
    let overrides = class_b(&before);
    for item in &overrides {
        println!("  keeps its own value (class B): {item}");
    }
    let findings = conformance
        .diagnostics
        .iter()
        .filter(|d| d.level != presentlib_ir::DiagnosticLevel::Advisory)
        .count();
    println!(
        "on the new revision: {} ({findings} finding{})",
        conformance.summary,
        if findings == 1 { "" } else { "s" }
    );
    for d in conformance.diagnostics.iter().take(20) {
        println!("  {}", d.message);
    }
    if !args.no_sheet {
        let dir = args
            .sheet
            .clone()
            .unwrap_or_else(|| deck_dir.join("build").join("migrate"));
        write_sheet(&dir, &plan, &overrides, &mut before, &mut after, &deck_dir)?;
        println!("contact sheet: {}", dir.join("index.html").display());
    }

    if !plan.problems.is_empty() {
        for problem in &plan.problems {
            eprintln!("error: {problem}");
        }
        return Ok(ExitCode::FAILURE);
    }
    if !args.write {
        println!("dry run: nothing written. Run again with --write to apply the edits above");
        return Ok(ExitCode::SUCCESS);
    }
    apply_edits(&resolved)?;
    if let Some(policy) = advanced {
        let path = deck_dir.join("template-policy.json");
        std::fs::write(&path, serde_json::to_string_pretty(&policy)? + "\n")?;
        println!(
            "accepted revision {} in {}",
            &new.sha256[..12],
            path.display()
        );
    }
    println!(
        "wrote {} edits. Rebuild with: presentlib build {} --strict",
        resolved.len(),
        args.deck.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// The policy accepts the new revision in place of the old one.
fn advance_revision(policy: &mut TemplatePolicy, old: &str, new: &str) {
    policy
        .accepted_revisions
        .retain(|sha| !sha.eq_ignore_ascii_case(old));
    if !policy
        .accepted_revisions
        .iter()
        .any(|sha| sha.eq_ignore_ascii_case(new))
    {
        policy.accepted_revisions.push(new.to_owned());
    }
}

/// `template="..."` for `to`, relative to the deck's folder when it is inside it.
fn template_reference(deck_dir: &Path, to: &Path) -> String {
    let absolute = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let to = absolute(to);
    match to.strip_prefix(absolute(deck_dir)) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => to.to_string_lossy().into_owned(),
    }
}

fn lay_out(deck: &Deck) -> LayoutDeck {
    let styled = presentlib_style::style_deck(deck);
    presentlib_layout::layout_deck_with(&styled, LayoutOptions::default())
}

/// What the migration changes, slide by slide.
struct Plan {
    rows: Vec<SlideRow>,
    edits: Vec<Edit>,
    /// Values the deck computes (`{{ }}`, `p-for`) or that could not be found in its files.
    manual: Vec<String>,
    /// What stops the run: no match, an ambiguous match, a match by position only, or a
    /// placeholder the new layout lacks.
    problems: Vec<String>,
    /// For each slide, its new `layout="..."` and placeholder values, for the after preview.
    slide_layouts: Vec<Option<String>>,
    placeholder_specs: BTreeMap<(usize, Vec<usize>), String>,
}

struct SlideRow {
    number: usize,
    old: String,
    new: String,
    how: String,
}

#[derive(Clone)]
struct Edit {
    file: PathBuf,
    at: Location,
    attr: &'static str,
    old: String,
    new: String,
    what: String,
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Location {
    /// The `<deck>` element.
    Deck,
    /// The element that starts at this 1-based line and column.
    Element {
        line: usize,
        col: usize,
        tag: String,
    },
}

impl Plan {
    fn new(deck: &Deck, old: &TemplatePackage, new: &TemplatePackage, map: &LayoutMap<'_>) -> Self {
        let mut plan = Self {
            rows: Vec::new(),
            edits: Vec::new(),
            manual: Vec::new(),
            problems: Vec::new(),
            slide_layouts: Vec::new(),
            placeholder_specs: BTreeMap::new(),
        };
        for (index, slide) in deck.slides.iter().enumerate() {
            let number = index + 1;
            plan.slide_layouts.push(slide.layout.clone());
            if slide.root.attrs.contains_key("pptx") {
                continue;
            }
            let Some(old_layout) = old.resolve_slide_layout(slide.layout.as_deref()) else {
                continue;
            };
            let shown = slide
                .layout
                .clone()
                .unwrap_or_else(|| old_layout.name.clone());
            let Some(outcome) = map.outcome(&old_layout.zip_path) else {
                continue;
            };
            let (target, kind) = match outcome {
                Outcome::Matched(target, kind) => (*target, *kind),
                Outcome::Ambiguous(candidates) => {
                    let names: Vec<String> = candidates.iter().map(|l| reference(new, l)).collect();
                    plan.problems.push(format!(
                        "slide {number}: layout '{shown}' matches {} in the new revision; choose with --accept \"{shown}=...\"",
                        names.join(", ")
                    ));
                    continue;
                }
                Outcome::Missing => {
                    plan.problems.push(format!(
                        "slide {number}: layout '{shown}' has no match in the new revision; map it with --accept \"{shown}=...\""
                    ));
                    continue;
                }
            };
            if !kind.applies() {
                plan.problems.push(format!(
                    "slide {number}: layout '{shown}' matches '{}' only by its position; confirm with --accept \"{shown}={}\"",
                    reference(new, target),
                    reference(new, target)
                ));
            }
            let new_ref = reference(new, target);
            plan.rows.push(SlideRow {
                number,
                old: shown.clone(),
                new: new_ref.clone(),
                how: format!("{kind:?}").to_lowercase(),
            });
            if slide.layout.is_some() && slide.layout.as_deref() != Some(new_ref.as_str()) {
                plan.edit_or_manual(
                    &slide.root,
                    "layout",
                    &shown,
                    &new_ref,
                    format!("slide {number}"),
                );
                plan.slide_layouts[index] = Some(new_ref.clone());
            }
            plan.placeholders(
                index,
                &slide.root,
                &mut Vec::new(),
                target,
                old,
                slide.layout.as_deref(),
            );
        }
        plan
    }

    /// Plan the edit of `attr` on `node`, or list it for a manual change when the value is
    /// computed by the deck.
    fn edit_or_manual(
        &mut self,
        node: &Node,
        attr: &'static str,
        old: &str,
        new: &str,
        what: String,
    ) {
        let computed = old.contains("{{") || node.attrs.contains_key("p-for");
        match node.span {
            Some(span) if !computed => self.edits.push(Edit {
                file: node.source_file.clone().unwrap_or_default(),
                at: Location::Element {
                    line: span.line,
                    col: span.col,
                    tag: node.tag.clone(),
                },
                attr,
                old: old.to_owned(),
                new: new.to_owned(),
                what,
            }),
            _ => self
                .manual
                .push(format!("{what}: {attr}=\"{old}\" should become \"{new}\"")),
        }
    }

    /// Plan the placeholder edits for `node` and its descendants. `path` is `node`'s position
    /// under the slide root.
    fn placeholders(
        &mut self,
        slide: usize,
        node: &Node,
        path: &mut Vec<usize>,
        new_layout: &presentlib_ir::TemplateSlideLayout,
        old: &TemplatePackage,
        layout_ref: Option<&str>,
    ) {
        if let Some(spec) = node.placeholder.as_deref()
            && !spec.eq_ignore_ascii_case("none")
            && let Ok(old_ph) = old.resolve_placeholder(layout_ref, spec)
        {
            let what = format!("slide {} <{}>", slide + 1, node.tag);
            match map_placeholder(old_ph, new_layout) {
                None => self.problems.push(format!(
                    "{what}: placeholder '{spec}' has no counterpart on '{}'; bind it to another or leave it free",
                    new_layout.name
                )),
                Some(target) => {
                    let still = presentlib_ir::template::match_spec(new_layout, spec)
                        .is_some_and(|ph| ph.ph_type == target.ph_type && ph.ph_idx == target.ph_idx);
                    if !still {
                        let new_spec = match &target.ph_idx {
                            Some(idx) => format!("idx:{idx}"),
                            None => target.ph_type.clone().unwrap_or_else(|| "title".into()),
                        };
                        self.edit_or_manual(node, "placeholder", spec, &new_spec, what);
                        self.placeholder_specs.insert((slide, path.clone()), new_spec);
                    }
                }
            }
        }
        for (i, child) in node.children().iter().enumerate() {
            path.push(i);
            self.placeholders(slide, child, path, new_layout, old, layout_ref);
            path.pop();
        }
    }

    /// `deck` on the new revision, with the planned layout and placeholder values.
    fn apply(&self, deck: &Deck, new: &TemplatePackage) -> Deck {
        let mut out = deck.clone();
        if !out.size_explicit {
            out.size.width_pt = new.width_pt;
            out.size.height_pt = new.height_pt;
        }
        out.template_pkg = Some(Arc::new(new.clone()));
        for (index, slide) in out.slides.iter_mut().enumerate() {
            if let Some(layout) = self.slide_layouts.get(index) {
                slide.layout.clone_from(layout);
            }
        }
        for ((slide, path), spec) in &self.placeholder_specs {
            if let Some(node) = out
                .slides
                .get_mut(*slide)
                .and_then(|s| node_at(&mut s.root, path))
            {
                node.placeholder = Some(spec.clone());
            }
        }
        out
    }

    fn report(&self, old: &str, new: &str) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "Migrating from {old} to {new}:");
        for row in &self.rows {
            let arrow = if row.old == row.new {
                "stays".to_owned()
            } else {
                format!("-> {}", row.new)
            };
            let _ = writeln!(
                out,
                "  slide {}: {} {arrow} ({})",
                row.number, row.old, row.how
            );
        }
        out
    }
}

fn node_at<'a>(node: &'a mut Node, path: &[usize]) -> Option<&'a mut Node> {
    let Some((first, rest)) = path.split_first() else {
        return Some(node);
    };
    let child = node.children_mut()?.get_mut(*first)?;
    node_at(child, rest)
}

/// Bound text with authored properties, which a migration keeps.
fn class_b(laid: &LayoutDeck) -> Vec<String> {
    fn walk(node: &LayoutNode, slide: usize, out: &mut Vec<String>) {
        if node.placeholder_match.is_some() {
            let authored = node.style.authored_text;
            let names: Vec<&str> = [
                (AuthoredText::SIZE, "size"),
                (AuthoredText::FAMILY, "font"),
                (AuthoredText::COLOR, "colour"),
                (AuthoredText::WEIGHT, "weight"),
                (AuthoredText::ITALIC, "slant"),
                (AuthoredText::ALIGN, "alignment"),
                (AuthoredText::LINE_HEIGHT, "line height"),
            ]
            .into_iter()
            .filter(|(bit, _)| authored.has(*bit))
            .map(|(_, name)| name)
            .collect();
            if !names.is_empty() {
                out.push(format!(
                    "slide {slide} <{}>: {}",
                    node.node.tag,
                    names.join(", ")
                ));
            }
        }
        for child in &node.children {
            walk(child, slide, out);
        }
    }
    let mut out = Vec::new();
    for slide in &laid.slides {
        walk(&slide.root, slide.index + 1, &mut out);
    }
    out
}

/// An edit and the byte range of the value it replaces.
type Located = (Edit, std::ops::Range<usize>);

/// Find each edit's attribute value in its file. Returns the edits found, with the byte range
/// of their value, and a note for each one that was not.
fn locate_edits(edits: &[Edit], deck: &Path) -> CliResult<(Vec<Located>, Vec<String>)> {
    let mut found: Vec<Located> = Vec::new();
    let mut manual = Vec::new();
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    for edit in edits {
        let file = if edit.file.as_os_str().is_empty() {
            deck.to_path_buf()
        } else {
            edit.file.clone()
        };
        if !texts.contains_key(&file) {
            texts.insert(file.clone(), std::fs::read_to_string(&file)?);
        }
        let text = &texts[&file];
        let range = match &edit.at {
            Location::Deck => {
                find_tag(text, "deck").and_then(|start| attribute_value(text, start, edit.attr))
            }
            Location::Element { line, col, tag } => offset_of(text, *line, *col)
                .filter(|&at| {
                    text[at..].starts_with('<') && text[at + 1..].starts_with(tag.as_str())
                })
                .and_then(|at| attribute_value(text, at, edit.attr)),
        };
        match range {
            Some(range)
                if text[range.clone()] == *edit.old
                    || unescape(&text[range.clone()]) == edit.old =>
            {
                // A p-for or an include can reach one element more than once; apply it once,
                // and leave conflicting values to the author.
                if let Some((other, _)) = found.iter().find(|(e, r)| e.file == file && *r == range)
                {
                    if other.new != edit.new {
                        manual.push(format!(
                            "{}: {}=\"{}\" is shared by slides that need \"{}\" and \"{}\"",
                            edit.what, edit.attr, edit.old, other.new, edit.new
                        ));
                    }
                    continue;
                }
                let mut edit = edit.clone();
                edit.file.clone_from(&file);
                found.push((edit, range));
            }
            Some(range) if text[range.clone()].contains("{{") => manual.push(format!(
                "{}: {}=\"{}\" is computed by the deck; change it to give \"{}\"",
                edit.what, edit.attr, &text[range], edit.new
            )),
            _ => manual.push(format!(
                "{}: {}=\"{}\" should become \"{}\" (not found as written in {})",
                edit.what,
                edit.attr,
                edit.old,
                edit.new,
                file.display()
            )),
        }
    }
    Ok((found, manual))
}

fn apply_edits(edits: &[Located]) -> CliResult<()> {
    let mut by_file: BTreeMap<&Path, Vec<(&Edit, std::ops::Range<usize>)>> = BTreeMap::new();
    for (edit, range) in edits {
        by_file
            .entry(edit.file.as_path())
            .or_default()
            .push((edit, range.clone()));
    }
    for (file, mut edits) in by_file {
        let mut text = std::fs::read_to_string(file)?;
        edits.sort_by_key(|(_, range)| std::cmp::Reverse(range.start));
        for (edit, range) in edits {
            text.replace_range(range, &escape(&edit.new));
        }
        std::fs::write(file, text)?;
    }
    Ok(())
}

/// Byte offset of a 1-based line and character column.
fn offset_of(text: &str, line: usize, col: usize) -> Option<usize> {
    let start = if line <= 1 {
        0
    } else {
        text.match_indices('\n').nth(line - 2)?.0 + 1
    };
    let rest = &text[start..];
    let column = rest
        .char_indices()
        .nth(col.saturating_sub(1))
        .map(|(i, _)| i)?;
    Some(start + column)
}

/// The first `<tag` outside a comment.
fn find_tag(text: &str, tag: &str) -> Option<usize> {
    let mut at = 0;
    while let Some(found) = text[at..].find('<') {
        let start = at + found;
        if text[start..].starts_with("<!--") {
            at = start + text[start..].find("-->")? + 3;
            continue;
        }
        let rest = &text[start + 1..];
        if rest.len() > tag.len()
            && rest[..tag.len()].eq_ignore_ascii_case(tag)
            && rest[tag.len()..].starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/')
        {
            return Some(start);
        }
        at = start + 1;
    }
    None
}

/// The byte range of `attr`'s quoted value in the start tag at `start`.
fn attribute_value(text: &str, start: usize, attr: &str) -> Option<std::ops::Range<usize>> {
    let bytes = text.as_bytes();
    let mut i = start + 1;
    // Skip the tag name.
    while i < bytes.len() && !bytes[i].is_ascii_whitespace() && bytes[i] != b'>' && bytes[i] != b'/'
    {
        i += 1;
    }
    loop {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        if i >= bytes.len() || bytes[i] == b'>' {
            return None;
        }
        let name_start = i;
        while i < bytes.len()
            && !bytes[i].is_ascii_whitespace()
            && !matches!(bytes[i], b'=' | b'>' | b'/')
        {
            i += 1;
        }
        let name = &text[name_start..i];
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
        let (value_start, value_end) = match bytes.get(i) {
            Some(&quote @ (b'"' | b'\'')) => {
                let end = i + 1 + text[i + 1..].find(quote as char)?;
                (i + 1, end)
            }
            Some(_) => {
                let mut end = i;
                while end < bytes.len() && !bytes[end].is_ascii_whitespace() && bytes[end] != b'>' {
                    end += 1;
                }
                (i, end)
            }
            None => return None,
        };
        if name.eq_ignore_ascii_case(attr) {
            return Some(value_start..value_end);
        }
        i = value_end + 1;
    }
}

fn unescape(value: &str) -> String {
    value
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn escape(value: &str) -> String {
    value.replace('&', "&amp;").replace('"', "&quot;")
}

/// Before and after previews, side by side, one row per slide.
fn write_sheet(
    dir: &Path,
    plan: &Plan,
    overrides: &[String],
    before: &mut LayoutDeck,
    after: &mut LayoutDeck,
    base: &Path,
) -> CliResult<()> {
    std::fs::create_dir_all(dir)?;
    let before_svgs = previews(before, base)?;
    let after_svgs = previews(after, base)?;
    let mut html = String::from(
        "<!doctype html><meta charset=\"utf-8\"><title>Template migration</title>\n<style>body{font:14px system-ui;margin:24px}\
         figure{display:inline-block;margin:0 12px 24px 0;width:46%}img{width:100%;border:1px solid #ccc}\
         figcaption{margin:4px 0}</style>\n",
    );
    for (i, (b, a)) in before_svgs.iter().zip(&after_svgs).enumerate() {
        let n = i + 1;
        std::fs::write(dir.join(format!("before-{n:02}.svg")), b)?;
        std::fs::write(dir.join(format!("after-{n:02}.svg")), a)?;
        let caption = plan
            .rows
            .iter()
            .find(|r| r.number == n)
            .map(|r| format!("{} → {} ({})", r.old, r.new, r.how))
            .unwrap_or_default();
        let _ = writeln!(
            html,
            "<h2>Slide {n}</h2><p>{}</p><figure><img src=\"before-{n:02}.svg\"><figcaption>Before</figcaption></figure>\
             <figure><img src=\"after-{n:02}.svg\"><figcaption>After</figcaption></figure>",
            caption.replace('&', "&amp;").replace('<', "&lt;")
        );
    }
    for item in overrides {
        let _ = writeln!(
            html,
            "<p>Keeps its own value: {}</p>",
            item.replace('<', "&lt;")
        );
    }
    std::fs::write(dir.join("index.html"), html)?;
    Ok(())
}

fn previews(laid: &mut LayoutDeck, base: &Path) -> CliResult<Vec<String>> {
    let scratch = tempfile::Builder::new().suffix(".pptx").tempfile()?;
    presentlib_pptx::write_pptx_file(laid, scratch.path(), Some(base))?;
    if laid.template_pkg.is_some() {
        template_preview::add_artwork(laid, scratch.path())?;
    }
    let opts = SvgOptions {
        base_dir: Some(base.to_path_buf()),
        ..Default::default()
    };
    Ok(render_deck_svgs_bounded(
        laid,
        opts,
        DEFAULT_PREVIEW_BYTE_LIMIT,
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_attribute_values_in_a_start_tag() {
        let text = "<!-- <deck x> -->\n<deck title='A' template=\"old.potx\">\n  <slide  layout = \"Two Content\" >";
        let deck = find_tag(text, "deck").unwrap();
        assert_eq!(
            &text[attribute_value(text, deck, "template").unwrap()],
            "old.potx"
        );
        let slide = offset_of(text, 3, 3).unwrap();
        assert!(text[slide..].starts_with("<slide"));
        assert_eq!(
            &text[attribute_value(text, slide, "layout").unwrap()],
            "Two Content"
        );
        assert!(attribute_value(text, slide, "name").is_none());
    }

    #[test]
    fn the_policy_accepts_the_new_revision_instead_of_the_old() {
        let mut policy = TemplatePolicy {
            accepted_revisions: vec!["aaa".into(), "ccc".into()],
            ..Default::default()
        };
        advance_revision(&mut policy, "AAA", "bbb");
        assert_eq!(policy.accepted_revisions, ["ccc", "bbb"]);
    }
}
