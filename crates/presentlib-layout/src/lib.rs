//! Taffy Flexbox/Grid layout engine + cosmic-text measurement + strict overflow linter.

mod connectors;
mod corners;
pub use corners::{RoundedPathStep, rounded_path};
mod zoom;
pub use zoom::{contains_zoom, zoom_tiles};
mod diagnostics;
pub mod diagram;
mod extract;
mod fonts;
mod image;
mod measure;
mod taffy_style;
mod text;
mod transform;
pub use text::rich_span_attrs;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use cosmic_text::FontSystem;
pub use image::{image_dimensions, image_dimensions_from_bytes};
use presentlib_ir::{
    AssetProvider, AssetSource, ConnectorRoute, DeckMetadata, Diagnostic, DiagnosticLevel,
    FontResolver, Node, NoteBlock, SlideSection, TemplatePackage, Theme, Transition, Weight,
    WithLoadedFamilies,
};
use presentlib_style::{ComputedStyle, StyledDeck, StyledLayout, StyledNode, StyledSlide};
use serde::{Deserialize, Serialize};
use taffy::prelude::*;

pub use connectors::native_connection_site;
use connectors::{collect_id_rects, diagnose_attachments, resolve_connectors};
use extract::{ExtractCtx, extract_layout_node};
use fonts::{load_font_faces, warn_substituted_fonts};
use image::ImageDimsCache;
use measure::{LayoutEnv, MeasureCtx, measure_leaf};
use taffy_style::build_taffy_node;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// Resolved geometry of a visible native table cell. Covered merge placeholders are `None`.
pub fn table_cell_rectangles(
    rows: &[Vec<presentlib_ir::TableCell>],
    weights: &[f32],
    rect: Rect,
) -> Vec<Vec<Option<Rect>>> {
    table_cell_rectangles_with_heights(rows, weights, rect, &[])
}

/// Cell geometry using measured row heights, rescaled to the rendered frame.
/// Empty or mismatched heights retain the legacy uniform geometry.
pub fn table_cell_rectangles_with_heights(
    rows: &[Vec<presentlib_ir::TableCell>],
    weights: &[f32],
    rect: Rect,
    heights: &[f32],
) -> Vec<Vec<Option<Rect>>> {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    let fractions = presentlib_ir::table_column_fractions(weights, cols);
    let grid = TableGrid {
        origin: rect,
        widths: fractions.iter().map(|f| rect.width * *f).collect(),
        heights: fit_table_row_heights(rows.len(), rect.height, heights),
        cols,
        row_count: rows.len(),
    };
    rows.iter()
        .enumerate()
        .map(|(ri, row)| {
            (0..cols)
                .map(|ci| grid.cell_rect(row.get(ci)?, ri, ci))
                .collect()
        })
        .collect()
}

/// Normalize the measured heights to a concrete frame. Surplus is spread evenly;
/// if the table was explicitly constrained too tightly, preserve proportions and
/// let the layout diagnostic report the unsatisfied minimum.
pub fn fit_table_row_heights(count: usize, height: f32, required: &[f32]) -> Vec<f32> {
    if count == 0 {
        return Vec::new();
    }
    let total: f32 = required.iter().sum();
    if required.len() != count || total <= 0.0 || !total.is_finite() {
        return vec![height / count as f32; count];
    }
    if total > height {
        return required.iter().map(|h| h * height / total).collect();
    }
    let extra = (height - total) / count as f32;
    required.iter().map(|h| h + extra).collect()
}

/// Column widths and measured row heights of a table laid out inside `origin`.
struct TableGrid {
    origin: Rect,
    widths: Vec<f32>,
    heights: Vec<f32>,
    cols: usize,
    row_count: usize,
}

