//! One deck-wide layout pass: Taffy layout, node extraction, transforms and connector resolution.

use std::borrow::Cow;
use std::collections::HashMap;

use cosmic_text::FontSystem;
use presentlib_ir::{AssetSource, Diagnostic, DiagnosticLevel, FontResolver, WithLoadedFamilies};
use presentlib_style::{StyledDeck, StyledLayout, StyledNode, StyledSlide};
use taffy::prelude::*;

use crate::connectors::{collect_id_rects, diagnose_attachments, resolve_connectors};
use crate::extract::{ExtractCtx, extract_layout_node};
use crate::fonts::{load_font_faces, warn_substituted_fonts};
use crate::image::ImageDimsCache;
use crate::layout_tree::LayoutTree;
use crate::measure::{LayoutEnv, LeafMeasurer};
use crate::taffy_style::build_taffy_node;
use crate::{
    LayoutDeck, LayoutNode, LayoutSlide, LayoutTemplate, Rect, diagnostics::SlideDiagnostics,
    diagram, transform,
};

pub(crate) fn layout_with_fonts(
    styled: &StyledDeck,
    font_system: &mut FontSystem,
    assets: AssetSource<'_>,
    image_density: f32,
    font_resolver: Option<&dyn FontResolver>,
    diagram_provider: Option<&dyn diagram::DiagramProvider>,
) -> LayoutDeck {
    let mut diagnostics = styled.diagnostics.clone();
    let loaded_fonts = load_font_faces(&styled.font_faces, font_system, assets, &mut diagnostics);
    // Families the deck loaded through `@font-face` are installed even though the host's
    // resolver was built before layout and cannot know them.
    let installed = font_resolver
        .is_none()
        .then(|| presentlib_fonts::FontCatalog::from_font_system(font_system));
    let loaded_families = font_resolver
        .or(installed.as_ref().map(|fonts| fonts as &dyn FontResolver))
        .map(|inner| WithLoadedFamilies::new(inner, loaded_fonts.iter().map(|f| &f.family)));
    let resolver = loaded_families
        .as_ref()
        .map(|families| families as &dyn FontResolver);
    let mut img_cache = ImageDimsCache::new();
    let mut pass = LayoutPass {
        styled,
        font_system,
        env: LayoutEnv {
            assets,
            resolver,
            viewport_pt: (styled.width_pt, styled.height_pt),
            image_density,
        },
        diagram_provider,
        img_cache: &mut img_cache,
        diagnostics: &mut diagnostics,
        animation_bytes: presentlib_ir::security::limits().input_bytes as usize,
        audio: crate::audio::Validation::new(assets),
        font_split_budget: crate::font_fallback::SplitBudget::new(),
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
    if pass.font_split_budget.exhausted {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: None,
            node_id: None,
            span: None,
            message:
                "font fallback run limit exceeded; later runs use their first available family"
                    .into(),
        });
    }
    if font_resolver.is_some()
        && let Some(resolver) = resolver
    {
        warn_substituted_fonts(styled, resolver, &mut diagnostics);
    }

    LayoutDeck {
        title: styled.title.clone(),
        metadata: styled.metadata.clone(),
        sections: styled.sections.clone(),
        custom_shows: styled.custom_shows.clone(),
        kiosk_mode: styled.kiosk_mode,
        show_loop: styled.show_loop,
        loaded_fonts,
        template_pkg: styled.template_pkg.clone(),
        theme_overrides_template: styled.theme_overrides_template,
        no_template_fidelity: styled.no_template_fidelity,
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
    } else if let Some(tpl) = template
        && let candidates = tpl.layout_candidates(layout_name)
        && candidates.len() > 1
    {
        let names: Vec<String> = candidates
            .iter()
            .map(|l| match &l.master_name {
                Some(master) => format!("'{master}/{}'", l.name),
                None => format!("'{}'", l.zip_path),
            })
            .collect();
        Some(format!(
            "layout '{layout_name}' is ambiguous: it names a layout in more than one master; \
             use one of {}",
            names.join(", ")
        ))
    } else {
        None
    }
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

/// The slide a tree belongs to: its zero-based index and the layout it names, if any.
#[derive(Clone, Copy)]
struct SlideKey<'a> {
    index: usize,
    layout: Option<&'a str>,
    /// Laying out an HTML `<layout>` itself, where `placeholder=` declares a placeholder.
    declares_layout: bool,
}

/// Shared state for laying out every slide and template of one deck.
struct LayoutPass<'a> {
    styled: &'a StyledDeck,
    font_system: &'a mut FontSystem,
    env: LayoutEnv<'a>,
    diagram_provider: Option<&'a dyn diagram::DiagramProvider>,
    img_cache: &'a mut ImageDimsCache,
    diagnostics: &'a mut Vec<Diagnostic>,
    animation_bytes: usize,
    audio: crate::audio::Validation<'a>,
    font_split_budget: crate::font_fallback::SplitBudget,
}

