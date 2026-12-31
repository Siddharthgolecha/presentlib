//! Emits clean, re-compilable `presentlib` HTML (`deck.html`, optional `slides/slide-NN.html`),
//! deduplicated `styles.css` (with `:root` theme tokens), optional `exact-overrides.css`, and
//! optional `data.js`.
//!
//! Module map:
//! - [`styles`]: class deduplication and the generated stylesheets
//! - [`css`]: CSS declaration builders
//! - [`deck`]: `deck.html` and per-slide wrappers
//! - [`node`]: flow containers (`row`, `col`, `grid`, `box`)
//! - [`leaf`], [`table`], [`chart`], [`smartart`], [`rich_text`]: leaf elements
//! - [`format`]: escaping and small value formatters

/// Append formatted text to a `String`. Writing to an in-memory `String` cannot fail.
macro_rules! put {
    ($dst:expr, $($arg:tt)*) => {
        let _ = write!($dst, $($arg)*);
    };
}

/// Append formatted text with a newline to a `String`. Writing to an in-memory `String` cannot fail.
macro_rules! putln {
    ($dst:expr) => {
        $dst.push('\n');
    };
    ($dst:expr, $($arg:tt)*) => {
        let _ = writeln!($dst, $($arg)*);
    };
}

mod chart;
mod css;
mod deck;
pub(crate) mod format;
mod leaf;
mod node;
mod rich_text;
mod smartart;
mod styles;
mod table;

use crate::layout_infer::InferredSlide;
use crate::theme::PptxTheme;
use crate::{DecompileOptions, LayoutMode};

use presentlib_ir::{CustomShow, DeckMetadata, SlideSection};

use self::styles::StyleCollector;

pub struct EmittedFiles {
    pub deck_html: String,
    pub styles_css: String,
    pub exact_overrides_css: Option<String>,
    pub data_js: Option<String>,
    /// Optional per-slide files `(rel_path, html)` when `split_slides == true`.
    pub slide_files: Vec<(String, String)>,
}

/// Mutable state shared by every emit function while rendering a project.
struct EmitCtx<'a> {
    opts: &'a DecompileOptions,
    preserve_template: bool,
    sc: &'a mut StyleCollector,
    chart_js: &'a mut Vec<String>,
    connector_origin: (f32, f32),
}

impl EmitCtx<'_> {
    fn is_hybrid(&self) -> bool {
        self.opts.layout_mode == LayoutMode::HybridWithExactOverrides
    }

    /// Register `decls` as the layout rule of `el_cls` and add the class to `classes`.
    ///
    /// The class is also added (without a rule) in hybrid mode, where every element needs its
    /// class so `exact-overrides.css` can target it.
    fn tag_layout_class(&mut self, el_cls: &str, decls: &str, classes: &mut Vec<String>) {
        if !decls.is_empty() {
            self.sc.add_layout_rule(el_cls, decls);
            classes.push(el_cls.to_string());
        } else if self.is_hybrid() {
            classes.push(el_cls.to_string());
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ProjectEmitInputs<'a> {
    pub title: Option<&'a str>,
    pub template: Option<&'a str>,
    pub metadata: &'a DeckMetadata,
    pub sections: &'a [SlideSection],
    pub custom_shows: &'a [CustomShow],
    pub kiosk_mode: bool,
    pub show_loop: bool,
    pub slide_w: f32,
    pub slide_h: f32,
    pub theme: &'a PptxTheme,
    pub slides: &'a [InferredSlide],
    pub opts: &'a DecompileOptions,
}

pub fn emit_project(inputs: &ProjectEmitInputs<'_>) -> EmittedFiles {
    let mut sc = StyleCollector::new();
    let mut chart_js_entries: Vec<String> = Vec::new();
    let mut slide_blocks: Vec<(usize, String)> = Vec::new();

    for inf_slide in inputs.slides {
        let slide_num = inf_slide.slide.index + 1;
        let mut buf = String::new();
        let mut cx = EmitCtx {
            connector_origin: (0.0, 0.0),
            opts: inputs.opts,
            preserve_template: inputs.template.is_some(),
            sc: &mut sc,
            chart_js: &mut chart_js_entries,
        };
        deck::emit_slide(inf_slide, slide_num, &mut cx, &mut buf);
        slide_blocks.push((slide_num, buf));
    }

    let styles_css = sc.build_styles_css(inputs.theme);
    let exact_overrides_css = (inputs.opts.layout_mode == LayoutMode::HybridWithExactOverrides)
        .then(|| sc.build_exact_overrides_css());
    let data_js = (inputs.opts.extract_data_js && !chart_js_entries.is_empty())
        .then(|| chart::build_data_js(&chart_js_entries));

    let (deck_html, slide_files) = deck::build_deck_html(deck::DeckHtmlInputs {
        title: inputs.title,
        template: inputs.template,
        metadata: inputs.metadata,
        sections: inputs.sections,
        custom_shows: inputs.custom_shows,
        kiosk_mode: inputs.kiosk_mode,
        show_loop: inputs.show_loop,
        size_attr: format::format_slide_size(inputs.slide_w, inputs.slide_h),
        has_overrides_css: exact_overrides_css.is_some(),
        has_data_js: data_js.is_some(),
        slide_blocks,
        opts: inputs.opts,
    });

    EmittedFiles {
        deck_html,
        styles_css,
        exact_overrides_css,
        data_js,
        slide_files,
    }
}

#[cfg(test)]
pub(crate) fn rich_text_preview(spans: &[presentlib_ir::RichSpan]) -> String {
    rich_text::format_rich_spans(spans)
}
