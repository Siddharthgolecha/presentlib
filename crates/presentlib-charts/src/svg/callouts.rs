use super::common::{Frame, bar_thickness, category_count, plot_rect};
use crate::axis::ValueAxis;
use presentlib_ir::{AxisPos, ChartKind, ChartSpec, Theme, text::xml_escape};

/// Slide coordinates shared by the SVG callout and its native editable objects.
pub struct ChartCalloutGeometry<'a> {
    pub from: (f32, f32),
    pub label: (f32, f32),
    pub text: &'a str,
}

pub fn chart_callout_geometry<'a>(
    spec: &'a ChartSpec,
    (x, y, width, height): (f32, f32, f32, f32),
    theme: &Theme,
) -> Vec<ChartCalloutGeometry<'a>> {
    if spec.callouts.is_empty() {
        return Vec::new();
    }
    let outer = Frame {
        x,
        y,
        width,
        height,
        addressable: false,
    };
    let frame = super::legend::draw_legend(
        spec,
        super::frame_after_title(spec, outer),
        theme,
        &mut String::new(),
    );
    positions(spec, super::frame_with_data_table(spec, frame), outer)
}

fn positions(spec: &ChartSpec, frame: Frame, outer: Frame) -> Vec<ChartCalloutGeometry<'_>> {
    if spec.callouts.is_empty() || !spec.supports_callouts() {
        return Vec::new();
    }
    let (x, y, w, h) = plot_rect(frame, outer, spec, true);
    let cats = category_count(spec).max(1);
    let group = w / cats as f32;
    let axis = ValueAxis::resolve(spec, AxisPos::Left);
    spec.callouts
        .iter()
        .filter_map(|callout| {
            let value = *spec.series.get(callout.series)?.values.get(callout.point)?;
            let slot = if spec.rtl {
                cats - 1 - callout.point
            } else {
                callout.point
            };
            let center = x + group * (slot as f32 + 0.5);
            let px = if spec.kind == ChartKind::Column {
                let count = spec.series.len();
                let bar = bar_thickness(group, count, spec.gap_width);
                center + bar * (callout.series as f32 + 0.5 - count as f32 / 2.0)
            } else {
                center
            };
            let py = y + h - axis.ratio(value) * h;
            Some(ChartCalloutGeometry {
                from: (px, py),
                label: (px + callout.dx, py + callout.dy),
                text: &callout.text,
            })
        })
        .collect()
}

pub(super) fn draw(spec: &ChartSpec, frame: Frame, outer: Frame, theme: &Theme, out: &mut String) {
    for callout in positions(spec, frame, outer) {
        let (px, py) = callout.from;
        let (lx, ly) = callout.label;
        let text = xml_escape(callout.text);
        let font = xml_escape(&theme.body_font);
        let color = theme
            .resolve_color("text")
            .unwrap_or(presentlib_ir::Color::DEFAULT_TEXT)
            .to_css();
        out.push_str(&format!(
            r#"<g class="chart-callout"><path d="M{px:.2},{py:.2} L{lx:.2},{ly:.2}" fill="none" stroke="{color}"/><text x="{lx:.2}" y="{ly:.2}" dominant-baseline="text-before-edge" font-family="{font}" font-size="10" fill="{color}">{text}</text></g>"#
        ));
    }
}
