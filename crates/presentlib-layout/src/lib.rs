//! Taffy Flexbox/Grid layout engine + cosmic-text measurement + strict overflow linter.

mod connectors;
mod diagnostics;
mod extract;
mod image;
mod measure;
mod taffy_style;
mod text;

use std::collections::HashMap;
use std::path::Path;

use cosmic_text::FontSystem;
use presentlib_ir::{Diagnostic, DiagnosticLevel, Node, Theme, Transition};
use presentlib_style::{ComputedStyle, StyledDeck, StyledNode};
use serde::{Deserialize, Serialize};
use taffy::prelude::*;

use connectors::{collect_id_rects, resolve_connectors};
use extract::{ExtractCtx, extract_layout_node};
use image::ImageDimsCache;
use measure::{MeasureCtx, measure_leaf};
use taffy_style::build_taffy_node;

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutNode {
    pub rect: Rect,
    pub node: Node,
    pub style: ComputedStyle,
    pub effective_font_size: f32,
    /// Resolved `[top, right, bottom, left]` crop fractions (`0.0..1.0`) for `NodeKind::Image`.
    #[serde(default)]
    pub image_src_rect: Option<[f32; 4]>,
    /// Resolved `(x1, y1, x2, y2)` endpoints in points for `NodeKind::Connector`.
    #[serde(default)]
    pub connector_points: Option<(f32, f32, f32, f32)>,
    pub children: Vec<LayoutNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutTemplate {
    pub name: String,
    pub root: LayoutNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayoutSlide {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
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
    pub theme: Theme,
    pub width_pt: f32,
    pub height_pt: f32,
    #[serde(default)]
    pub layouts: Vec<LayoutTemplate>,
    pub slides: Vec<LayoutSlide>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Optional inputs for [`layout_deck_with`].
#[derive(Default)]
pub struct LayoutOptions<'a> {
    /// Directory used to resolve relative image paths when reading intrinsic image dimensions.
    pub base_dir: Option<&'a Path>,
    /// Reuse an existing font database (e.g. for sub-5ms incremental rebuilds); a fresh one is
    /// created when `None`.
    pub font_system: Option<&'a mut FontSystem>,
}

/// Resolve exact `(x, y, width, height)` in points for every node in the deck, and emit layout diagnostics.
pub fn layout_deck(styled: &StyledDeck) -> LayoutDeck {
    layout_deck_with(styled, LayoutOptions::default())
}

/// Like [`layout_deck`], configured through [`LayoutOptions`].
pub fn layout_deck_with(styled: &StyledDeck, options: LayoutOptions<'_>) -> LayoutDeck {
    let LayoutOptions {
        base_dir,
        font_system,
    } = options;
    match font_system {
        Some(font_system) => layout_with_fonts(styled, font_system, base_dir),
        None => layout_with_fonts(styled, &mut FontSystem::new(), base_dir),
    }
}

fn layout_with_fonts(
    styled: &StyledDeck,
    font_system: &mut FontSystem,
    base_dir: Option<&Path>,
) -> LayoutDeck {
    let mut diagnostics = Vec::new();
    let mut img_cache = ImageDimsCache::new();
    let mut pass = LayoutPass {
        styled,
        font_system,
        base_dir,
        img_cache: &mut img_cache,
        diagnostics: &mut diagnostics,
    };

    let layouts = styled
        .layouts
        .iter()
        .map(|lo| LayoutTemplate {
            name: lo.name.clone(),
            root: pass.layout_tree(&lo.root, 0),
        })
        .collect::<Vec<_>>();

    let mut slides = Vec::with_capacity(styled.slides.len());
    for (slide_idx, s) in styled.slides.iter().enumerate() {
        if let Some(ref lname) = s.layout
            && !layouts.iter().any(|l| l.name == *lname)
        {
            pass.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: Some(slide_idx + 1),
                node_id: s.root.node.id.clone(),
                span: s.root.node.span,
                message: format!("<slide> references unknown layout '{lname}'"),
            });
        }
        let root = pass.layout_tree(&s.root, slide_idx);
        slides.push(LayoutSlide {
            index: slide_idx,
            name: s.name.clone(),
            notes: s.notes.clone(),
            transition: s.transition,
            layout: s.layout.clone(),
            width_pt: styled.width_pt,
            height_pt: styled.height_pt,
            root,
        });
    }

    LayoutDeck {
        title: styled.title.clone(),
        theme: styled.theme.clone(),
        width_pt: styled.width_pt,
        height_pt: styled.height_pt,
        layouts,
        slides,
        diagnostics,
    }
}

/// Shared state for laying out every slide and template of one deck.
struct LayoutPass<'a> {
    styled: &'a StyledDeck,
    font_system: &'a mut FontSystem,
    base_dir: Option<&'a Path>,
    img_cache: &'a mut ImageDimsCache,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl LayoutPass<'_> {
    /// Run Taffy over one styled tree, extract absolute rects, and resolve connectors.
    fn layout_tree(&mut self, root: &StyledNode, slide_idx: usize) -> LayoutNode {
        let mut tree: TaffyTree<MeasureCtx> = TaffyTree::new();
        let root_id = match build_taffy_node(&mut tree, root, false) {
            Ok(id) => id,
            Err(err) => return self.failed_layout(root, slide_idx, &err),
        };
        let avail = Size {
            width: AvailableSpace::Definite(self.styled.width_pt),
            height: AvailableSpace::Definite(self.styled.height_pt),
        };
        let font_system = &mut *self.font_system;
        let base_dir = self.base_dir;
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
                    base_dir,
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
            base_dir: self.base_dir,
            img_cache: &mut *self.img_cache,
            diagnostics: &mut *self.diagnostics,
        };
        let mut laid = extract_layout_node(&tree, root_id, root, (0.0, 0.0), &mut cx);

        let mut id_map: HashMap<String, Rect> = HashMap::new();
        collect_id_rects(&laid, &mut id_map);
        resolve_connectors(&mut laid, &id_map, slide_idx, self.diagnostics);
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
        LayoutNode {
            rect: Rect::default(),
            node: root.node.clone(),
            style: root.style.clone(),
            effective_font_size: root.style.font_size,
            image_src_rect: None,
            connector_points: None,
            children: Vec::new(),
        }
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
}
