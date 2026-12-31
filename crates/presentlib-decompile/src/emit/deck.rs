//! `deck.html` assembly and per-slide `<slide>` wrappers.

use std::fmt::Write;

use super::EmitCtx;
use super::css::{format_background, push_gap_decl, push_padding_decl};
use super::format::{html_attr_escape, html_text_escape};
use super::node::emit_node;
use crate::DecompileOptions;
use crate::layout_infer::InferredSlide;
use presentlib_ir::{CustomShow, DeckMetadata, NoteBlock, RichSpan, SlideSection, Transition};

pub(super) struct DeckHtmlInputs<'a> {
    pub title: Option<&'a str>,
    pub template: Option<&'a str>,
    pub metadata: &'a DeckMetadata,
    pub sections: &'a [SlideSection],
    pub custom_shows: &'a [CustomShow],
    pub kiosk_mode: bool,
    pub show_loop: bool,
    pub size_attr: String,
    pub has_overrides_css: bool,
    pub has_data_js: bool,
    pub slide_blocks: Vec<(usize, String)>,
    pub opts: &'a DecompileOptions,
}

/// Build `deck.html` plus, when `split_slides` is set, the per-slide `(rel_path, html)` files.
pub(super) fn build_deck_html(inputs: DeckHtmlInputs<'_>) -> (String, Vec<(String, String)>) {
    let mut deck_html = String::new();
    push_deck_head(&mut deck_html, &inputs);
    for show in inputs.custom_shows {
        let ids = show
            .slides
            .iter()
            .map(|&index| format!("{}", index + 1))
            .collect::<Vec<_>>()
            .join(",");
        putln!(
            deck_html,
            "  <custom-show name=\"{}\" slides=\"{}\" />",
            html_attr_escape(&show.name),
            html_attr_escape(&ids)
        );
    }
    if !inputs.custom_shows.is_empty() {
        putln!(deck_html);
    }

    let mut slides = SlideSink {
        deck_html,
        slide_files: Vec::new(),
        split_slides: inputs.opts.split_slides,
    };
    if inputs.sections.is_empty() {
        for (num, html) in inputs.slide_blocks {
            slides.push_slide(num, html, 1);
        }
    } else {
        slides.push_sectioned_slides(inputs.sections, inputs.slide_blocks);
    }

    putln!(slides.deck_html, "</deck>");
    (slides.deck_html, slides.slide_files)
}

