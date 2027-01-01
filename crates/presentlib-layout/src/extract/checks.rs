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

/// An in-flow child can fit its own frame and still overrun its parent.
pub(super) fn check_parent_height(
    cx: &mut ExtractCtx<'_>,
    parent: &StyledNode,
    parent_layout: &Layout,
    child: &StyledNode,
    child_layout: &Layout,
) {
    let check_padding =
        parent.node.tag == "slide" || parent.style.display == presentlib_style::Display::Grid;
    let bottom = if check_padding {
        parent_layout.size.height - parent_layout.padding.bottom - parent_layout.border.bottom
    } else {
        parent_layout.size.height
    };
    let excess = child_layout.location.y + child_layout.size.height - bottom;
    if excess > TEXT_OVERFLOW_TOLERANCE_PT {
        let area = if check_padding { " content area" } else { "" };
        cx.warn(
            child,
            format!(
                "<{}> extends {excess:.1}pt below the <{}>{area}",
                child.node.tag, parent.node.tag
            ),
        );
    }
    if matches!(child.node.kind, NodeKind::Math { .. }) {
        let right =
            parent_layout.size.width - parent_layout.padding.right - parent_layout.border.right;
        let excess = child_layout.location.x + child_layout.size.width - right;
        if excess > TEXT_OVERFLOW_TOLERANCE_PT {
            cx.warn(
                child,
                format!(
                    "<math> extends {excess:.1}pt past the right edge of the <{}> content area",
                    parent.node.tag
                ),
            );
        }
    }
}

