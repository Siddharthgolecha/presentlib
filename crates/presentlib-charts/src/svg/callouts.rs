use super::common::{Frame, Stacking, bar_axis_max, category_count, error_amount, plot_rect};
use crate::math::map_axis_ratio;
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
    let frame = super::legend::draw_legend(
        spec,
        Frame {
            x,
            y,
            width,
            height,
        },
        theme,
        &mut String::new(),
    );
    positions(spec, super::frame_with_data_table(spec, frame))
}

fn positions(spec: &ChartSpec, frame: Frame) -> Vec<ChartCalloutGeometry<'_>> {
    if spec.callouts.is_empty() || !spec.supports_callouts() {
        return Vec::new();
    }
    let (x, y, w, h) = plot_rect(frame, spec, true);
    let cats = category_count(spec).max(1);
    let max = if spec.kind == ChartKind::Column {
        bar_axis_max(spec, cats, Stacking::Clustered)
    } else {
        spec.series
            .iter()
            .flat_map(|s| {
                s.values
                    .iter()
                    .enumerate()
                    .map(|(i, value)| *value + error_amount(s, i).0)
            })
            .fold(1.0_f32, f32::max)
    };
    let group = w / cats as f32;
    let axis = spec.axes.iter().find(|a| a.pos == AxisPos::Left);
    spec.callouts
        .iter()
        .filter_map(|callout| {
            let value = *spec.series.get(callout.series)?.values.get(callout.point)?;
            let px = if spec.kind == ChartKind::Column {
                let bar = group * 0.72 / spec.series.len() as f32;
                x + group * (callout.point as f32 + 0.14)
                    + bar * callout.series as f32
                    + (bar - 2.0).max(2.0) / 2.0
            } else {
                x + group * (callout.point as f32 + 0.5)
            };
            let fraction = if spec.kind == ChartKind::Column {
                value / max
            } else {
                map_axis_ratio(value, max, axis)
            };
            let py = y + h - fraction * h;
            Some(ChartCalloutGeometry {
                from: (px, py),
                label: (px + callout.dx, py + callout.dy),
                text: &callout.text,
            })
        })
        .collect()
}

pub(super) fn draw(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    for callout in positions(spec, frame) {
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
