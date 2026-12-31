//! Taffy Flexbox/Grid layout engine + cosmic-text measurement + strict overflow linter.

use presentlib_ir::SlideAdvance;

pub mod animation;
mod audio;
mod connectors;
mod container_queries;
pub use container_queries::{
    resolve_deck_layout, resolve_deck_layout_observed, resolve_deck_layout_with,
};
mod corners;
pub use corners::{RoundedPathStep, rounded_path};
mod zoom;
pub use zoom::{contains_zoom, zoom_tiles};
mod diagnostics;
pub mod diagram;
mod extract;
mod font_fallback;
mod fonts;
mod image;
mod layout_tree;
mod measure;
mod pass;
pub mod slide_links;
mod table_geometry;
pub mod table_overlays;
mod taffy_style;
pub mod template_fidelity;
mod text;
mod transform;
pub use measure::DEFAULT_TABLE_CELL_PADDING;
pub use measure::table_cell_font_size;
pub use table_geometry::{
    TableCaption, fit_table_row_heights, mirror_table_cells, resolve_table_cell_frames,
    table_cell_rectangles, table_cell_rectangles_with_heights,
};
pub use text::{
    VisualLineBox, empty_line_box, nested_list_font_size, paragraph_line_spacing, rich_span_attrs,
    shape_with_atomic_math, shape_with_tracking, shaped_line_box, text_wrap_width,
    tracked_line_width,
};

use std::path::Path;
use std::sync::Arc;

use cosmic_text::FontSystem;
pub use image::{
    fit_background_image, image_dimensions, image_dimensions_from_bytes, uncropped_image_rect,
};
use presentlib_ir::{
    AssetProvider, AssetSource, ConnectorRoute, CustomShow, DeckMetadata, Diagnostic, FontResolver,
    Node, NoteBlock, RichSpan, SlideSection, TemplatePackage, Theme, Transition, Weight,
};
use presentlib_style::{ComputedStyle, StyledDeck};
use serde::{Deserialize, Serialize};

pub use connectors::native_connection_site;
use pass::layout_with_fonts;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaceholderMatch {
    pub ph_type: Option<String>,
    pub ph_idx: Option<String>,
    /// The frame the layout gives the placeholder. A node laid out in this frame inherits it
    /// instead of writing its own `<a:xfrm>`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_rect: Option<Rect>,
    /// Text style the placeholder inherits from the layout. Properties equal to it are left
    /// out of the slide XML so PowerPoint applies the layout's own values.
    #[serde(
        default,
        skip_serializing_if = "presentlib_ir::TemplateTextStyle::is_empty"
    )]
    pub text: presentlib_ir::TemplateTextStyle,
    /// Text styles of paragraph levels 2–9, for nested list items.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<presentlib_ir::TemplateTextStyle>,
}

impl PlaceholderMatch {
    /// Whether this placeholder is declared on an HTML `<layout>` (`placeholder=` there), not
    /// bound to one of a template's layouts. A declared placeholder has no layout frame to inherit.
    pub fn is_declared(&self) -> bool {
        self.layout_rect.is_none()
    }

    /// Whether `rect` is the layout's frame for this placeholder, to within a point.
    pub fn inherits_frame(&self, rect: Rect) -> bool {
        const TOLERANCE_PT: f32 = 1.0;
        self.layout_rect.is_some_and(|frame| {
            (frame.x - rect.x).abs() <= TOLERANCE_PT
                && (frame.y - rect.y).abs() <= TOLERANCE_PT
                && (frame.width - rect.width).abs() <= TOLERANCE_PT
                && (frame.height - rect.height).abs() <= TOLERANCE_PT
        })
    }
}

#[derive(Debug, Clone)]
pub struct LoadedFont {
    pub family: String,
    pub weight: Weight,
    pub italic: bool,
    pub embed: bool,
    pub ext: String,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct TextUsage {
    pub width: f32,
    pub height: f32,
    pub lines: usize,
    /// Largest visible font size on each title line.
    pub line_sizes: Vec<f32>,
}

/// An editable group transform with the translation needed to keep its CSS transform origin.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct GroupRotation {
    pub degrees: f32,
    pub offset: (f32, f32),
    #[serde(default = "unit_scale", skip_serializing_if = "is_unit_scale")]
    pub scale: f32,
}