/// Opening `<deck>` tag (with metadata attributes) and the stylesheet/script links.
fn push_deck_head(deck_html: &mut String, inputs: &DeckHtmlInputs<'_>) {
    putln!(deck_html, "<!doctype html>");
    put!(deck_html, "<deck");
    if let Some(t) = inputs.title {
        put!(deck_html, " title=\"{}\"", html_attr_escape(t));
    }
    if let Some(template) = inputs.template {
        put!(deck_html, r#" template="{}""#, html_attr_escape(template));
        // The template is the decompiled file itself, so its own values are not overrides.
        put!(deck_html, r#" template-fidelity="off""#);
    }
    let metadata = inputs.metadata;
    let attrs = [
        ("author", &metadata.author),
        ("subject", &metadata.subject),
        ("company", &metadata.company),
        ("description", &metadata.description),
        ("keywords", &metadata.keywords),
    ];
    for (name, value) in attrs {
        if let Some(v) = value {
            put!(deck_html, " {name}=\"{}\"", html_attr_escape(v));
        }
    }
    if let Some(number) = metadata.start_slide_number {
        put!(deck_html, " start-slide-number=\"{number}\"");
    }
    if inputs.kiosk_mode {
        deck_html.push_str(r#" kiosk="true""#);
    }
    if inputs.show_loop {
        deck_html.push_str(r#" show-loop="true""#);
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
}

/// Accumulates `deck.html` and, when slides are split, the per-slide files.
struct SlideSink {
    deck_html: String,
    slide_files: Vec<(String, String)>,
    split_slides: bool,
}

impl SlideSink {
    /// Add one slide, either inlined at `indent` levels or as an `<include>` of its own file.
    fn push_slide(&mut self, num: usize, html: String, indent: usize) {
        let pad = "  ".repeat(indent);
        if self.split_slides {
            let rel = format!("slides/slide-{num:02}.html");
            putln!(self.deck_html, "{pad}<include src=\"{rel}\" />");
            self.slide_files.push((rel, html));
        } else {
            for line in html.lines() {
                if line.is_empty() {
                    self.deck_html.push('\n');
                } else {
                    putln!(self.deck_html, "{pad}{line}");
                }
            }
            self.deck_html.push('\n');
        }
    }

    /// Add slides wrapped in `<section>` elements, opening/closing them as the section changes.
    fn push_sectioned_slides(
        &mut self,
        sections: &[SlideSection],
        slide_blocks: Vec<(usize, String)>,
    ) {
        let mut active_sec: Option<usize> = None;
        for (idx, (num, html)) in slide_blocks.into_iter().enumerate() {
            let sec_idx = sections
                .iter()
                .position(|s| idx >= s.start_slide && idx < s.start_slide + s.slide_count);
            if sec_idx != active_sec {
                self.switch_section(active_sec, sec_idx.map(|si| &sections[si]));
                active_sec = sec_idx;
            }
            let indent = if active_sec.is_some() { 2 } else { 1 };
            self.push_slide(num, html, indent);
        }
        if active_sec.is_some() {
            putln!(self.deck_html, "  </section>");
        }
    }

    /// Close the currently open section (if any) and open `next` (if any).
    fn switch_section(&mut self, active: Option<usize>, next: Option<&SlideSection>) {
        if active.is_some() {
            putln!(self.deck_html, "  </section>\n");
        }
        if let Some(section) = next {
            putln!(
                self.deck_html,
                "  <section name=\"{}\">",
                html_attr_escape(&section.name)
            );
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

    push_slide_open_tag(inf, &slide_cls, cx.preserve_template, out);
    push_notes(inf, out);

    if !cx.preserve_template {
        for child in &inf.background_children {
            emit_node(child, slide_num, 1, cx, out);
        }
    }
    for child in inf.flow_children.iter().chain(&inf.overlay_children) {
        emit_node(child, slide_num, 1, cx, out);
    }

    putln!(out, "</slide>");
}

fn push_slide_open_tag(
    inf: &InferredSlide,
    slide_cls: &str,
    preserve_template: bool,
    out: &mut String,
) {
    put!(out, "<slide class=\"{slide_cls}\"");
    if inf.slide.hidden {
        out.push_str(" hidden");
    }
    if let Some(name) = &inf.slide.name {
        put!(out, " name=\"{}\"", html_attr_escape(name));
    }
    if preserve_template {
        if let Some(layout) = inf.slide.source_layout.as_deref() {
            put!(out, r#" layout="{}""#, html_attr_escape(layout));
        }
        if !inf.slide.show_master_artwork {
            out.push_str(r#" show-master-artwork="false""#);
        }
    }
    let audio = &inf.slide.audio;
    if let Some(cue) = &audio.transition {
        put!(out, " transition-sound=\"{}\"", html_attr_escape(cue));
    }
    if let Some(track) = &audio.background {
        put!(out, " background-audio=\"{}\"", html_attr_escape(track));
        match audio.range {
            presentlib_ir::audio::MusicRange::Slides(count) if count != 1 => {
                put!(out, " background-audio-slides=\"{count}\"");
            }
            presentlib_ir::audio::MusicRange::End => {
                out.push_str(r#" background-audio-slides="end""#);
            }
            _ => {}
        }
        if audio.loop_playback {
            out.push_str(r#" background-audio-loop="true""#);
        }
    }
    if !inf.slide.advance.on_click {
        out.push_str(r#" advance-on-click="false""#);
    }
    if let Some(after_ms) = inf.slide.advance.after_ms {
        put!(out, " advance-after=\"{after_ms}ms\"");
    }
    if let Some(tr) = inf.slide.transition {
        put!(out, "{}", format_transition_attrs(tr));
    }
    putln!(out, ">");
}

/// Rich notes are emitted structurally unless they are a single unformatted paragraph,
/// in which case the plain-text notes are used.
fn push_notes(inf: &InferredSlide, out: &mut String) {
    match &inf.slide.rich_notes {
        Some(blocks) if !blocks.is_empty() => {
            if is_single_plain_paragraph(blocks) {
                push_plain_notes(inf.slide.notes.as_deref(), out);
            } else {
                push_rich_notes(blocks, out);
            }
        }
        _ => push_plain_notes(inf.slide.notes.as_deref(), out),
    }
}

fn is_single_plain_paragraph(blocks: &[NoteBlock]) -> bool {
    blocks.len() == 1
        && matches!(&blocks[0], NoteBlock::Paragraph(spans) if !has_span_formatting(spans))
}

fn push_plain_notes(notes: Option<&str>, out: &mut String) {
    if let Some(notes) = notes {
        putln!(out, "  <notes>{}</notes>", html_text_escape(notes));
    }
}

fn push_rich_notes(blocks: &[NoteBlock], out: &mut String) {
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
    let mut attrs = format!(" transition=\"{}\"", tr.kind.name());
    if let Some(speed) = tr.speed {
        put!(attrs, " transition-speed=\"{}\"", speed.name());
    } else {
        put!(attrs, " transition-duration=\"{}ms\"", tr.duration_ms);
    }
    if let Some(direction) = tr.direction {
        put!(attrs, " transition-dir=\"{}\"", direction.name());
    }
    if let Some(option) = tr.option {
        put!(attrs, " transition-option=\"{}\"", option.name());
    }
    attrs
}