impl LayoutPass<'_> {
    /// Lay out one HTML `<layout>` and locate its `<slot />`, warning about extra slots.
    fn layout_template(&mut self, lo: &StyledLayout) -> LayoutTemplate {
        let key = SlideKey {
            index: 0,
            layout: None,
            declares_layout: true,
        };
        let root = self.layout_tree(&lo.root, key, None);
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
            layout_type: lo.layout_type.clone(),
            master: lo.master.clone(),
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
        let key = SlideKey {
            index: slide_idx,
            layout: s.layout.as_deref(),
            declares_layout: false,
        };
        let mut root = self.layout_tree(&s.root, key, slot);
        self.audio.slide(
            &mut root,
            slide_idx + 1,
            styled.slides.len() - slide_idx,
            self.diagnostics,
        );
        let animations = crate::animation::compile(
            &root,
            slide_idx + 1,
            self.diagnostics,
            &mut self.animation_bytes,
            &mut self.audio,
        );
        LayoutSlide {
            index: slide_idx,
            slide_number: usize::from(styled.metadata.start_slide_number.unwrap_or(1)) + slide_idx,
            hidden: s.hidden,
            name: s.name.clone(),
            notes: s.notes.clone(),
            rich_notes: s.rich_notes.clone(),
            transition: s.transition,
            advance: s.advance,
            animations,
            layout: s.layout.clone(),
            theme: s.theme.clone(),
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
        slide: SlideKey<'_>,
        frame: Option<Rect>,
    ) -> LayoutNode {
        let (root, origin, size) = self.frame_root(root, frame);
        let root = match self.env.resolver {
            Some(resolver) => crate::font_fallback::resolve_tree(
                root,
                self.font_system,
                resolver,
                &mut self.font_split_budget,
            ),
            None => root,
        };
        let (tree, root_id, intrinsic_probe_budget_exhausted, subgrid_issues) =
            self.solve_taffy(&root, size);
        if intrinsic_probe_budget_exhausted {
            self.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: (!slide.declares_layout).then_some(slide.index + 1),
                node_id: root.node.id.clone(),
                span: root.node.span,
                message: "CSS intrinsic-size probe work budget exceeded; some min/max-content bounds use the unconstrained fallback".into(),
            });
        }
        for issue in subgrid_issues {
            self.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Advisory,
                slide: (!slide.declares_layout).then_some(slide.index + 1),
                node_id: issue.node.id,
                span: issue.node.span,
                message: issue.message,
            });
        }
        let mut cx = self.extract_ctx(slide);
        let mut laid = extract_layout_node(&tree, root_id, &root, origin, &mut cx);

        transform::resolve_transforms(&mut laid, &mut cx.diag);
        let mut id_map = HashMap::new();
        collect_id_rects(&laid, &mut id_map);
        resolve_connectors(&mut laid, &id_map, &mut cx.diag);
        diagnose_attachments(&laid, &mut cx.diag);
        laid
    }

    /// The root to lay out, its absolute origin and its size: the whole page, or `frame`.
    fn frame_root<'r>(
        &self,
        root: &'r StyledNode,
        frame: Option<Rect>,
    ) -> (Cow<'r, StyledNode>, (f32, f32), (f32, f32)) {
        match frame {
            Some(f) => {
                let mut copy = root.clone();
                copy.style.width = presentlib_ir::Length::Pt(f.width);
                copy.style.height = presentlib_ir::Length::Pt(f.height);
                (Cow::Owned(copy), (f.x, f.y), (f.width, f.height))
            }
            None => (
                Cow::Borrowed(root),
                (0.0, 0.0),
                (self.styled.width_pt, self.styled.height_pt),
            ),
        }
    }

    /// Build the Taffy tree for `root` and compute its layout inside a `(width, height)` page.
    fn solve_taffy(
        &mut self,
        root: &StyledNode,
        (width, height): (f32, f32),
    ) -> (
        LayoutTree,
        NodeId,
        bool,
        Vec<crate::layout_tree::SubgridIssue>,
    ) {
        let mut tree = LayoutTree::default();
        let root_id = build_taffy_node(&mut tree, root, false, None, false, None, None);
        let avail = Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::Definite(height),
        };
        let leaf = LeafMeasurer {
            font_system: &mut *self.font_system,
            env: self.env,
            img_cache: &mut *self.img_cache,
        };
        let (probe_budget_exhausted, subgrid_issues) =
            tree.solve(root_id, avail, leaf, !has_fractional_geometry(root));
        (tree, root_id, probe_budget_exhausted, subgrid_issues)
    }

    /// Slide-wide state for reading the solved Taffy tree back into [`LayoutNode`]s.
    fn extract_ctx<'x>(&'x mut self, slide: SlideKey<'x>) -> ExtractCtx<'x> {
        ExtractCtx {
            allow_offslide: false,
            font_system: &mut *self.font_system,
            slide_w: self.styled.width_pt,
            slide_h: self.styled.height_pt,
            theme: &self.styled.theme,
            template_pkg: self.styled.template_pkg.as_deref(),
            slide_layout: slide.layout,
            declares_layout: slide.declares_layout,
            env: self.env,
            diagram_provider: self.diagram_provider,
            img_cache: &mut *self.img_cache,
            diag: SlideDiagnostics::new(slide.index, &mut *self.diagnostics),
        }
    }
}

// Keep exact author coordinates on a slide using subpoint absolute geometry. Normal
// flex/grid layouts retain Taffy's edge rounding.
fn has_fractional_geometry(node: &StyledNode) -> bool {
    use presentlib_ir::{Length, NodeKind};
    let style = &node.style;
    let authored = matches!(style.position, presentlib_style::Position::Absolute)
        && (style.layout_math.is_some()
            || [
                Some(style.width),
                Some(style.height),
                style.left,
                style.top,
                style.right,
                style.bottom,
            ]
            .into_iter()
            .flatten()
            .any(|length| matches!(length, Length::Pt(points) if points.fract() != 0.0)));
    let endpoint = if let NodeKind::Connector { x1, y1, x2, y2, .. } = node.node.kind {
        [x1, y1, x2, y2]
            .into_iter()
            .flatten()
            .any(|points| points.fract() != 0.0)
    } else {
        false
    };
    authored || endpoint || node.children.iter().any(has_fractional_geometry)
}
