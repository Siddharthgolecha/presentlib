//! `deck.html` assembly and per-slide `<slide>` wrappers.

use std::fmt::Write;

use super::EmitCtx;
use super::css::{format_background, push_gap_decl, push_padding_decl};
use super::format::{html_attr_escape, html_text_escape};
use super::node::emit_node;
use crate::DecompileOptions;
use crate::layout_infer::InferredSlide;
use presentlib_ir::{
    DeckMetadata, Direction, NoteBlock, RichSpan, SlideSection, Transition, TransitionKind,
};

pub(super) struct DeckHtmlInputs<'a> {
    pub title: Option<&'a str>,
    pub metadata: &'a DeckMetadata,
    pub sections: &'a [SlideSection],
    pub size_attr: String,
    pub has_overrides_css: bool,
    pub has_data_js: bool,
    pub slide_blocks: Vec<(usize, String)>,
    pub opts: &'a DecompileOptions,
}

/// Build `deck.html` plus, when `split_slides` is set, the per-slide `(rel_path, html)` files.
pub(super) fn build_deck_html(inputs: DeckHtmlInputs<'_>) -> (String, Vec<(String, String)>) {
    let mut deck_html = String::new();
    putln!(deck_html, "<!doctype html>");
    put!(deck_html, "<deck");
    if let Some(t) = inputs.title {
        put!(deck_html, " title=\"{}\"", html_attr_escape(t));
    }
    if let Some(v) = &inputs.metadata.author {
        put!(deck_html, " author=\"{}\"", html_attr_escape(v));
    }
    if let Some(v) = &inputs.metadata.subject {
        put!(deck_html, " subject=\"{}\"", html_attr_escape(v));
    }
    if let Some(v) = &inputs.metadata.company {
        put!(deck_html, " company=\"{}\"", html_attr_escape(v));
    }
    if let Some(v) = &inputs.metadata.description {
        put!(deck_html, " description=\"{}\"", html_attr_escape(v));
    }
    if let Some(v) = &inputs.metadata.keywords {
        put!(deck_html, " keywords=\"{}\"", html_attr_escape(v));
    }
    putln!(deck_html, " size=\"{}\">", inputs.size_attr);
    putln!(
        deck_html,
        "  <link rel=\"stylesheet\" href=\"styles.css\" />"
    );
    if inputs.has_overrides_css {
        putln!(
            deck_html,
            "  <link rel=\"stylesheet\" href=\"exact-overrides.css\" />"
        );
    }
    if inputs.has_data_js {
        putln!(deck_html, "  <script src=\"data.js\"></script>");
    }
    putln!(deck_html);

    let mut slide_files = Vec::new();
    let emit_slide_entry = |deck_html: &mut String,
                            slide_files: &mut Vec<(String, String)>,
                            num: usize,
                            html: String,
                            indent: usize| {
        let pad = "  ".repeat(indent);
        if inputs.opts.split_slides {
            let rel = format!("slides/slide-{num:02}.html");
            putln!(deck_html, "{pad}<include src=\"{rel}\" />");
            slide_files.push((rel, html));
        } else {
            for line in html.lines() {
                if line.is_empty() {
                    deck_html.push('\n');
                } else {
                    putln!(deck_html, "{pad}{line}");
                }
            }
            deck_html.push('\n');
        }
    };

    if inputs.sections.is_empty() {
        for (num, html) in inputs.slide_blocks {
            emit_slide_entry(&mut deck_html, &mut slide_files, num, html, 1);
        }
    } else {
        let mut active_sec: Option<usize> = None;
        for (idx, (num, html)) in inputs.slide_blocks.into_iter().enumerate() {
            let sec_idx = inputs
                .sections
                .iter()
                .position(|s| idx >= s.start_slide && idx < s.start_slide + s.slide_count);
            if sec_idx != active_sec {
                if active_sec.is_some() {
                    putln!(deck_html, "  </section>\n");
                }
                if let Some(si) = sec_idx {
                    putln!(
                        deck_html,
                        "  <section name=\"{}\">",
                        html_attr_escape(&inputs.sections[si].name)
                    );
                }
                active_sec = sec_idx;
            }
            let indent = if active_sec.is_some() { 2 } else { 1 };
            emit_slide_entry(&mut deck_html, &mut slide_files, num, html, indent);
        }
        if active_sec.is_some() {
            putln!(deck_html, "  </section>");
        }
    }

    putln!(deck_html, "</deck>");
    (deck_html, slide_files)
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

    if let Some(blocks) = &inf.slide.rich_notes
        && !blocks.is_empty()
    {
        let is_simple_plain = blocks.len() == 1
            && matches!(&blocks[0], NoteBlock::Paragraph(spans) if !has_span_formatting(spans));
        if is_simple_plain {
            if let Some(notes) = &inf.slide.notes {
                putln!(out, "  <notes>{}</notes>", html_text_escape(notes));
            }
        } else {
            putln!(out, "  <notes>");
            for block in blocks {
                match block {
                    NoteBlock::Paragraph(spans) => {
                        putln!(
                            out,
                            "    <p>{}</p>",
                            super::rich_text::format_rich_spans(spans)
                        );
                    }
                    NoteBlock::List { ordered, items } => {
                        let tag = if *ordered { "ol" } else { "ul" };
                        putln!(out, "    <{tag}>");
                        for item in items {
                            putln!(
                                out,
                                "      <li>{}</li>",
                                super::rich_text::format_rich_spans(item)
                            );
                        }
                        putln!(out, "    </{tag}>");
                    }
                }
            }
            putln!(out, "  </notes>");
        }
    } else if let Some(notes) = &inf.slide.notes {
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

fn has_span_formatting(spans: &[RichSpan]) -> bool {
    spans.iter().any(|s| {
        s.bold == Some(true)
            || s.italic == Some(true)
            || s.underline == Some(true)
            || s.strikethrough == Some(true)
            || s.code
            || s.highlight.is_some()
            || s.color.is_some()
            || s.href.is_some()
            || s.superscript
            || s.subscript
            || s.text == "\n"
    })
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
