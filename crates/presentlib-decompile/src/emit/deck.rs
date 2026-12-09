//! `deck.html` assembly and per-slide `<slide>` wrappers.

use std::fmt::Write;

use super::EmitCtx;
use super::css::{format_background, push_gap_decl, push_padding_decl};
use super::format::{html_attr_escape, html_text_escape};
use super::node::emit_node;
use crate::DecompileOptions;
use crate::layout_infer::InferredSlide;
use presentlib_ir::{Direction, Transition, TransitionKind};

/// Build `deck.html` plus, when `split_slides` is set, the per-slide `(rel_path, html)` files.
pub(super) fn build_deck_html(
    title: Option<&str>,
    size_attr: String,
    has_overrides_css: bool,
    has_data_js: bool,
    slide_blocks: Vec<(usize, String)>,
    opts: &DecompileOptions,
) -> (String, Vec<(String, String)>) {
    let mut deck_html = String::new();
    putln!(deck_html, "<!doctype html>");
    if let Some(t) = title {
        putln!(
            deck_html,
            "<deck title=\"{}\" size=\"{size_attr}\">",
            html_attr_escape(t)
        );
    } else {
        putln!(deck_html, "<deck size=\"{size_attr}\">");
    }
    putln!(
        deck_html,
        "  <link rel=\"stylesheet\" href=\"styles.css\" />"
    );
    if has_overrides_css {
        putln!(
            deck_html,
            "  <link rel=\"stylesheet\" href=\"exact-overrides.css\" />"
        );
    }
    if has_data_js {
        putln!(deck_html, "  <script src=\"data.js\"></script>");
    }
    putln!(deck_html);

    let mut slide_files = Vec::new();
    if opts.split_slides {
        for (num, html) in slide_blocks {
            let rel = format!("slides/slide-{num:02}.html");
            putln!(deck_html, "  <include src=\"{rel}\" />");
            slide_files.push((rel, html));
        }
    } else {
        for (_, html) in slide_blocks {
            push_indented(&mut deck_html, &html);
            deck_html.push('\n');
        }
    }

    putln!(deck_html, "</deck>");
    (deck_html, slide_files)
}

/// Append `html` indented by one level, leaving blank lines blank.
fn push_indented(out: &mut String, html: &str) {
    for line in html.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            putln!(out, "  {line}");
        }
    }
}

pub(super) fn emit_slide(
    inf: &InferredSlide,
    slide_num: usize,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let slide_cls = format!("slide-{slide_num}");
    register_slide_layout(inf, &slide_cls, cx);

    put!(out, "<slide class=\"{slide_cls}\"");
    if let Some(name) = &inf.slide.name {
        put!(out, " name=\"{}\"", html_attr_escape(name));
    }
    if let Some(tr) = inf.slide.transition {
        put!(out, "{}", format_transition_attrs(tr));
    }
    putln!(out, ">");

    if let Some(notes) = &inf.slide.notes {
        putln!(out, "  <notes>{}</notes>", html_text_escape(notes));
    }

    for child in inf.flow_children.iter().chain(&inf.overlay_children) {
        emit_node(child, slide_num, 1, cx, out);
    }

    putln!(out, "</slide>");
}

fn register_slide_layout(inf: &InferredSlide, slide_cls: &str, cx: &mut EmitCtx<'_>) {
    let mut decls = String::new();
    if let Some(bg) = &inf.slide.background {
        putln!(decls, "  background: {};", format_background(bg));
    }
    push_padding_decl(&mut decls, inf.padding_pt);
    push_gap_decl(&mut decls, inf.gap_pt);
    if !decls.trim().is_empty() {
        cx.sc.add_layout_rule(slide_cls, &decls);
    }
}

fn format_transition_attrs(tr: Transition) -> String {
    let kind = match tr.kind {
        TransitionKind::Fade => "fade",
        TransitionKind::Push => "push",
        TransitionKind::Wipe => "wipe",
        TransitionKind::Cut => "cut",
        TransitionKind::Zoom => "zoom",
        TransitionKind::Morph => "morph",
        TransitionKind::Split => "split",
        TransitionKind::Reveal => "reveal",
        TransitionKind::Cover => "cover",
    };
    let mut s = format!(
        " transition=\"{kind}\" transition-duration=\"{}ms\"",
        tr.duration_ms
    );
    if let Some(dir) = tr.direction {
        let d = match dir {
            Direction::Left => "left",
            Direction::Right => "right",
            Direction::Up => "up",
            Direction::Down => "down",
        };
        put!(s, " transition-dir=\"{d}\"");
    }
    s
}