impl TableGrid {
    /// Rectangle of the cell at (`ri`, `ci`), spanning its clamped colspan and rowspan.
    /// Merge placeholders have no rectangle of their own.
    fn cell_rect(&self, cell: &presentlib_ir::TableCell, ri: usize, ci: usize) -> Option<Rect> {
        if cell.merged_h || cell.merged_v {
            return None;
        }
        let cs = cell.colspan.max(1).min(self.cols.saturating_sub(ci));
        let rs = cell.rowspan.max(1).min(self.row_count.saturating_sub(ri));
        Some(Rect {
            x: self.origin.x + self.widths[..ci].iter().sum::<f32>(),
            y: self.origin.y + self.heights[..ri].iter().sum::<f32>(),
            width: self.widths[ci..ci + cs].iter().sum(),
            height: self.heights[ri..ri + rs].iter().sum(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceholderMatch {
    pub ph_type: Option<String>,
    pub ph_idx: Option<String>,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutNode {
    pub rect: Rect,
    pub node: Node,
    pub style: ComputedStyle,
    pub effective_font_size: f32,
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
    /// A childless node with no image crop, connector geometry or placeholder binding.
    pub(crate) fn leaf(
        rect: Rect,
        node: Node,
        style: ComputedStyle,
        effective_font_size: f32,
    ) -> Self {
        Self {
            rect,
            node,
            style,
            effective_font_size,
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
    pub root: LayoutNode,
    /// Rectangle of the layout's first `<slot />`, where slide content is laid out.
    #[serde(default)]
    pub slot: Option<Rect>,
}

/// Rectangles of every `<slot>` node under `node`, in document order.
fn collect_slot_rects(node: &LayoutNode, out: &mut Vec<(Rect, Option<String>)>) {
    if node.node.tag == "slot" {
        out.push((node.rect, node.node.id.clone()));
    }
    for child in &node.children {
        collect_slot_rects(child, out);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutSlide {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub transition: Option<Transition>,
    #[serde(default)]
    pub layout: Option<String>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub root: LayoutNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutDeck {
    pub title: Option<String>,
    #[serde(default)]
    pub metadata: DeckMetadata,
    #[serde(default)]
    pub sections: Vec<SlideSection>,
    #[serde(skip)]
    pub loaded_fonts: Vec<LoadedFont>,
    #[serde(skip)]
    pub template_pkg: Option<Arc<TemplatePackage>>,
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
    } = options;
    let assets = AssetSource::new(base_dir, assets);
    match font_system {
        Some(font_system) => {
            layout_with_fonts(styled, font_system, assets, font_resolver, diagram_provider)
        }
        None => layout_with_fonts(
            styled,
            &mut FontSystem::new(),
            assets,
            font_resolver,
            diagram_provider,
        ),
    }
}

fn layout_with_fonts(
    styled: &StyledDeck,
    font_system: &mut FontSystem,
    assets: AssetSource<'_>,
    font_resolver: Option<&dyn FontResolver>,
    diagram_provider: Option<&dyn diagram::DiagramProvider>,
) -> LayoutDeck {
    let mut diagnostics = styled.diagnostics.clone();
    let loaded_fonts = load_font_faces(&styled.font_faces, font_system, assets, &mut diagnostics);
    // Families the deck loaded through `@font-face` are installed even though the host's
    // resolver was built before layout and cannot know them.
    let loaded_families = font_resolver
        .map(|inner| WithLoadedFamilies::new(inner, loaded_fonts.iter().map(|f| &f.family)));
    let resolver = loaded_families
        .as_ref()
        .map(|families| families as &dyn FontResolver);
    let mut img_cache = ImageDimsCache::new();
    let mut pass = LayoutPass {
        styled,
        font_system,
        env: LayoutEnv { assets, resolver },
        diagram_provider,
        img_cache: &mut img_cache,
        diagnostics: &mut diagnostics,
    };

    let layouts: Vec<LayoutTemplate> = styled
        .layouts
        .iter()
        .map(|lo| pass.layout_template(lo))
        .collect();
    let slides: Vec<LayoutSlide> = styled
        .slides
        .iter()
        .enumerate()
        .map(|(slide_idx, s)| pass.layout_slide(slide_idx, s, &layouts))
        .collect();
    if let Some(resolver) = resolver {
        warn_substituted_fonts(styled, resolver, &mut diagnostics);
    }

    LayoutDeck {
        title: styled.title.clone(),
        metadata: styled.metadata.clone(),
        sections: styled.sections.clone(),
        loaded_fonts,
        template_pkg: styled.template_pkg.clone(),
        theme: styled.theme.clone(),
        width_pt: styled.width_pt,
        height_pt: styled.height_pt,
        layouts,
        slides,
        diagnostics,
    }
}

/// Warning when a slide's `layout` names no usable layout; `None` when the reference is valid.
fn layout_reference_message(
    styled: &StyledDeck,
    html_layouts: &[LayoutTemplate],
    layout_name: &str,
) -> Option<String> {
    let matches_html_layout = html_layouts.iter().any(|l| l.name == layout_name);
    let template = styled.template_pkg.as_ref();
    let matches_tpl_layout = template.is_some_and(|tpl| tpl.find_layout(layout_name).is_some());
    if matches_html_layout && template.is_some() {
        Some(format!(
            "HTML layout '{layout_name}' cannot be used with a corporate template"
        ))
    } else if !matches_html_layout && !matches_tpl_layout {
        Some(format!("<slide> references unknown layout '{layout_name}'"))
    } else {
        None
    }
}

/// Shared state for laying out every slide and template of one deck.
struct LayoutPass<'a> {
    styled: &'a StyledDeck,
    font_system: &'a mut FontSystem,
    env: LayoutEnv<'a>,
    diagram_provider: Option<&'a dyn diagram::DiagramProvider>,
    img_cache: &'a mut ImageDimsCache,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl LayoutPass<'_> {
    /// Lay out one HTML `<layout>` and locate its `<slot />`, warning about extra slots.
    fn layout_template(&mut self, lo: &StyledLayout) -> LayoutTemplate {
        let root = self.layout_tree(&lo.root, 0, None, None);
        let mut slots = Vec::new();
        collect_slot_rects(&root, &mut slots);
        if slots.len() > 1 {
            self.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: None,
                node_id: slots[1].1.clone(),
                span: None,
                message: format!(
                    "layout '{}' has {} <slot /> elements; only the first receives slide content",
                    lo.name,
                    slots.len()
                ),
            });
        }
        let slot = slots
            .first()
            .map(|(rect, _)| *rect)
            .filter(|r| r.width > 0.0 && r.height > 0.0);
        LayoutTemplate {
            name: lo.name.clone(),
            root,
            slot,
        }
    }

    /// Lay out one slide, inside its HTML layout's slot when it names one.
    fn layout_slide(
        &mut self,
        slide_idx: usize,
        s: &StyledSlide,
        layouts: &[LayoutTemplate],
    ) -> LayoutSlide {
        let styled = self.styled;
        let layout_warning = s
            .layout
            .as_deref()
            .and_then(|name| layout_reference_message(styled, layouts, name));
        if let Some(message) = layout_warning {
            self.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: Some(slide_idx + 1),
                node_id: s.root.node.id.clone(),
                span: s.root.node.span,
                message,
            });
        }
        let slot = s
            .layout
            .as_deref()
            .filter(|_| styled.template_pkg.is_none())
            .and_then(|name| layouts.iter().find(|l| l.name == name))
            .and_then(|l| l.slot);
        let root = self.layout_tree(&s.root, slide_idx, s.layout.as_deref(), slot);
        LayoutSlide {
            index: slide_idx,
            name: s.name.clone(),
            notes: s.notes.clone(),
            rich_notes: s.rich_notes.clone(),
            transition: s.transition,
            layout: s.layout.clone(),
            width_pt: styled.width_pt,
            height_pt: styled.height_pt,
            root,
        }
    }

    /// Run Taffy over one styled tree, extract absolute rects, and resolve connectors.
    ///
    /// With `frame`, the root is sized to that rectangle and positioned at its top-left, instead
    /// of filling the page. Slides use this to sit inside their layout's `<slot />`.
    fn layout_tree(
        &mut self,
        root: &StyledNode,
        slide_idx: usize,
        slide_layout: Option<&str>,
        frame: Option<Rect>,
    ) -> LayoutNode {
        let framed;
        let (root, origin, width, height) = match frame {
            Some(f) => {
                let mut copy = root.clone();
                copy.style.width = presentlib_ir::Length::Pt(f.width);
                copy.style.height = presentlib_ir::Length::Pt(f.height);
                framed = copy;
                (&framed, (f.x, f.y), f.width, f.height)
            }
            None => (
                root,
                (0.0, 0.0),
                self.styled.width_pt,
                self.styled.height_pt,
            ),
        };
        let mut tree: TaffyTree<MeasureCtx> = TaffyTree::new();
        let root_id = match build_taffy_node(&mut tree, root, false, None) {
            Ok(id) => id,
            Err(err) => return self.failed_layout(root, slide_idx, &err),
        };
        let avail = Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::Definite(height),
        };
        let font_system = &mut *self.font_system;
        let env = self.env;
        let img_cache = &mut *self.img_cache;
        let computed = tree.compute_layout_with_measure(
            root_id,
            avail,
            |known_dims, available_space, _node_id, ctx, _style| {
                let Some(ctx) = ctx else {
                    return Size::ZERO;
                };
                measure_leaf(
                    font_system,
                    ctx,
                    known_dims,
                    available_space,
                    env,
                    img_cache,
                )
            },
        );
        if let Err(err) = computed {
            return self.failed_layout(root, slide_idx, &err);
        }

        let mut cx = ExtractCtx {
            font_system: &mut *self.font_system,
            slide_idx,
            slide_w: self.styled.width_pt,
            slide_h: self.styled.height_pt,
            theme: &self.styled.theme,
            template_pkg: self.styled.template_pkg.as_deref(),
            slide_layout,
            env: self.env,
            diagram_provider: self.diagram_provider,
            img_cache: &mut *self.img_cache,
            diagnostics: &mut *self.diagnostics,
        };
        let mut laid = extract_layout_node(&tree, root_id, root, origin, &mut cx);

        transform::resolve_transforms(&mut laid, slide_idx, self.diagnostics);
        let mut id_map = HashMap::new();
        collect_id_rects(&laid, &mut id_map);
        resolve_connectors(&mut laid, &id_map, slide_idx, self.diagnostics);
        diagnose_attachments(&laid, slide_idx, self.diagnostics);
        laid
    }

    /// Report a Taffy failure and fall back to an empty, zero-sized node for the slide root.
    fn failed_layout(
        &mut self,
        root: &StyledNode,
        slide_idx: usize,
        err: &taffy::TaffyError,
    ) -> LayoutNode {
        self.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Error,
            slide: Some(slide_idx + 1),
            node_id: root.node.id.clone(),
            span: root.node.span,
            message: format!("layout failed: {err}"),
        });
        LayoutNode::leaf(
            Rect::default(),
            root.node.clone(),
            root.style.clone(),
            root.style.font_size,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
        resolve_connectors(&mut parent, &id_map, 0, &mut diagnostics);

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
