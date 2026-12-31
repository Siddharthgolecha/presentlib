//! Fast (<5ms) exact-layout SVG renderer from `LayoutDeck` for `presentlib dev` and previews.

mod codeblock;
mod connector;
mod embedded;
mod escape;
mod media;
mod node;
mod paint;
pub mod playback;
mod raster_fonts;
pub use raster_fonts::install_font_aliases;
mod renderer;
mod shapes;
mod table;
mod text;
mod widgets;
mod zoom;

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use cosmic_text::FontSystem;
use presentlib_ir::{AssetProvider, AssetSource, FontResolver, Theme};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutSlide, contains_zoom};
use presentlib_smartart::SmartArtStyleCtx;

use crate::renderer::{RenderSlideInputs, render_slide, render_slide_bounded};

/// Corner radius (pt) SmartArt shapes use when the node does not set one.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;
const SVG_BYTE_LIMIT: &str = "SVG output exceeds the preview byte limit";
/// Default cumulative preview budget for application entry points.
pub const DEFAULT_PREVIEW_BYTE_LIMIT: usize = 64 * 1024 * 1024;

/// A shared, owned [`AssetProvider`] for [`SvgOptions::assets`]. Cheap to clone.
#[derive(Clone)]
pub struct SharedAssets(pub Arc<dyn AssetProvider>);

impl SharedAssets {
    pub fn new(provider: impl AssetProvider + 'static) -> Self {
        Self(Arc::new(provider))
    }
}

impl fmt::Debug for SharedAssets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SharedAssets(..)")
    }
}

/// Options for rendering SVG.
///
/// To render a deck laid out with a font resolver, set the **same** resolver in
/// [`font_resolver`](Self::font_resolver) that was given to layout: every `font-family` then
/// becomes the stack `resolved family, requested family, generic`, and text is measured against
/// the resolved family.
#[derive(Debug, Clone, Default)]
pub struct SvgOptions {
    /// Draw dashed layout bounding-box overlays and tag names for debugging.
    pub show_boxes: bool,
    /// Hide objects whose first visibility effect is an entrance.
    pub initial_animation_state: bool,
    /// Optional base directory for resolving relative image paths in SmartArt & images.
    pub base_dir: Option<PathBuf>,
    /// Maps requested font families onto installed ones (see `presentlib-fonts`).
    /// The default SVG stack starts with the authored family.
    pub font_resolver: Option<Arc<dyn FontResolver>>,
    /// Where project images and reused-slide previews come from instead of `base_dir`. Images are
    /// inlined as `data:` URIs because a browser cannot open project paths.
    pub assets: Option<SharedAssets>,
}

impl SvgOptions {
    pub(crate) fn asset_source(&self) -> AssetSource<'_> {
        match &self.assets {
            Some(shared) => AssetSource::Provider(shared.0.as_ref()),
            None => AssetSource::Dir(self.base_dir.as_deref()),
        }
    }
}

/// Render every slide in a `LayoutDeck` into standalone SVG strings.
pub fn render_deck_svgs(deck: &LayoutDeck, opts: SvgOptions) -> Vec<String> {
    let mut font_system = new_font_system(deck);
    render_deck_svgs_with_fonts(deck, &mut font_system, opts)
}

/// Render SVG previews with a fresh font system and a cumulative byte ceiling.
pub fn render_deck_svgs_bounded(
    deck: &LayoutDeck,
    opts: SvgOptions,
    byte_limit: usize,
) -> Result<Vec<String>, &'static str> {
    render_deck_svgs_with_fonts_bounded(deck, &mut new_font_system(deck), opts, byte_limit)
}

/// Like [`render_deck_svgs`], reusing an existing `cosmic_text::FontSystem` for sub-5ms rebuilds.
///
/// Pass the same `FontSystem` that laid the deck out so the preview wraps and measures the same.
pub fn render_deck_svgs_with_fonts(
    deck: &LayoutDeck,
    font_system: &mut FontSystem,
    opts: SvgOptions,
) -> Vec<String> {
    render_deck_svgs_with_fonts_bounded(deck, font_system, opts, usize::MAX)
        .expect("unbounded deck SVG render")
}

