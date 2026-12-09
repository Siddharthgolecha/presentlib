//! Fast (<5ms) exact-layout SVG renderer from `LayoutDeck` for `presentlib dev` and previews.

mod composites;
mod connector;
mod escape;
mod node;
mod paint;
mod renderer;
mod shapes;
mod text;

use std::path::PathBuf;

use cosmic_text::FontSystem;
use presentlib_ir::Theme;
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutSlide};
use presentlib_smartart::SmartArtStyleCtx;

use crate::renderer::render_slide;

/// Corner radius (pt) SmartArt shapes use when the node does not set one.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;

#[derive(Debug, Clone, Default)]
pub struct SvgOptions {
    /// Draw dashed layout bounding-box overlays and tag names for debugging.
    pub show_boxes: bool,
    /// Optional base directory for resolving relative image paths in SmartArt & images.
    pub base_dir: Option<PathBuf>,
}

/// Render every slide in a `LayoutDeck` into standalone SVG strings.
pub fn render_deck_svgs(deck: &LayoutDeck, opts: SvgOptions) -> Vec<String> {
    let mut font_system = FontSystem::new();
    render_deck_svgs_with_fonts(deck, &mut font_system, opts)
}

/// Like [`render_deck_svgs`], reusing an existing `cosmic_text::FontSystem` for sub-5ms rebuilds.
pub fn render_deck_svgs_with_fonts(
    deck: &LayoutDeck,
    font_system: &mut FontSystem,
    opts: SvgOptions,
) -> Vec<String> {
    let total = deck.slides.len();
    deck.slides
        .iter()
        .map(|slide| {
            let tpl = slide
                .layout
                .as_deref()
                .and_then(|name| deck.layouts.iter().find(|l| l.name == name));
            render_slide(slide, total, tpl, &deck.theme, font_system, &opts)
        })
        .collect()
}

/// Render a single `LayoutSlide` into an SVG string.
pub fn render_slide_svg(
    slide: &LayoutSlide,
    theme: &Theme,
    font_system: &mut FontSystem,
    opts: SvgOptions,
) -> String {
    render_slide(slide, slide.index + 1, None, theme, font_system, &opts)
}

/// SmartArt styling derived from a layout node's computed style.
pub(crate) fn smartart_style(ln: &LayoutNode) -> SmartArtStyleCtx {
    let style = &ln.style;
    let gap_pt = if style.column_gap > 0.0 {
        Some(style.column_gap)
    } else if style.row_gap > 0.0 {
        Some(style.row_gap)
    } else {
        None
    };
    SmartArtStyleCtx {
        font_family: style.font_family.clone(),
        font_size_pt: style.font_size,
        text_color: style.color,
        border_radius_pt: if style.border_radius > 0.0 {
            style.border_radius
        } else {
            SMARTART_DEFAULT_RADIUS_PT
        },
        gap_pt,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_layout::layout_deck;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;

    #[test]
    fn renders_svg_from_layout_deck() {
        let html = r#"
        <deck title="SVG Test">
          <slide padding="24pt">
            <h1>Hello SVG</h1>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        assert!(svgs[0].contains("<svg"));
        assert!(svgs[0].contains("Hello SVG"));
    }

    #[test]
    fn renders_rich_tspans_math_and_slide_fields() {
        let html = r##"
        <deck title="Rich SVG">
          <footer><p><slide-number /> / <slide-count /></p></footer>
          <slide padding="24pt">
            <p>Normal <b>Bold</b> <i>Italic</i> <span color="#FF0000">Red</span> <m>x^2</m></p>
            <math>\frac{a}{b}</math>
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        let svg = &svgs[0];
        assert!(svg.contains("<tspan"));
        assert!(svg.contains("font-weight=\"700\""));
        assert!(svg.contains("font-style=\"italic\""));
        assert!(svg.to_ascii_lowercase().contains("#ff0000"));
        assert!(svg.contains("1 / 1"));
    }
}
