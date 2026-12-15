//! Per-node lint checks run during extraction: slide bounds, text/table fit and SmartArt.

use presentlib_ir::{DiagnosticLevel, NodeKind};
use presentlib_style::{ComputedStyle, StyledNode};
use taffy::prelude::*;

use super::ExtractCtx;
use crate::Rect;
use crate::measure::required_table_row_heights;
use crate::text::{TextConstraints, TextFitBounds};

/// Tolerance (pt) when comparing a node's rect against the slide canvas.
const SLIDE_BOUNDS_TOLERANCE_PT: f32 = 1.0;
/// Tolerance (pt) before text height is reported as overflowing its box.
const TEXT_OVERFLOW_TOLERANCE_PT: f32 = 2.5;
/// SmartArt corner radius (pt) used when the node's style sets none.
const SMARTART_DEFAULT_RADIUS_PT: f32 = 6.0;

/// Bounds check against the slide canvas; connectors resolve coordinates post-layout.
pub(super) fn check_slide_bounds(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let tol = SLIDE_BOUNDS_TOLERANCE_PT;
    if !matches!(styled.node.tag.as_str(), "slide" | "layout")
        && !matches!(styled.node.kind, NodeKind::Connector { .. })
        && (rect.x < -tol
            || rect.y < -tol
            || rect.x + rect.width > cx.slide_w + tol
            || rect.y + rect.height > cx.slide_h + tol)
    {
        let message = format!(
            "<{}> extends outside slide bounds ({:.1}, {:.1}, {:.1}x{:.1} vs {:.0}x{:.0})",
            styled.node.tag, rect.x, rect.y, rect.width, rect.height, cx.slide_w, cx.slide_h
        );
        cx.warn(styled, message);
    }
}

/// Measure native table row minima using the actual resolved frame width.
pub(super) fn check_table_fit(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    rect: Rect,
) -> Vec<f32> {
    let NodeKind::Table {
        rows, col_widths, ..
    } = &styled.node.kind
    else {
        return Vec::new();
    };
    let heights = required_table_row_heights(
        &mut cx.text_measurer(),
        &styled.style,
        rows,
        col_widths,
        rect.width,
    );
    let required: f32 = heights.iter().sum();
    if required > rect.height + TEXT_OVERFLOW_TOLERANCE_PT {
        cx.warn(
            styled,
            format!(
                "<table> rows overflow box vertically (needs {required:.1}pt, has {:.1}pt)",
                rect.height
            ),
        );
    }
    heights
}

/// Text overflow check and autofit. Returns the effective font size for the node.
pub(super) fn check_text_fit(cx: &mut ExtractCtx<'_>, styled: &StyledNode, layout: &Layout) -> f32 {
    let mut effective_font_size = styled.style.font_size;
    let flow = presentlib_ir::native_text::TextFlow::from_attrs(&styled.node.attrs);
    let native_flow =
        flow.columns > 1 || flow.rotation.is_some() || flow.margin != 0.0 || flow.indent != 0.0;
    let list_rows;
    let (paragraphs, wrap, autofit) = match &styled.node.kind {
        NodeKind::Text {
            paragraphs,
            wrap,
            autofit,
            ..
        } => (paragraphs, *wrap, *autofit),
        NodeKind::Shape {
            label: Some(label), ..
        } if native_flow => (
            label,
            styled
                .style
                .white_space
                .is_none_or(presentlib_style::WhiteSpace::wraps),
            false,
        ),
        NodeKind::Bullets { items, .. } if native_flow => {
            let mut flat = Vec::new();
            presentlib_ir::text::flatten_bullets(items, 0, &mut flat);
            list_rows = flat.into_iter().map(|(_, spans)| spans.to_vec()).collect();
            (&list_rows, true, false)
        }
        _ => return effective_font_size,
    };
    let body_w = (layout.size.width - layout.padding.left - layout.padding.right).max(1.0);
    let body_h = (layout.size.height - layout.padding.top - layout.padding.bottom).max(1.0);
    let (body_w, inner_h) = if flow.rotation.is_some() {
        (body_h, body_w)
    } else {
        (body_w, body_h)
    };
    let column_w = flow.column_width(body_w);
    if column_w <= 0.0 {
        cx.warn(
            styled,
            format!(
                "<{}> paragraph margins and column gaps leave no space for text",
                styled.node.tag
            ),
        );
    }
    let inner_w = (column_w - flow.indent.max(0.0)).max(1.0);
    let bounds = TextFitBounds {
        width: inner_w,
        height: inner_h,
        columns: flow.columns,
        wrap,
    };
    let mut text = cx.text_measurer();
    if autofit {
        effective_font_size = text.autofit_columns(paragraphs, &styled.style, &bounds);
    }
    {
        let (req_w, req_h) = text.measure_paragraphs(
            paragraphs,
            &styled.style,
            TextConstraints {
                font_size_override: Some(effective_font_size),
                max_width_pt: Some(inner_w),
                wrap,
            },
        );
        let available_height = bounds.available_height(&styled.style, effective_font_size);
        warn_text_overflow(cx, styled, (req_w, req_h), (inner_w, available_height));
    }
    effective_font_size
}

/// Warn for each axis along which `required` text size exceeds the `inner` box.
fn warn_text_overflow(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    (req_w, req_h): (f32, f32),
    (inner_w, inner_h): (f32, f32),
) {
    if req_w > inner_w + TEXT_OVERFLOW_TOLERANCE_PT {
        let message = format!(
            "<{}> text overflows box horizontally (needs {:.1}pt, has {:.1}pt)",
            styled.node.tag, req_w, inner_w
        );
        cx.warn(styled, message);
    }
    if req_h > inner_h + TEXT_OVERFLOW_TOLERANCE_PT {
        let message = format!(
            "<{}> text overflows box vertically (needs {:.1}pt, has {:.1}pt)",
            styled.node.tag, req_h, inner_h
        );
        cx.warn(styled, message);
    }
}

fn smartart_style_ctx(style: &ComputedStyle) -> presentlib_smartart::SmartArtStyleCtx {
    let border_radius_pt = if style.border_radius > 0.0 {
        style.border_radius
    } else {
        SMARTART_DEFAULT_RADIUS_PT
    };
    let gap_pt = [style.column_gap, style.row_gap]
        .into_iter()
        .find(|gap| *gap > 0.0);
    presentlib_smartart::SmartArtStyleCtx {
        font_family: style.font_family.clone(),
        font_size_pt: style.font_size,
        text_color: style.color,
        border_radius_pt,
        gap_pt,
    }
}

/// SmartArt internal autofit and constraint linting.
pub(super) fn check_smartart(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let NodeKind::SmartArt(spec) = &styled.node.kind else {
        return;
    };
    let style_ctx = smartart_style_ctx(&styled.style);
    let res =
        presentlib_smartart::compute_layout(spec, rect.width, rect.height, &style_ctx, cx.theme);
    for d in res.diagnostics {
        let level = if d.is_error {
            DiagnosticLevel::Error
        } else {
            DiagnosticLevel::Warning
        };
        cx.diagnostic(styled, level, d.message);
    }
}