/// Render slide previews within a cumulative SVG byte limit. Zoom thumbnails use the
/// same limit for their intermediate SVGs and for the resulting PNG collection.
pub fn render_deck_svgs_with_fonts_bounded(
    deck: &LayoutDeck,
    font_system: &mut FontSystem,
    opts: SvgOptions,
    byte_limit: usize,
) -> Result<Vec<String>, &'static str> {
    let needs_thumbnails = deck.slides.iter().any(|slide| contains_zoom(&slide.root))
        || deck
            .layouts
            .iter()
            .any(|layout| contains_zoom(&layout.root));
    let previews = needs_thumbnails
        .then(|| zoom::previews(deck, font_system, &opts, byte_limit))
        .transpose()?;
    render_slides(deck, font_system, &opts, previews.as_ref(), byte_limit)
}

/// Rasterized slide thumbnails for native Zoom objects in PPTX.
pub fn rasterize_zoom_previews(deck: &LayoutDeck, opts: &SvgOptions) -> Vec<Vec<u8>> {
    zoom::rasterize(deck, &mut new_font_system(deck), opts)
}

fn new_font_system(deck: &LayoutDeck) -> FontSystem {
    let mut fonts = presentlib_fonts::preview_font_system();
    for font in &deck.loaded_fonts {
        fonts.db_mut().load_font_data(font.bytes.clone());
    }
    fonts
}

/// Like [`rasterize_zoom_previews`], using the caller's `FontSystem` (and so its bundled fonts).
pub fn rasterize_zoom_previews_with_fonts(
    deck: &LayoutDeck,
    font_system: &mut FontSystem,
    opts: &SvgOptions,
) -> Vec<Vec<u8>> {
    zoom::rasterize(deck, font_system, opts)
}

/// Rasterize Zoom thumbnails within a byte ceiling for the SVG and PNG collections.
pub fn rasterize_zoom_previews_bounded(
    deck: &LayoutDeck,
    font_system: Option<&mut FontSystem>,
    opts: &SvgOptions,
    byte_limit: usize,
) -> Result<Vec<Vec<u8>>, &'static str> {
    match font_system {
        Some(font_system) => zoom::rasterize_bounded(deck, font_system, opts, byte_limit),
        None => zoom::rasterize_bounded(deck, &mut new_font_system(deck), opts, byte_limit),
    }
}

fn render_slides(
    deck: &LayoutDeck,
    font_system: &mut FontSystem,
    opts: &SvgOptions,
    zoom: Option<&zoom::ZoomPreviews<'_>>,
    mut byte_limit: usize,
) -> Result<Vec<String>, &'static str> {
    let total = deck.slides.len();
    deck.slides
        .iter()
        .map(|slide| {
            let tpl = slide
                .layout
                .as_deref()
                .and_then(|name| deck.layouts.iter().find(|l| l.name == name));
            let svg = render_slide_bounded(
                &RenderSlideInputs {
                    slide,
                    slide_count: total,
                    layout_tpl: tpl,
                    theme: slide.theme_or(&deck.theme),
                    loaded_fonts: &deck.loaded_fonts,
                    opts,
                    zoom,
                },
                font_system,
                byte_limit,
            )?;
            byte_limit -= svg.len();
            Ok(svg)
        })
        .collect()
}

