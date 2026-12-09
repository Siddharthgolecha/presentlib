//! Per-slide SVG rendering state and slide assembly.

use cosmic_text::FontSystem;
use presentlib_ir::Theme;
use presentlib_layout::{LayoutNode, LayoutSlide, LayoutTemplate};

use crate::SvgOptions;
use crate::paint::svg_fill;

/// Slide position within the deck, used by slide-number and slide-count text fields.
#[derive(Clone, Copy)]
pub(crate) struct SlideCtx {
    pub slide_num: usize,
    pub slide_count: usize,
}

/// Mutable state threaded through the rendering of one slide.
pub(crate) struct SvgRenderer<'a> {
    pub(crate) sctx: SlideCtx,
    pub(crate) theme: &'a Theme,
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) opts: &'a SvgOptions,
    /// `<defs>` content (gradients, clip paths, markers).
    pub(crate) defs: String,
    /// Counter used to mint unique ids for entries in `defs`.
    pub(crate) def_counter: usize,
    /// Slide body markup.
    pub(crate) out: String,
}

impl<'a> SvgRenderer<'a> {
    fn new(
        sctx: SlideCtx,
        theme: &'a Theme,
        font_system: &'a mut FontSystem,
        opts: &'a SvgOptions,
    ) -> Self {
        Self {
            sctx,
            theme,
            font_system,
            opts,
            defs: String::new(),
            def_counter: 0,
            out: String::new(),
        }
    }

    fn emit_children(&mut self, children: &[LayoutNode]) {
        let mut ordered: Vec<&LayoutNode> = children.iter().collect();
        ordered.sort_by_key(|c| c.style.z_index);
        for child in ordered {
            self.emit_node(child);
        }
    }
}

pub(crate) fn render_slide(
    slide: &LayoutSlide,
    slide_count: usize,
    layout_tpl: Option<&LayoutTemplate>,
    theme: &Theme,
    font_system: &mut FontSystem,
    opts: &SvgOptions,
) -> String {
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count,
    };
    let mut r = SvgRenderer::new(sctx, theme, font_system, opts);

    // Slide background (layout template background first if slide has none, else slide background)
    let bg_opt = layout_tpl
        .and_then(|l| l.root.style.background.as_ref())
        .or(slide.root.style.background.as_ref());
    if let Some(bg) = bg_opt {
        let fill = svg_fill(bg, &mut r.defs, &mut r.def_counter);
        r.out.push_str(&format!(
            "  <rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
            slide.width_pt, slide.height_pt, fill
        ));
    }

    if let Some(tpl) = layout_tpl {
        r.emit_children(&tpl.root.children);
    }
    r.emit_children(&slide.root.children);

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n  <defs>\n{defs}  </defs>\n{body}</svg>\n",
        w = slide.width_pt,
        h = slide.height_pt,
        defs = r.defs,
        body = r.out
    )
}