fn unit_scale() -> f32 {
    1.0
}

fn is_unit_scale(scale: &f32) -> bool {
    (*scale - 1.0).abs() < f32::EPSILON
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutNode {
    pub rect: Rect,
    pub node: Node,
    pub style: ComputedStyle,
    pub effective_font_size: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_rotation: Option<GroupRotation>,
    #[serde(default)]
    pub z_index_context: bool,
    #[serde(default)]
    pub transform_context: bool,
    /// Fractional content width used when shaping text before pixel rounding.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_content_width: Option<f32>,
    /// Shaped text dimensions and line count, used by template diagnostics.
    #[serde(skip)]
    pub text_usage: Option<TextUsage>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visible_text: Option<Vec<Vec<RichSpan>>>,
    /// Intrinsic native-table row heights in points, before fitting the table frame.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub table_row_heights_pt: Vec<f32>,
    /// Resolved `[top, right, bottom, left]` crop fractions (`0.0..1.0`) for `NodeKind::Image`.
    #[serde(default)]
    pub image_src_rect: Option<[f32; 4]>,
    /// The visible picture rectangle when CSS object fitting or positioning is applied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_content_rect: Option<Rect>,
    /// Resolved `(x1, y1, x2, y2)` endpoints in points for `NodeKind::Connector`.
    #[serde(default)]
    pub connector_points: Option<(f32, f32, f32, f32)>,
    /// Explicit multi-point path for `NodeKind::Connector`, absolute in points.
    #[serde(default)]
    pub connector_route: Option<ConnectorRoute>,
    #[serde(default)]
    pub placeholder_match: Option<PlaceholderMatch>,
    pub children: Vec<LayoutNode>,
}

impl LayoutNode {
    pub fn is_stacking_context(&self) -> bool {
        self.has_z_index_context()
            || self.transform_context
            || self.node.grouped
            || self.group_rotation.is_some()
    }

    pub fn has_z_index_context(&self) -> bool {
        self.z_index_context
            || (self.style.z_index_declared
                && self.style.position_declared
                && self.style.position != presentlib_style::Position::Static)
    }

    pub fn paint_order(children: &[LayoutNode]) -> Vec<&LayoutNode> {
        let mut ordered: Vec<_> = children.iter().collect();
        ordered.sort_by_key(|child| {
            if child.has_z_index_context() && child.style.z_index < 0 {
                (0_u8, child.style.z_index)
            } else if child.has_z_index_context() && child.style.z_index > 0 {
                (3, child.style.z_index)
            } else if child.transform_context
                || (child.style.position_declared
                    && child.style.position != presentlib_style::Position::Static)
            {
                (2, 0)
            } else {
                (1, 0)
            }
        });
        ordered
    }

    /// The positioned picture frame, or the node box when image fitting did not resolve one.
    pub fn picture_frame(&self) -> Rect {
        self.image_content_rect.unwrap_or(self.rect)
    }

    /// The editable picture mask, if present and valid.
    pub fn picture_mask(&self) -> Option<presentlib_ir::picture_mask::PictureMask> {
        self.node
            .attrs
            .get("mask-path")
            .and_then(|value| presentlib_ir::picture_mask::PictureMask::parse_path(value))
            .or_else(|| {
                self.node
                    .attrs
                    .get("mask-polygon")
                    .and_then(|value| presentlib_ir::picture_mask::PictureMask::parse(value))
            })
    }

    /// A childless node with no image crop, connector geometry or placeholder binding.
    pub fn leaf(rect: Rect, node: Node, style: ComputedStyle, effective_font_size: f32) -> Self {
        Self {
            rect,
            node,
            style,
            effective_font_size,
            group_rotation: None,
            z_index_context: false,
            transform_context: false,
            text_content_width: None,
            text_usage: None,
            visible_text: None,
            table_row_heights_pt: Vec::new(),
            image_src_rect: None,
            image_content_rect: None,
            connector_points: None,
            connector_route: None,
            placeholder_match: None,
            children: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutTemplate {
    pub name: String,
    /// `<layout type="...">`, the PowerPoint layout type; `None` writes `cust`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_type: Option<String>,
    /// `<layout master="...">`, the base master for `presentlib template build`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
    pub root: LayoutNode,
    /// Rectangle of the layout's first `<slot />`, where slide content is laid out.
    #[serde(default)]
    pub slot: Option<Rect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutSlide {
    pub index: usize,
    /// Number shown by slide-number fields. Physical `index` remains zero-based for links.
    #[serde(default = "default_slide_number")]
    pub slide_number: usize,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub transition: Option<Transition>,
    #[serde(default, skip_serializing_if = "SlideAdvance::is_default")]
    pub advance: SlideAdvance,
    #[serde(default, skip_serializing_if = "animation::Timeline::is_empty")]
    pub animations: animation::Timeline,
    #[serde(default)]
    pub layout: Option<String>,
    /// The slide's own theme when its template layout's master differs from the deck's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub theme: Option<Theme>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub root: LayoutNode,
}

fn default_slide_number() -> usize {
    1
}

impl LayoutSlide {
    /// The theme the slide resolves colours and fonts with.
    pub fn theme_or<'a>(&'a self, deck_theme: &'a Theme) -> &'a Theme {
        self.theme.as_ref().unwrap_or(deck_theme)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutDeck {
    pub title: Option<String>,
    #[serde(default)]
    pub metadata: DeckMetadata,
    #[serde(default)]
    pub sections: Vec<SlideSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_shows: Vec<CustomShow>,
    pub kiosk_mode: bool,
    pub show_loop: bool,
    #[serde(skip)]
    pub loaded_fonts: Vec<LoadedFont>,
    #[serde(skip)]
    pub template_pkg: Option<Arc<TemplatePackage>>,
    /// `<deck theme="...">` replaced the template's theme.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub theme_overrides_template: bool,
    /// `<deck template-fidelity="off">`: the strict template conformance checks are skipped.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_template_fidelity: bool,
    pub theme: Theme,
    pub width_pt: f32,
    pub height_pt: f32,
    #[serde(default)]
    pub layouts: Vec<LayoutTemplate>,
    pub slides: Vec<LayoutSlide>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Optional inputs for [`layout_deck_with`].
///
/// With every field `None` the behaviour is exactly the historical one: system fonts, assets read
/// from the filesystem relative to the current directory.
#[derive(Default)]
pub struct LayoutOptions<'a> {
    /// Directory used to resolve relative image paths when reading intrinsic image dimensions.
    pub base_dir: Option<&'a Path>,
    /// Reuse an existing font database (e.g. for sub-5ms incremental rebuilds); a fresh one is
    /// created when `None`.
    pub font_system: Option<&'a mut FontSystem>,
    /// Where images, `@font-face` files and file-based diagrams come from. When set it replaces
    /// `base_dir`, so a compiler without a filesystem (the browser build) can lay out a project
    /// held in memory.
    pub assets: Option<&'a dyn AssetProvider>,
    /// Maps requested font families onto installed ones before shaping (see
    /// `presentlib-fonts`). When set, a `missing-font` warning is emitted for each substituted
    /// family. Build it from the same [`FontSystem`] passed as `font_system`, and pass the same
    /// resolver to the SVG renderer so both use identical families.
    pub font_resolver: Option<&'a dyn FontResolver>,
    /// Target density for responsive image candidates. Defaults to 1× when `None` or invalid.
    pub image_density: Option<f32>,
}

/// Resolve exact `(x, y, width, height)` in points for every node in the deck, and emit layout diagnostics.
pub fn layout_deck(styled: &StyledDeck) -> LayoutDeck {
    layout_deck_with(styled, LayoutOptions::default())
}

/// Like [`layout_deck`], configured through [`LayoutOptions`].
pub fn layout_deck_with(styled: &StyledDeck, options: LayoutOptions<'_>) -> LayoutDeck {
    layout_deck_with_diagram_provider(styled, options, None)
}

/// Lay out a deck with an optional host resolver for external diagrams.
pub fn layout_deck_with_diagram_provider(
    styled: &StyledDeck,
    options: LayoutOptions<'_>,
    diagram_provider: Option<&dyn diagram::DiagramProvider>,
) -> LayoutDeck {
    let LayoutOptions {
        base_dir,
        font_system,
        assets,
        font_resolver,
        image_density,
    } = options;
    let assets = AssetSource::new(base_dir, assets);
    let image_density = image_density
        .filter(|density| density.is_finite() && *density > 0.0)
        .unwrap_or(1.0);
    match font_system {
        Some(font_system) => layout_with_fonts(
            styled,
            font_system,
            assets,
            image_density,
            font_resolver,
            diagram_provider,
        ),
        None => layout_with_fonts(
            styled,
            &mut presentlib_fonts::preview_font_system(),
            assets,
            image_density,
            font_resolver,
            diagram_provider,
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::connectors::resolve_connectors;
    use crate::diagnostics::SlideDiagnostics;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;

    #[test]
    fn lays_out_row_with_spacer_inside_slide_bounds() {
        let html = r#"
        <deck title="Layout Test">
          <slide padding="24pt" gap="12pt">
            <row align="center">
              <h1>Title</h1>
              <spacer />
              <p>Right</p>
            </row>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(
            laid.diagnostics.is_empty(),
            "diagnostics: {:?}",
            laid.diagnostics
        );
        let row = &laid.slides[0].root.children[0];
        assert!((row.rect.x - 24.0).abs() < 0.5);
        assert!((row.rect.width - (960.0 - 48.0)).abs() < 0.5);
        let right_text = &row.children[2];
        assert!(right_text.rect.x > 800.0);
    }

    #[test]
    fn detects_vertical_text_overflow() {
        let html = r#"
        <deck>
          <slide padding="24pt">
            <p width="120pt" height="14pt">This is a very long paragraph that will definitely wrap onto multiple lines and overflow a 14pt box.</p>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(!laid.diagnostics.is_empty());
        assert!(laid.diagnostics[0].message.contains("overflows"));
    }

    #[test]
    fn warns_on_unknown_latex_command() {
        let html = r#"
        <deck>
          <slide padding="24pt">
            <math>\fooBarBaz x</math>
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert!(
            laid.diagnostics
                .iter()
                .any(|d| d.message.contains("fooBarBaz"))
        );
    }

    #[test]
    fn resolves_connector_endpoints_and_warns_on_missing_id() {
        let html = r##"
        <deck>
          <slide padding="24pt">
            <row gap="40pt">
              <box id="src" width="80pt" height="40pt"><p>A</p></box>
              <box id="dst" width="80pt" height="40pt"><p>B</p></box>
            </row>
            <connector from="#src" to="#dst" routing="elbow" arrow="end" />
            <connector from="#src" to="#missing" />
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);
        assert_eq!(laid.diagnostics.len(), 1);
        assert!(laid.diagnostics[0].message.contains("missing"));
        let conn = &laid.slides[0].root.children[1];
        let (x1, y1, x2, y2) = conn.connector_points.expect("connector points");
        assert!((x1 - 104.0).abs() < 0.5);
        assert!((x2 - 144.0).abs() < 0.5);
        assert!((y1 - y2).abs() < 0.5);
    }

    #[test]
    fn preserves_existing_connector_points_and_resolves_children() {
        let html = r##"
        <deck>
          <slide>
            <connector x1="10pt" y1="20pt" x2="30pt" y2="40pt" />
          </slide>
        </deck>
        "##;
        let deck = parse_deck_str(html, None).unwrap();
        let styled = style_deck(&deck);
        let laid = layout_deck(&styled);

        let mut parent = laid.slides[0].root.children[0].clone();
        parent.connector_points = Some((100.0, 100.0, 200.0, 200.0));
        let mut child = laid.slides[0].root.children[0].clone();
        child.connector_points = None;
        parent.children.push(child);

        let id_map = HashMap::new();
        let mut diagnostics = Vec::new();
        resolve_connectors(
            &mut parent,
            &id_map,
            &mut SlideDiagnostics::new(0, &mut diagnostics),
        );

        // Parent should retain its original connector points
        assert_eq!(parent.connector_points, Some((100.0, 100.0, 200.0, 200.0)));
        // Child should have resolved connector points
        assert_eq!(
            parent.children[0].connector_points,
            Some((10.0, 20.0, 30.0, 40.0))
        );
    }

    const SLOT_DECK: &str = r#"
        <deck>
          <style>
            slide { padding: 24pt; }
            layout { padding: 10pt; gap: 6pt; }
          </style>
          <layout name="band">
            <box height="40pt"><p>Band</p></box>
            <slot />
          </layout>
          <slide layout="band"><h1>Hi</h1></slide>
        </deck>
        "#;

    #[test]
    fn styled_layout_slot_grows_to_fill_free_space() {
        let styled = style_deck(&parse_deck_str(SLOT_DECK, None).unwrap());
        let root = &styled.layouts[0].root;
        let slot = &root.children[1];
        assert_eq!(slot.node.tag, "slot");
        assert_eq!(slot.style.flex_grow, 1.0);
        assert_eq!(root.children[0].style.flex_grow, 0.0);
    }

    #[test]
    fn layout_root_matches_layout_rules_but_not_slide_rules() {
        let styled = style_deck(&parse_deck_str(SLOT_DECK, None).unwrap());
        let layout_root = &styled.layouts[0].root;
        assert_eq!(layout_root.node.tag, "layout");
        assert_eq!(layout_root.style.padding, presentlib_ir::Spacing::all(10.0));
        assert_eq!(layout_root.style.row_gap, 6.0);

        let slide_root = &styled.slides[0].root;
        assert_eq!(slide_root.style.padding, presentlib_ir::Spacing::all(24.0));
    }

    #[test]
    fn layout_root_without_layout_rule_gets_no_slide_padding() {
        let html = r#"
        <deck>
          <style> slide { padding: 24pt; } </style>
          <layout name="band"><slot /></layout>
          <slide layout="band"><h1>Hi</h1></slide>
        </deck>
        "#;
        let styled = style_deck(&parse_deck_str(html, None).unwrap());
        assert_eq!(
            styled.layouts[0].root.style.padding,
            presentlib_ir::Spacing::all(0.0)
        );
        assert_eq!(
            styled.slides[0].root.style.padding,
            presentlib_ir::Spacing::all(24.0)
        );
    }

    const BAND_DECK: &str = r#"
        <deck>
          <style> slide { padding: 20pt; gap: 4pt; } </style>
          <layout name="divider">
            <box height="200pt" justify="center" bg="primary"><slot /></box>
          </layout>
          <slide layout="divider" justify="center" no-header no-footer>
            <h1 color="white">Structure</h1>
          </slide>
          <slide><h1>Plain</h1></slide>
        </deck>
        "#;

    #[test]
    fn layout_records_slot_rect() {
        let laid = layout_deck(&style_deck(&parse_deck_str(BAND_DECK, None).unwrap()));
        let slot = laid.layouts[0].slot.expect("slot rect");
        assert!((slot.x - 0.0).abs() < 0.5);
        assert!((slot.y - 0.0).abs() < 0.5);
        assert!((slot.width - 960.0).abs() < 0.5);
        assert!((slot.height - 200.0).abs() < 0.5);
    }

    #[test]
    fn slide_root_fills_slot_rect_and_pads_inside_it() {
        let laid = layout_deck(&style_deck(&parse_deck_str(BAND_DECK, None).unwrap()));
        let root = &laid.slides[0].root;
        assert!((root.rect.width - 960.0).abs() < 0.5);
        assert!((root.rect.height - 200.0).abs() < 0.5);
        let h1 = &root.children[0];
        assert!((h1.rect.x - 20.0).abs() < 0.5, "x = {}", h1.rect.x);
        assert!(h1.rect.y >= 20.0 && h1.rect.y + h1.rect.height <= 180.0 + 0.5);
        assert!(laid.diagnostics.is_empty(), "{:?}", laid.diagnostics);
    }

    #[test]
    fn slide_without_slot_layout_fills_page() {
        let laid = layout_deck(&style_deck(&parse_deck_str(BAND_DECK, None).unwrap()));
        assert!((laid.slides[1].root.rect.height - 540.0).abs() < 0.5);
        let html = r#"
        <deck>
          <layout name="back"><box height="100pt" bg="primary" /></layout>
          <slide layout="back"><h1>Hi</h1></slide>
        </deck>"#;
        let laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
        assert!(laid.layouts[0].slot.is_none());
        assert!((laid.slides[0].root.rect.height - 540.0).abs() < 0.5);
    }

    #[test]
    fn warns_when_layout_has_multiple_slots() {
        let html = r#"
        <deck>
          <layout name="two"><slot /><slot /></layout>
          <slide layout="two"><h1>Hi</h1></slide>
        </deck>"#;
        let laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
        assert!(
            laid.diagnostics
                .iter()
                .any(|d| d.message.contains("2 <slot /> elements"))
        );
    }
}
