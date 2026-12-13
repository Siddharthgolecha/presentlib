use presentlib_charts::chart_callout_geometry;
use presentlib_ir::{ArrowHead, ChartSpec, Color, ConnectorRouting, Node, NodeKind, RichSpan};
use presentlib_layout::{LayoutNode, Rect};
use presentlib_pptx_core::SlideEmitter;
use presentlib_style::ComputedStyle;

use crate::shapes::{ConnectorSpec, emit_connector_shape, emit_text_shape};

pub(super) fn emit(em: &mut SlideEmitter<'_>, chart: &LayoutNode, spec: &ChartSpec) {
    let r = chart.rect;
    for callout in chart_callout_geometry(spec, (r.x, r.y, r.width, r.height), em.theme) {
        emit_callout_leader(em, chart, callout.from, callout.label);
        emit_callout_label(em, chart, callout.label, callout.text);
    }
}

fn emit_callout_leader(
    em: &mut SlideEmitter<'_>,
    chart: &LayoutNode,
    (x1, y1): (f32, f32),
    (x2, y2): (f32, f32),
) {
    let mut overlay = chart.clone();
    overlay.node = Node::new("chart-callout-leader", NodeKind::Spacer);
    overlay.style = ComputedStyle::root_default(em.theme);
    overlay.style.border_color = Some(
        em.theme
            .resolve_color("text")
            .unwrap_or(Color::DEFAULT_TEXT),
    );
    overlay.style.border_width = 1.0;
    overlay.connector_points = Some((x1, y1, x2, y2));
    let id = em.alloc_id();
    emit_connector_shape(
        em,
        id,
        &overlay,
        &ConnectorSpec {
            routing: ConnectorRouting::Straight,
            arrow: ArrowHead::None,
            dashed: false,
            label: None,
            start: None,
            end: None,
        },
    );
}

fn emit_callout_label(
    em: &mut SlideEmitter<'_>,
    chart: &LayoutNode,
    (x, y): (f32, f32),
    text: &str,
) {
    let mut overlay = chart.clone();
    overlay.node = Node::new("chart-callout-label", NodeKind::Spacer);
    overlay.style = ComputedStyle::root_default(em.theme);
    overlay.style.border_width = 0.0;
    overlay.style.border_color = None;
    overlay.style.font_size = 10.0;
    overlay.effective_font_size = 10.0;
    overlay.rect = Rect {
        x,
        y,
        width: (text.chars().count() as f32 * 6.0).max(30.0),
        height: 16.0,
    };
    let id = em.alloc_id();
    let paragraphs = [vec![RichSpan {
        text: text.into(),
        ..Default::default()
    }]];
    emit_text_shape(em, id, &overlay, &paragraphs, false);
}
