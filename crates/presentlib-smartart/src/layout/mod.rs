//! Shared deterministic geometry & text autofit engine for all 23 curated SmartArt layouts.

mod builder;
mod cycle;
mod hierarchy;
mod list;
mod matrix;
mod picture;
mod process;
mod pyramid;
mod relationship;
pub(crate) mod text_fit;
mod types;

use presentlib_ir::{
    Color, SmartArtDirection, SmartArtKind, SmartArtQuickStyle, SmartArtSpec, Theme,
};

use crate::{darken_color, tint_color};

use builder::LayoutBuilder;
use cycle::{layout_cycle, layout_radial};
use hierarchy::{layout_horizontal_hierarchy, layout_org_chart};
use list::{layout_accent_list, layout_horizontal_list, layout_vertical_list};
use matrix::{layout_matrix, layout_titled_matrix};
use picture::{layout_captioned_pictures, layout_picture_accent, layout_picture_strips};
use process::{layout_arrow_process, layout_chevron, layout_steps, layout_timeline};
use pyramid::{layout_funnel, layout_inverted_pyramid, layout_pyramid};
use relationship::{layout_converging, layout_equation, layout_target, layout_venn};
pub use types::{
    DiagramAddress, DiagramConnector, DiagramGeom, DiagramImage, DiagramShape,
    SmartArtLayoutResult, SmartArtLint, SmartArtStyleCtx,
};

/// Minimum readable font size (pt) before SmartArt autofit stops shrinking and emits a lint warning.
pub const MIN_FONT_SIZE_PT: f32 = 8.0;

/// Compute exact geometry, autofitted text sizes, QuickStyle effects, and lint diagnostics.
pub fn compute_layout(
    spec: &SmartArtSpec,
    width_pt: f32,
    height_pt: f32,
    style: &SmartArtStyleCtx,
    theme: &Theme,
) -> SmartArtLayoutResult {
    let mut b = LayoutBuilder::new(spec, style, theme);
    let w = if width_pt.is_finite() {
        width_pt.clamp(60.0, 10_000.0)
    } else {
        60.0
    };
    let h = if height_pt.is_finite() {
        height_pt.clamp(40.0, 10_000.0)
    } else {
        40.0
    };

    if spec.items.is_empty() {
        b.diagnostics.push(SmartArtLint {
            is_error: true,
            message: format!(
                "SmartArt ({}) has no items — add <item> or <li> elements",
                spec.kind.as_str()
            ),
        });
        return SmartArtLayoutResult {
            shapes: b.shapes,
            connectors: b.connectors,
            diagnostics: b.diagnostics,
        };
    }

    match spec.kind {
        SmartArtKind::Chevron => layout_chevron(&mut b, w, h),
        SmartArtKind::ArrowProcess => layout_arrow_process(&mut b, w, h),
        SmartArtKind::Steps => layout_steps(&mut b, w, h),
        SmartArtKind::Timeline => layout_timeline(&mut b, w, h),
        SmartArtKind::HorizontalList => layout_horizontal_list(&mut b, w, h),
        SmartArtKind::VerticalList => layout_vertical_list(&mut b, w, h),
        SmartArtKind::AccentList => layout_accent_list(&mut b, w, h),
        SmartArtKind::OrgChart => layout_org_chart(&mut b, w, h),
        SmartArtKind::HorizontalHierarchy => layout_horizontal_hierarchy(&mut b, w, h),
        SmartArtKind::Cycle => layout_cycle(&mut b, w, h),
        SmartArtKind::Radial => layout_radial(&mut b, w, h),
        SmartArtKind::Matrix => layout_matrix(&mut b, w, h),
        SmartArtKind::TitledMatrix => layout_titled_matrix(&mut b, w, h),
        SmartArtKind::Pyramid => layout_pyramid(&mut b, w, h),
        SmartArtKind::InvertedPyramid => layout_inverted_pyramid(&mut b, w, h),
        SmartArtKind::Funnel => layout_funnel(&mut b, w, h),
        SmartArtKind::Venn => layout_venn(&mut b, w, h),
        SmartArtKind::Converging => layout_converging(&mut b, w, h),
        SmartArtKind::Target => layout_target(&mut b, w, h),
        SmartArtKind::Equation => layout_equation(&mut b, w, h),
        SmartArtKind::PictureStrips => layout_picture_strips(&mut b, w, h),
        SmartArtKind::CaptionedPictures => layout_captioned_pictures(&mut b, w, h),
        SmartArtKind::PictureAccent => layout_picture_accent(&mut b, w, h),
    }

    match_level_font_sizes(&mut b.shapes, &b.assistants);

    // Apply QuickStyle visual preset across all content shapes
    apply_quick_style(&mut b.shapes, spec.quick_style);

    // Mirror horizontally if RTL requested
    if spec.direction == SmartArtDirection::Rtl {
        for sh in &mut b.shapes {
            sh.x = w - (sh.x + sh.w);
            sh.text_offset_x = -sh.text_offset_x;
            if let Some(ref mut img) = sh.image {
                img.x = w - (img.x + img.w);
            }
        }
        for conn in &mut b.connectors {
            for pt in &mut conn.points {
                pt.0 = w - pt.0;
            }
        }
    }

    SmartArtLayoutResult {
        shapes: b.shapes,
        connectors: b.connectors,
        diagnostics: b.diagnostics,
    }
}

