use std::f32::consts::PI;

use presentlib_ir::{ChartKind, ChartSpec, Color};

use super::common::{Frame, Point};
use super::common::{fmt_label, label_format, label_visible};
use super::text::{ChartText, LabelAnchor};
use crate::{contrasting_text, resolve_palette};

/// Centre and radii of a pie or doughnut (`inner_r` is zero for a pie).
#[derive(Clone, Copy)]
struct Pie {
    cx: f32,
    cy: f32,
    outer_r: f32,
    inner_r: f32,
}

impl Pie {
    fn of(spec: &ChartSpec, frame: Frame, outer: Frame) -> Self {
        let Frame {
            x,
            y,
            width: pw,
            height: ph,
            ..
        } = pie_area(spec, frame, outer);
        let radius_factor = if spec.legend.visible && !spec.categories.is_empty() {
            0.42
        } else {
            0.46
        };
        let outer_r = (pw.min(ph) * radius_factor).max(12.0);
        let inner_r = if spec.kind == ChartKind::Doughnut {
            outer_r * (spec.hole_pct.clamp(10, 90) as f32 / 100.0)
        } else {
            0.0
        };
        Self {
            cx: x + pw * 0.5,
            cy: y + ph * 0.5,
            outer_r,
            inner_r,
        }
    }

    fn point(&self, radius: f32, angle: f32) -> (f32, f32) {
        (
            self.cx + radius * angle.cos(),
            self.cy + radius * angle.sin(),
        )
    }

    /// Path of `slice`, filled with `clr`.
    fn slice_path(&self, slice: Slice, clr: Color) -> String {
        let Self {
            cx,
            cy,
            outer_r,
            inner_r,
        } = *self;
        let (angle, end) = (slice.start, slice.end());
        let large = if slice.sweep > PI { 1 } else { 0 };
        let (x1, y1) = self.point(outer_r, angle);
        let (x2, y2) = self.point(outer_r, end);
        if inner_r > 0.5 {
            let (ix1, iy1) = self.point(inner_r, end);
            let (ix2, iy2) = self.point(inner_r, angle);
            format!(
                "  <path d=\"M {x1:.2} {y1:.2} A {outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} L {ix1:.2} {iy1:.2} A {inner_r:.2} {inner_r:.2} 0 {large} 0 {ix2:.2} {iy2:.2} Z\" fill=\"{}\"/>\n",
                clr.to_css()
            )
        } else {
            format!(
                "  <path d=\"M {cx:.2} {cy:.2} L {x1:.2} {y1:.2} A {outer_r:.2} {outer_r:.2} 0 {large} 1 {x2:.2} {y2:.2} Z\" fill=\"{}\"/>\n",
                clr.to_css()
            )
        }
    }
}

/// Angular extent of one slice, in radians.
#[derive(Clone, Copy)]
struct Slice {
    start: f32,
    sweep: f32,
}

impl Slice {
    fn end(self) -> f32 {
        self.start + self.sweep
    }
}

/// The rectangle the pie is centred in: authored plot area, or the whole `frame`.
fn pie_area(spec: &ChartSpec, frame: Frame, outer: Frame) -> Frame {
    super::common::authored_plot_rect(outer, spec).map_or(frame, |(x, y, width, height)| Frame {
        x,
        y,
        width,
        height,
        ..outer
    })
}

pub(super) fn render_radial(
    spec: &ChartSpec,
    frame: Frame,
    outer: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    let theme = text.theme;
    let s = spec.series.first();
    let values: &[f64] = s.map(|sr| sr.values.as_slice()).unwrap_or(&[]);
    if values.is_empty() {
        return;
    }
    let pie = Pie::of(spec, frame, outer);
    let total: f64 = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .sum::<f64>()
        .max(0.0001);
    let mut angle = (spec.first_angle as f32 - 90.0).to_radians();
    for (i, &val) in values.iter().enumerate() {
        if !val.is_finite() || val <= 0.0 {
            continue;
        }
        let slice = Slice {
            start: angle,
            sweep: (val / total) as f32 * 2.0 * PI,
        };
        let clr = resolve_palette(theme, spec.colors.get(i).map(|c| c.as_str()), i);
        super::common::open_mark(out, frame.addressable, 0, Some(i));
        out.push_str(&pie.slice_path(slice, clr));
        if let Some(series) = s
            && (label_visible(spec, series, i)
                || (spec.data_labels.show_percent && series.label_points.is_empty()))
        {
            let color = series
                .label_color
                .as_deref()
                .or(spec.data_labels.color.as_deref())
                .and_then(|value| theme.resolve_color(value))
                .unwrap_or_else(|| contrasting_text(clr));
            let mut labels = Vec::new();
            if label_visible(spec, series, i) {
                labels.push(fmt_label(val, label_format(spec, series)));
            }
            if spec.data_labels.show_percent {
                labels.push(fmt_label(val / total, Some("0%")));
            }
            let mid_angle = slice.start + slice.sweep * 0.5;
            let (x, y) = pie.point((pie.outer_r + pie.inner_r) * 0.5, mid_angle);
            text.draw_data_label(
                &labels.join(", "),
                Point::new(x, y),
                LabelAnchor::Middle,
                frame,
                color,
                out,
            );
        }
        super::common::close_mark(out, frame.addressable);
        angle = slice.end();
    }
}