/// An authored line of text that the preview renderer wrapped onto more than one line.
#[derive(Debug, Clone, PartialEq)]
pub struct TextWrap {
    /// 1-based slide number.
    pub slide: usize,
    pub node_id: Option<String>,
    pub span: Option<presentlib_ir::SourceSpan>,
    pub tag: String,
    pub is_title: bool,
    /// The inline equation and the text before its estimated break.
    pub inline_math: Option<InlineMathWrap>,
    /// The visual lines, trimmed, in order. Empty for an inline math report.
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InlineMathWrap {
    pub latex: String,
    pub before_break: String,
}

/// Find the text that wraps in the SVG previews, using the same shaping and fonts as
/// [`render_deck_svgs`]. Slide layouts and reused PowerPoint slides are skipped.
pub fn text_wraps(deck: &LayoutDeck, opts: &SvgOptions) -> Vec<TextWrap> {
    let mut font_system = new_font_system(deck);
    let total = deck.slides.len();
    deck.slides
        .iter()
        .flat_map(|slide| {
            renderer::collect_text_wraps(
                &RenderSlideInputs {
                    slide,
                    slide_count: total,
                    layout_tpl: None,
                    theme: slide.theme_or(&deck.theme),
                    loaded_fonts: &deck.loaded_fonts,
                    opts,
                    zoom: None,
                },
                &mut font_system,
            )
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
    render_slide(
        &RenderSlideInputs {
            slide,
            slide_count: slide.index + 1,
            layout_tpl: None,
            theme,
            loaded_fonts: &[],
            opts: &opts,
            zoom: None,
        },
        font_system,
    )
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
    use presentlib_ir::ConnectorRoute;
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
    fn balanced_heading_renders_separate_svg_lines_without_losing_text() {
        let html = r#"<deck><style>h1 { width:220pt; height:100pt; font-family:monospace;
            font-size:16pt; line-height:20pt; text-wrap:balance; }</style><slide>
            <h1>alpha bravo charlie delta echo foxtrot golf hotel</h1></slide></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svg = render_deck_svgs(&laid, SvgOptions::default()).remove(0);
        assert_eq!(svg.matches("<text ").count(), 3, "{svg}");
        for word in [
            "alpha", "bravo", "charlie", "delta", "echo", "foxtrot", "golf", "hotel",
        ] {
            assert!(svg.contains(word), "{word} missing from {svg}");
        }
    }

    #[test]
    fn text_indent_moves_only_the_first_wrapped_svg_line_and_keeps_text() {
        let render = |text_indent: &str| {
            let html = format!(
                "<deck><slide><p style=\"width: 100pt; text-indent: {text_indent};\">Accessible label stays complete as this ordinary paragraph wraps across several visual lines.</p></slide></deck>"
            );
            let deck = parse_deck_str(&html, None).unwrap();
            let laid = layout_deck(&style_deck(&deck));
            render_deck_svgs(&laid, SvgOptions::default()).remove(0)
        };
        let plain = render("0pt");
        let indented = render("14pt");
        let text_xs = |svg: &str| {
            svg.match_indices("<text x=\"")
                .map(|(index, marker)| {
                    let start = index + marker.len();
                    let end = svg[start..].find('"').expect("text x attribute end") + start;
                    svg[start..end].parse::<f32>().expect("numeric text x")
                })
                .collect::<Vec<_>>()
        };
        let plain_xs = text_xs(&plain);
        let indented_xs = text_xs(&indented);

        assert!(plain_xs.len() > 1, "expected wrapped SVG lines: {plain}");
        assert_eq!(indented_xs.len(), plain_xs.len());
        assert!((indented_xs[0] - plain_xs[0] - 14.0).abs() < 0.02);
        for (plain_x, indented_x) in plain_xs.iter().skip(1).zip(&indented_xs[1..]) {
            assert!((indented_x - plain_x).abs() < 0.02);
        }
        for word in ["Accessible", "label", "stays", "complete"] {
            assert!(plain.contains(word));
            assert!(indented.contains(word));
        }
    }

    #[test]
    fn preview_budget_applies_to_the_complete_deck() {
        let html = "<deck><slide><p>Agenda</p></slide><slide><p>Schedule</p></slide></deck>";
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let mut fonts = new_font_system(&laid);
        let opts = SvgOptions::default();
        let expected = render_deck_svgs_with_fonts(&laid, &mut fonts, opts.clone());
        let total = expected.iter().map(String::len).sum::<usize>();
        assert_eq!(
            render_deck_svgs_with_fonts_bounded(&laid, &mut fonts, opts.clone(), total).unwrap(),
            expected,
        );
        assert_eq!(
            render_deck_svgs_with_fonts_bounded(&laid, &mut fonts, opts, total - 1),
            Err(SVG_BYTE_LIMIT),
        );
    }

    #[test]
    fn table_previews_wrap_text_within_weighted_columns() {
        let deck = parse_deck_str(
            r#"<deck><slide><table width="350pt" col-widths="1,1,3">
              <tr><td>Item A</td><td>Chart</td><td>From the early decades onwards, this long description needs several lines in the weighted column.</td></tr>
            </table></slide></deck>"#,
            None,
        ).unwrap();
        let layout = layout_deck(&style_deck(&deck));
        let pages = render_deck_svgs(&layout, SvgOptions::default());
        let svg = &pages[0];
        for (start, end) in [("0.00", "70.00"), ("70.00", "140.00"), ("140.00", "350.00")] {
            assert!(svg.lines().any(|line| {
                line.contains("data-side=\"bottom\"")
                    && line.contains(&format!("x1=\"{start}\""))
                    && line.contains(&format!("x2=\"{end}\""))
            }));
        }
        assert!(svg.matches(r#"<text x="146.00""#).count() >= 2);
    }

    #[test]
    fn renders_table_overlays_with_build_time_conditional_cell() {
        let html = r##"<deck><script>export const useGood = true;</script><slide><table col-widths="auto"><tr>
          <td colspan="2" p-if="true" bg="{{ useGood ? '#ffeecc' : '#000000' }}">Conditional
            <data-bar value="0.7" color="#0f62fe" track="#eeeeee"/>
            <sparkline values="1,4,2,5" color="#ff0000"/>
            <box><shape kind="ellipse" color="#00aa00"/></box>
          </td><td p-if="false" bg="#000000">Not shown</td>
        </tr></table></slide></deck>"##;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        let svg = &svgs[0];
        assert!(svg.contains("data-overlay=\"data-bar\""));
        assert!(svg.contains("data-overlay=\"data-bar-track\""));
        assert!(svg.contains("data-overlay=\"sparkline\""));
        assert!(svg.contains("<ellipse cx="));
        assert!(svg.contains("Conditional"));
        assert!(!svg.contains("Not shown"));
        assert!(svg.to_ascii_lowercase().contains("#ffeecc"));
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

    #[test]
    fn renders_codeblock_inline_tags_and_links() {
        let html = r##"
        <deck title="Code SVG">
          <slide padding="24pt" gap="12pt">
            <p><s>old</s> <mark>key</mark> <code>x</code> <a href="#slide-1">top</a></p>
            <codeblock lang="rust" title="app.rs" line-numbers highlight="1">
              fn hi() { let n = 1; }
            </codeblock>
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        let svg = &svgs[0];
        assert!(svg.contains("line-through"));
        assert!(svg.contains("<a href=\"#slide-1\">"));
        assert!(svg.contains("app.rs"));
        assert!(svg.contains("xml:space=\"preserve\""));
    }

    #[test]
    fn renders_z_index_borders_and_typography_in_svg() {
        let html = r#"
        <deck title="CSS Polish SVG">
          <style>
            .front { position: relative; z-index: 5; }
            .back { position: relative; z-index: 1; }
            .callout { border-left: 4pt solid #0F62FE; }
            .dashed { border: 1.5pt dashed #333333; }
            .kicker { text-transform: uppercase; letter-spacing: 1.5pt; }
          </style>
          <slide padding="24pt" gap="12pt">
            <p class="front">FrontText</p>
            <p class="back">BackText</p>
            <box class="callout"><p class="kicker">notice</p></box>
            <box class="dashed"><p>Dash</p></box>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        let svg = &svgs[0];
        assert!(svg.find("BackText").unwrap() < svg.find("FrontText").unwrap());
        assert!(svg.contains("<line "));
        assert!(svg.contains("stroke-dasharray=\"6 4\""));
        assert!(svg.contains("NOTICE"));
        assert!(svg.contains("letter-spacing=\"1.50\""));
    }

    #[test]
    fn nested_z_index_contexts_are_atomic_in_svg_paint_order() {
        let html = r#"
        <deck><slide>
          <box id="outer-low" group style="position:absolute;left:40pt;top:40pt;width:240pt;height:120pt;z-index:2">
            <box id="inner-high" style="position:absolute;left:20pt;top:20pt;width:100pt;height:40pt;z-index:99"><p>InnerHigh</p></box>
          </box>
          <box id="outer-mid" style="position:absolute;left:40pt;top:40pt;width:240pt;height:120pt;z-index:3"><p>OuterMid</p></box>
        </slide></deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        let svg = &svgs[0];
        assert!(svg.find("InnerHigh").unwrap() < svg.find("OuterMid").unwrap());
        assert!(svg.contains("data-stack-context=\"true\""));
        assert!(svg.contains("data-group=\"true\""));
    }

    #[test]
    fn z_index_orders_static_flex_items_in_svg() {
        let html = r#"
        <deck><slide><row>
          <box id="front" style="z-index:5"><p>FlexFront</p></box>
          <box id="back" style="z-index:1"><p>FlexBack</p></box>
        </row></slide></deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        let svg = &svgs[0];
        assert!(svg.find("FlexBack").unwrap() < svg.find("FlexFront").unwrap());
        assert!(svg.contains("data-stack-context=\"true\""));
    }

    #[test]
    fn translated_containers_are_atomic_stacking_contexts_in_svg() {
        let html = r#"
        <deck><slide><box style="display:block">
          <box id="translated" style="transform:translate(5pt,0pt)"><p>Translated</p></box>
          <p>Flow</p>
        </box></slide></deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        let svg = &svgs[0];
        assert!(svg.find("Flow").unwrap() < svg.find("Translated").unwrap());
        assert!(svg.contains("data-stack-context=\"true\""));
    }

    #[test]
    fn uniform_explicit_group_scaling_is_rendered_in_svg() {
        let html = r#"
        <deck><slide>
          <box id="scaled" group width="200pt" height="100pt"
               style="transform:scale(1.5);transform-origin:0 0">
            <p>Editable text</p>
            <shape kind="rect" width="20pt" height="20pt"/>
            <connector x1="0pt" y1="0pt" x2="40pt" y2="20pt" arrow="none"/>
          </box>
        </slide></deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svg = &render_deck_svgs(&laid, SvgOptions::default())[0];
        assert!(svg.contains("scale(1.500000)"), "{svg}");
        assert!(svg.contains("Editable text"));
        assert!(svg.contains("<rect"));
        assert!(svg.contains("<path d=\""));
    }

    fn set_route(node: &mut LayoutNode, route: Option<&ConnectorRoute>) {
        if matches!(node.node.kind, presentlib_ir::NodeKind::Connector { .. }) {
            node.connector_route = route.cloned();
        }
        for child in &mut node.children {
            set_route(child, route);
        }
    }

    #[test]
    fn renders_routed_connector_as_polyline_with_label_at_anchor() {
        let html = r#"
        <deck title="Route">
          <slide padding="24pt">
            <connector x1="50pt" y1="100pt" x2="250pt" y2="200pt" arrow="end" label="yes" />
          </slide>
        </deck>
        "#;
        let mut laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
        let route = ConnectorRoute {
            points: vec![
                (50.0, 100.0),
                (150.0, 100.0),
                (150.0, 200.0),
                (250.0, 200.0),
            ],
            label_at: Some((150.0, 150.0)),
        };
        set_route(&mut laid.slides[0].root, Some(&route));
        let svg = &render_deck_svgs(&laid, SvgOptions::default())[0];
        assert!(
            svg.contains("d=\"M 50.00 100.00 L 150.00 100.00 L 150.00 200.00 L 250.00 200.00\"")
        );
        assert!(svg.contains("marker-end"));
        assert!(svg.contains("<text x=\"150.00\""));
        assert!(svg.contains("<rect x=\"135.25\" y=\"142.00\""));
        // Without a route the existing straight-line renderer is used.
        set_route(&mut laid.slides[0].root, None);
        let svg = &render_deck_svgs(&laid, SvgOptions::default())[0];
        assert!(svg.contains("d=\"M 50.00 100.00 L 250.00 200.00\""));
    }

    #[test]
    fn polygon_mask_clips_a_cropped_image_in_svg() {
        let html = r#"<deck><slide><img src="assets/sample.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-polygon="200,100 100,0 200,50 100,100 0,50"/></slide></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        assert_eq!(
            laid.slides[0].root.children[0].image_src_rect,
            Some([0.05, 0.23, 0.07, 0.12])
        );
        let svg = &render_deck_svgs(
            &laid,
            SvgOptions {
                base_dir: Some(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../crates/presentlib-cli/tests/fixtures/features"),
                ),
                ..SvgOptions::default()
            },
        )[0];
        assert!(
            svg.contains("M 150 60 L 250 110 L 150 160 L 50 110 Z"),
            "{svg}"
        );
        assert!(svg.contains("clip-path=\"url(#img-clip-"), "{svg}");
        // Cropping scales the image beyond its original 200 x 100 point frame.
        assert!(svg.contains("width=\"307.69\""), "{svg}");
    }

    #[test]
    fn cubic_picture_mask_keeps_crop_and_bezier_boundary_in_svg() {
        let html = r#"<deck><slide><img src="assets/sample.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 0,0 L 200,0 C 200,25 175,50 150,50 L 0,100 Z"/></slide></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        assert_eq!(
            laid.slides[0].root.children[0].image_src_rect,
            Some([0.05, 0.23, 0.07, 0.12])
        );
        let svg = &render_deck_svgs(
            &laid,
            SvgOptions {
                base_dir: Some(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../crates/presentlib-cli/tests/fixtures/features"),
                ),
                ..SvgOptions::default()
            },
        )[0];
        assert!(svg.contains("C 250 85 225 110 200 110"), "{svg}");
        assert!(
            svg.contains("fill-rule=\"evenodd\" clip-rule=\"evenodd\""),
            "{svg}"
        );
        assert!(svg.contains("width=\"307.69\""), "{svg}");
    }

    #[test]
    fn numeric_elliptical_picture_arcs_keep_clockwise_sweep_and_crop_in_svg() {
        let html = r#"<deck><slide><img src="assets/sample.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 100,0 A 100,50,0,5400000 L 0,50 L 0,0 Z"/><img src="assets/sample.png" x="300pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 200,50 A 100,50,0,-5400000 L 100,0 L 100,100 Z"/></slide></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        assert_eq!(
            laid.slides[0].root.children[0].image_src_rect,
            Some([0.05, 0.23, 0.07, 0.12])
        );
        let svg = &render_deck_svgs(
            &laid,
            SvgOptions {
                base_dir: Some(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../crates/presentlib-cli/tests/fixtures/features"),
                ),
                ..SvgOptions::default()
            },
        )[0];
        assert!(svg.contains("M 150 60 A 100 50 0 0 1 50 110"), "{svg}");
        assert!(svg.contains("M 500 110 A 100 50 0 0 0 400 60"), "{svg}");
        assert!(svg.contains("width=\"307.69\""), "{svg}");
        assert!(svg.contains("clip-path=\"url(#img-clip-"), "{svg}");
    }

    #[test]
    fn compound_picture_mask_uses_even_odd_hole_and_keeps_crop_in_svg() {
        let html = r#"<deck><slide><img src="assets/sample.png" x="50pt" y="60pt" width="200pt" height="100pt" fit="stretch" crop="0.05 0.23 0.07 0.12" mask-path="200,100|M 0,0 L 200,0 L 200,100 L 0,100 Z|M 50,25 L 150,25 L 150,75 L 50,75 Z"/></slide></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        assert_eq!(
            laid.slides[0].root.children[0].image_src_rect,
            Some([0.05, 0.23, 0.07, 0.12])
        );
        let svg = &render_deck_svgs(
            &laid,
            SvgOptions {
                base_dir: Some(
                    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                        .join("../../crates/presentlib-cli/tests/fixtures/features"),
                ),
                ..SvgOptions::default()
            },
        )[0];
        assert!(
            svg.contains("M 50 60 L 250 60 L 250 160 L 50 160 Z"),
            "{svg}"
        );
        assert!(
            svg.contains("M 100 85 L 200 85 L 200 135 L 100 135 Z"),
            "{svg}"
        );
        assert!(
            svg.contains("fill-rule=\"evenodd\" clip-rule=\"evenodd\""),
            "{svg}"
        );
        assert!(svg.contains("width=\"307.69\""), "{svg}");
    }

    #[test]
    fn renders_svg_icons_radial_gradients_clipped_images_and_media() {
        let html = r##"
        <deck title="Visuals SVG">
          <style>
            .rad { background: radial-gradient(circle at 30% 40%, #ff0000 0%, #00ff00 50%, #0000ff 100%); }
            .rnd { border-radius: 12pt; }
          </style>
          <slide padding="24pt" gap="12pt">
            <box class="rad" width="100pt" height="60pt"><p>Grad</p></box>
            <img class="rnd" src="assets/sample.png" width="80pt" height="60pt" />
            <svg width="40pt" height="40pt" viewBox="0 0 24 24"><circle cx="12" cy="12" r="8" fill="#0F62FE"/></svg>
            <icon name="rocket" color="primary" width="24pt" height="24pt" />
            <video src="clip.mp4" width="160pt" height="90pt" />
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(
            &laid,
            SvgOptions {
                base_dir: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples")),
                ..SvgOptions::default()
            },
        );
        let svg = &svgs[0];
        assert!(svg.contains("<radialGradient"));
        assert!(svg.contains("<clipPath"));
        assert!(svg.contains("href=\"data:image/svg+xml;base64,"));
        assert!(svg.contains("clip.mp4"));
    }

    #[test]
    fn renders_slide_content_inside_layout_slot() {
        let html = r##"
        <deck>
          <style> slide { padding: 20pt; } </style>
          <layout name="divider">
            <box height="200pt" bg="#0F62FE"><slot /></box>
          </layout>
          <slide layout="divider" no-header no-footer><h1>Inside</h1></slide>
        </deck>
        "##;
        let laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
        assert!(laid.diagnostics.is_empty(), "{:?}", laid.diagnostics);
        let svg = &render_deck_svgs(&laid, SvgOptions::default())[0];
        // The band is drawn before the slide text, and the text sits inside the 200pt band.
        let band = svg
            .find("#0f62fe")
            .or_else(|| svg.find("#0F62FE"))
            .expect("band");
        let text = svg.find("Inside").expect("slide text");
        assert!(band < text);
        let text_tag = &svg[svg[..text].rfind("<text ").expect("text tag")..text];
        let text_y: f32 = text_tag
            .split(" y=\"")
            .nth(1)
            .and_then(|s| s.split('"').next())
            .and_then(|s| s.parse().ok())
            .expect("text y");
        assert!(text_y > 20.0 && text_y < 200.0, "text y = {text_y}");
    }

    #[test]
    fn renders_mermaid_diagram_svg() {
        let html = r#"
        <deck title="Diagram SVG">
          <slide padding="24pt">
            <diagram height="220pt">
              flowchart TD
                A[Start] --> B{Check}
                B -->|Yes| C[Ship]
            </diagram>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        let svgs = render_deck_svgs(&laid, SvgOptions::default());
        assert!(svgs[0].contains("Start"));
        assert!(svgs[0].contains("Check"));
        assert!(svgs[0].contains("Yes"));
    }
}