fn match_level_font_sizes(
    shapes: &mut [DiagramShape],
    assistants: &std::collections::HashSet<usize>,
) {
    let mut sizes = std::collections::HashMap::<_, (f32, f32)>::new();
    for shape in shapes.iter().filter(|shape| !shape.is_chrome) {
        if let Some(address) = shape.animation_address {
            let sizes = sizes
                .entry((address.level, assistants.contains(&address.item)))
                .or_insert((f32::INFINITY, f32::INFINITY));
            if !shape.title.is_empty() {
                sizes.0 = sizes.0.min(shape.title_size_pt);
            }
            if !shape.body.is_empty() {
                sizes.1 = sizes.1.min(shape.font_size_pt);
            }
        }
    }
    for shape in shapes.iter_mut().filter(|shape| !shape.is_chrome) {
        if let Some((title, body)) = shape
            .animation_address
            .and_then(|address| sizes.get(&(address.level, assistants.contains(&address.item))))
        {
            shape.title_size_pt = shape.title_size_pt.min(*title);
            shape.font_size_pt = shape.font_size_pt.min(*body);
        }
    }
}

fn apply_quick_style(shapes: &mut [DiagramShape], qs: SmartArtQuickStyle) {
    match qs {
        SmartArtQuickStyle::Flat => {}
        SmartArtQuickStyle::Subtle => {
            for sh in shapes.iter_mut().filter(|s| !s.is_chrome) {
                sh.shadow = Some((0.0, 2.5, 5.0));
                if sh.stroke.is_none() {
                    sh.stroke = Some((tint_color(sh.fill, 0.35), 1.0));
                }
            }
        }
        SmartArtQuickStyle::Elevated => {
            for sh in shapes.iter_mut().filter(|s| !s.is_chrome) {
                sh.shadow = Some((0.0, 5.0, 10.0));
                if sh.stroke.is_none() {
                    sh.stroke = Some((Color::WHITE, 1.5));
                }
            }
        }
        SmartArtQuickStyle::Outline => {
            for sh in shapes.iter_mut().filter(|s| !s.is_chrome) {
                let accent = sh.stroke.map_or(sh.fill, |(color, _)| color);
                sh.fill = Color::WHITE;
                sh.stroke = Some((accent, 2.0));
                sh.text_color = Color::DEFAULT_TEXT;
            }
        }
        SmartArtQuickStyle::Gradient => {
            for sh in shapes.iter_mut().filter(|s| !s.is_chrome) {
                let top = tint_color(sh.fill, 0.22);
                let bot = darken_color(sh.fill, 0.16);
                sh.fill_gradient = Some((top, bot));
                sh.shadow = Some((0.0, 2.0, 4.0));
            }
        }
    }
}