pub(super) fn check_math_fit(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    layout: &Layout,
    latex: &str,
    font_size: f32,
) {
    let (needed_width, _) =
        presentlib_math::measure_math_with_text_font(latex, font_size, &styled.style.font_family);
    let width = layout.size.width
        - layout.padding.left
        - layout.padding.right
        - layout.border.left
        - layout.border.right;
    if needed_width - width > TEXT_OVERFLOW_TOLERANCE_PT {
        cx.warn(styled, format!("<math> overflows its box horizontally (needs {needed_width:.1}pt, has {width:.1}pt)"));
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

/// Warn when native auto-rotation and preview label skipping can differ.
pub(super) fn check_line_categories(cx: &mut ExtractCtx<'_>, styled: &StyledNode, rect: Rect) {
    let NodeKind::Chart(spec) = &styled.node.kind else {
        return;
    };
    if spec.kind != presentlib_ir::ChartKind::Line
        || spec.categories.len() < 2
        || spec.axes.iter().any(|axis| {
            axis.pos == presentlib_ir::AxisPos::Bottom
                && (!axis.visible || axis.label_interval.is_some_and(|n| n > 0))
        })
    {
        return;
    }
    let width = spec
        .plot_area
        .map_or(rect.width - 42.0, |plot| rect.width * plot.w);
    let slot = width / spec.categories.len() as f32;
    let mut measure = cx.text_measurer();
    let constraints = TextConstraints {
        font_size_override: Some(8.0 * spec.typography.scale),
        wrap: false,
        ..TextConstraints::wrapping(None)
    };
    let mut previous = None;
    for (index, label) in spec
        .categories
        .iter()
        .enumerate()
        .filter(|(_, label)| !label.is_empty())
    {
        let paragraphs = [vec![presentlib_ir::RichSpan::plain(label)]];
        let (measured, _) = measure.measure_paragraphs(&paragraphs, &styled.style, constraints);
        let half = crate::text::text_wrap_width(measured) * 0.5;
        if let Some((last_index, last_half)) = previous
            && half + last_half + 2.0 > (index - last_index) as f32 * slot
        {
            cx.diag.advisory(
                &styled.node,
                "Crowded line chart category labels may rotate in PowerPoint. Set label-interval on the bottom axis to use the same interval in both outputs.",
            );
            return;
        }
        previous = Some((index, half));
    }
}

fn resolved_text_flow(
    styled: &StyledNode,
    layout: &Layout,
) -> presentlib_ir::native_text::TextFlow {
    let mut flow = presentlib_ir::native_text::TextFlow::from_attrs(&styled.node.attrs);
    let indent_basis = if flow.rotation.is_some() {
        layout.size.height - layout.padding.top - layout.padding.bottom
    } else {
        layout.size.width - layout.padding.left - layout.padding.right
    };
    if matches!(
        &styled.node.kind,
        NodeKind::Text { .. } | NodeKind::Shape { label: Some(_), .. }
    ) && let Some(indent) = resolved_text_indent(&styled.style, indent_basis)
    {
        flow.indent = indent;
    }
    flow
}

fn supports_heading_balance(
    styled: &StyledNode,
    flow: &presentlib_ir::native_text::TextFlow,
    wrap: bool,
    autofit: bool,
    clamp_requested: bool,
) -> bool {
    let heading_tag = matches!(
        styled.node.tag.as_str(),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
    );
    let title_placeholder = matches!(
        styled.node.placeholder.as_deref(),
        Some("title" | "ctrTitle")
    );
    (heading_tag || title_placeholder)
        && wrap
        && !autofit
        && !clamp_requested
        && flow.columns == 1
        && flow.rotation.is_none()
        && flow.margin == 0.0
        && flow.indent == 0.0
        && styled.style.text_overflow == presentlib_style::TextOverflow::Clip
        && styled
            .style
            .white_space
            .is_none_or(|value| value == presentlib_style::WhiteSpace::Normal)
}

fn warn_unsupported_text_options(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    balance_requested: bool,
    clamp_requested: bool,
) {
    if balance_requested {
        cx.warn(
            styled,
            "text-wrap: balance requires a short heading in an editable text box".into(),
        );
    }
    if clamp_requested
        && matches!(
            styled.node.kind,
            NodeKind::Bullets { .. } | NodeKind::Shape { label: Some(_), .. }
        )
    {
        cx.warn(
            styled,
            "CSS text clamping is supported on text boxes and labelled shapes only".into(),
        );
    }
}

/// Text overflow check and autofit. Returns the effective font size for the node.
#[allow(clippy::too_many_lines)]
pub(super) fn check_text_fit(
    cx: &mut ExtractCtx<'_>,
    styled: &StyledNode,
    layout: &Layout,
) -> (
    f32,
    Option<crate::TextUsage>,
    Option<Vec<Vec<presentlib_ir::RichSpan>>>,
) {
    let mut effective_font_size = styled.style.font_size;
    let flow = resolved_text_flow(styled, layout);
    let native_flow =
        flow.columns > 1 || flow.rotation.is_some() || flow.margin != 0.0 || flow.indent != 0.0;
    let clamp_requested = styled.style.text_overflow == presentlib_style::TextOverflow::Ellipsis
        || styled.style.line_clamp.is_some();
    let balance_requested = styled.style.text_wrap_balance;
    let list_rows;
    let (paragraphs, wrap, autofit, clampable) = match &styled.node.kind {
        NodeKind::Text {
            paragraphs,
            wrap,
            autofit,
            ..
        } => (paragraphs, *wrap, *autofit, true),
        NodeKind::Shape {
            label: Some(label), ..
        } if native_flow || clamp_requested || balance_requested => (
            label,
            styled
                .style
                .white_space
                .is_none_or(presentlib_style::WhiteSpace::wraps),
            false,
            true,
        ),
        NodeKind::Bullets { items, .. } if native_flow || styled.node.placeholder.is_some() => {
            let mut flat = Vec::new();
            presentlib_ir::text::flatten_bullets(items, 0, &mut flat);
            list_rows = flat.into_iter().map(|(_, spans)| spans.to_vec()).collect();
            (&list_rows, true, false, false)
        }
        _ => {
            warn_unsupported_text_options(cx, styled, balance_requested, clamp_requested);
            return (effective_font_size, None, None);
        }
    };
    if clamp_requested && (!clampable || flow.columns > 1 || flow.rotation.is_some()) {
        cx.warn(
            styled,
            "CSS text clamping is not supported for this text flow".into(),
        );
    }
    let wrap = if styled.style.text_overflow == presentlib_style::TextOverflow::Ellipsis {
        false
    } else {
        wrap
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
    let tab_stops = styled.node.attrs.get("tab-stops").map(String::as_str);
    let bounds = TextFitBounds {
        width: inner_w,
        height: inner_h,
        columns: flow.columns,
        wrap,
        tab_stops,
    };
    let mut text = cx.text_measurer();
    if autofit {
        effective_font_size = text.autofit_columns(paragraphs, &styled.style, &bounds);
    }
    let mut visible_text = None;
    let mut was_truncated = false;
    if clamp_requested && clampable && flow.columns == 1 && flow.rotation.is_none() {
        let max_lines = if styled.style.text_overflow == presentlib_style::TextOverflow::Ellipsis {
            1
        } else {
            styled.style.line_clamp.unwrap_or(usize::MAX).max(1)
        };
        visible_text = text.clamp_paragraphs(
            paragraphs,
            &styled.style,
            max_lines,
            TextConstraints {
                font_size_override: Some(effective_font_size),
                max_width_pt: Some(inner_w),
                wrap,
                tab_stops,
            },
        );
        was_truncated = visible_text.is_some();
    }

    let mut balance_diagnostic = None;
    if balance_requested {
        if !supports_heading_balance(styled, &flow, wrap, autofit, clamp_requested) {
            balance_diagnostic = Some(
                "text-wrap: balance requires a wrapped, single-column, unrotated h1–h6 or title placeholder without autofit, clamping, margins, or indentation",
            );
        } else if !matches!(paragraphs.as_slice(), [para] if matches!(para.as_slice(), [span]
            if !span.text.contains(['\n', '\r', '\t'])
                && span.math.is_none()
                && !span.display_math
                && span.field.is_none()))
        {
            balance_diagnostic = Some(
                "text-wrap: balance requires one paragraph with one plain text run and no authored line breaks",
            );
        } else if let [para] = paragraphs.as_slice()
            && let [span] = para.as_slice()
        {
            match text.balance_heading(
                span,
                &styled.style,
                inner_w,
                TextConstraints {
                    font_size_override: Some(effective_font_size),
                    max_width_pt: Some(inner_w),
                    wrap,
                    tab_stops,
                },
            ) {
                Ok(balanced) => visible_text = Some(vec![balanced]),
                Err(reason) => {
                    balance_diagnostic = Some(match reason {
                        "the heading is longer than the 240-byte balance limit"
                        | "balanced headings must contain 2 to 18 words"
                        | "balanced headings must resolve to two or three lines"
                        | "no balanced two- or three-line break fits the text box" => reason,
                        _ => "text-wrap: balance could not find a fixed two- or three-line layout",
                    });
                }
            }
        }
    }
    let rendered_paragraphs = visible_text.as_deref().unwrap_or(paragraphs);
    let usage = {
        let mut line_sizes = Vec::new();
        let measure_title = styled.node.placeholder.is_some();
        let (req_w, req_h, lines) = text.measure_text_lines(
            rendered_paragraphs,
            &styled.style,
            TextConstraints {
                font_size_override: Some(effective_font_size),
                max_width_pt: Some(inner_w),
                wrap,
                tab_stops,
            },
            measure_title.then_some(&mut line_sizes),
        );
        let available_height = bounds.available_height(&styled.style, effective_font_size);
        // Measurement reserves extra horizontal room for font substitution in PowerPoint.
        // Check the glyph advance itself when deciding whether the authored frame fits.
        let glyph_width = crate::text::text_wrap_width(req_w);
        if native_flow || !matches!(styled.node.kind, NodeKind::Bullets { .. }) {
            warn_text_overflow(
                cx,
                styled,
                (glyph_width, req_h),
                (inner_w, available_height),
            );
        }
        crate::TextUsage {
            width: glyph_width,
            height: req_h,
            lines,
            line_sizes,
        }
    };
    if was_truncated {
        cx.warn(
            styled,
            "text was truncated with an ellipsis; the complete text remains in the HTML source"
                .into(),
        );
    }
    if let Some(message) = balance_diagnostic {
        cx.warn(styled, message.into());
    }
    (effective_font_size, Some(usage), visible_text)
}

pub(super) fn resolved_text_indent(style: &ComputedStyle, width: f32) -> Option<f32> {
    style
        .text_indent?
        .resolve_pt(Some(width.max(0.0)))
        .filter(|points| points.is_finite())
        .map(|points| points.clamp(-1000.0, 1000.0))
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
