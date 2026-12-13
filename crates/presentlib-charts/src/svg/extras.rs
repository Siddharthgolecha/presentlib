use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartKind, ChartSpec, Color, Theme};

use super::common::{Frame, Point, Stacking, category_count, error_amount, plot_rect};

/// Height of one data-table row.
const DATA_TABLE_ROW_H: f32 = 14.0;
/// Largest share of the chart frame the data table may take.
const DATA_TABLE_MAX_FRAME_SHARE: f32 = 0.42;

pub(super) fn table_height(spec: &ChartSpec, frame: Frame) -> f32 {
    if !spec.data_table || !is_category_chart(spec.kind) {
        return 0.0;
    }
    (DATA_TABLE_ROW_H * (spec.series.len() + 1) as f32)
        .min((frame.height * DATA_TABLE_MAX_FRAME_SHARE).max(20.0))
}

pub(super) fn draw_extras(
    spec: &ChartSpec,
    chart_frame: Frame,
    table_frame: Frame,
    theme: &Theme,
    out: &mut String,
) {
    draw_error_bars(spec, chart_frame, theme, out);
    if spec.data_table && is_category_chart(spec.kind) {
        draw_data_table(spec, table_frame, theme, out);
    }
}

fn is_category_chart(kind: ChartKind) -> bool {
    matches!(
        kind,
        ChartKind::Bar
            | ChartKind::Column
            | ChartKind::StackedBar
            | ChartKind::StackedColumn
            | ChartKind::StackedBar100
            | ChartKind::StackedColumn100
            | ChartKind::Line
            | ChartKind::Area
            | ChartKind::StackedArea
    )
}

/// Half-width of the end caps on two-sided error bars.
const ERROR_BAR_CAP_HALF_WIDTH: f32 = 3.5;

/// Value-axis maximum matching the native chart: the column renderer's axis, or (for lines) the
/// largest value plus its upper error amount.
fn error_bar_axis_max(spec: &ChartSpec, cats: usize) -> f32 {
    if spec.kind == ChartKind::Column {
        super::common::bar_axis_max(spec, cats, Stacking::Clustered)
    } else {
        spec.series
            .iter()
            .flat_map(|s| {
                s.values
                    .iter()
                    .enumerate()
                    .map(|(i, v)| *v + error_amount(s, i).0)
            })
            .fold(1.0f32, f32::max)
    }
}

/// Horizontal centre of the error bar of point `point` of series `series_index`: the category
/// centre for lines, the centre of the series' bar inside its clustered group for columns.
fn error_bar_x(
    spec: &ChartSpec,
    plot_x: f32,
    group_w: f32,
    series_index: usize,
    point: usize,
) -> f32 {
    if spec.kind == ChartKind::Line {
        plot_x + (point as f32 + 0.5) * group_w
    } else {
        let bar_w = group_w * 0.72 / spec.series.len().max(1) as f32;
        plot_x
            + point as f32 * group_w
            + group_w * 0.14
            + series_index as f32 * bar_w
            + (bar_w - 2.0).max(2.0) * 0.5
    }
}

fn draw_error_bars(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    // This renderer matches the native chart geometry for ordinary, non-stacked columns and
    // lines. Other chart layouts retain native error bars but have no SVG error-bar overlay yet.
    if !matches!(spec.kind, ChartKind::Column | ChartKind::Line) {
        return;
    }
    let (px, py, pw, ph) = plot_rect(frame, spec, true);
    let cats = category_count(spec).max(1);
    let max = error_bar_axis_max(spec, cats);
    let stroke = theme
        .resolve_color("text")
        .unwrap_or(Color::DEFAULT_TEXT)
        .to_css();
    let group_w = pw / cats as f32;
    for (s_idx, series) in spec.series.iter().enumerate() {
        let Some(bars) = &series.error_bars else {
            continue;
        };
        for (i, &v) in series.values.iter().enumerate() {
            if i >= cats || !v.is_finite() || v < 0.0 {
                continue;
            }
            let (plus, minus) = error_amount(series, i);
            let x = error_bar_x(spec, px, group_w, s_idx, i);
            let y = |value: f32| py + ph - (value / max) * ph;
            let top = y(v + plus);
            let bottom = y(if bars.both_directions {
                (v - minus).max(0.0)
            } else {
                v
            });
            let cap = if bars.both_directions {
                ERROR_BAR_CAP_HALF_WIDTH
            } else {
                0.0
            };
            out.push_str(&format!(
                "  <path class=\"chart-error-bar\" data-series=\"{}\" data-point=\"{i}\" d=\"M{x:.2},{top:.2} V{bottom:.2} M{:.2},{top:.2} H{:.2} M{:.2},{bottom:.2} H{:.2}\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"1\"/>\n",
                xml_escape(&series.name), x-cap, x+cap, x-cap, x+cap
            ));
        }
    }
}

/// Geometry of the data table: a name column followed by one cell column per category.
struct TableLayout {
    frame: Frame,
    cats: usize,
    rows: usize,
    top: f32,
    height: f32,
    row_h: f32,
    name_w: f32,
    cell_w: f32,
}

impl TableLayout {
    fn new(spec: &ChartSpec, frame: Frame) -> Self {
        let cats = category_count(spec).max(1);
        let rows = spec.series.len() + 1;
        let height = table_height(spec, frame).max(1.0);
        let name_w = (frame.width * 0.18)
            .clamp(38.0, 70.0)
            .min(frame.width * 0.4);
        Self {
            frame,
            cats,
            rows,
            top: frame.y + frame.height - height,
            height,
            row_h: height / rows as f32,
            name_w,
            cell_w: ((frame.width - name_w) / cats as f32).max(1.0),
        }
    }

    /// Horizontal centre of the cell in category column `col`.
    fn cell_center_x(&self, col: usize) -> f32 {
        self.frame.x + self.name_w + (col as f32 + 0.5) * self.cell_w
    }
}

/// Row separators, the name-column divider and the category column dividers.
fn draw_table_grid(layout: &TableLayout, border: &str, out: &mut String) {
    let TableLayout {
        frame, top, height, ..
    } = *layout;
    for row in 0..=layout.rows {
        let y = top + row as f32 * layout.row_h;
        out.push_str(&format!(
            "    <path d=\"M{:.2},{y:.2} H{:.2}\" stroke=\"{border}\" stroke-width=\"0.6\"/>\n",
            frame.x,
            frame.x + frame.width
        ));
    }
    out.push_str(&format!(
        "    <path d=\"M{:.2},{top:.2} V{:.2}\" stroke=\"{border}\" stroke-width=\"0.6\"/>\n",
        frame.x + layout.name_w,
        top + height
    ));
    for col in 1..=layout.cats {
        let x = frame.x + layout.name_w + col as f32 * layout.cell_w;
        out.push_str(&format!(
            "    <path d=\"M{x:.2},{top:.2} V{:.2}\" stroke=\"{border}\" stroke-width=\"0.6\"/>\n",
            top + height
        ));
    }
}

/// The header row of category names.
fn draw_table_header(
    spec: &ChartSpec,
    layout: &TableLayout,
    text: &str,
    theme: &Theme,
    out: &mut String,
) {
    for col in 0..layout.cats {
        if let Some(category) = spec.categories.get(col) {
            table_text(
                TableCell {
                    center: Point::new(layout.cell_center_x(col), layout.top + layout.row_h * 0.5),
                    value: category,
                    width: layout.cell_w,
                },
                text,
                theme,
                out,
            );
        }
    }
}

/// One row per series: its name, then its values.
fn draw_table_series_rows(
    spec: &ChartSpec,
    layout: &TableLayout,
    text: &str,
    theme: &Theme,
    out: &mut String,
) {
    for (idx, series) in spec.series.iter().enumerate() {
        let y = layout.top + (idx as f32 + 1.5) * layout.row_h;
        let label = if series.name.is_empty() {
            format!("Series {}", idx + 1)
        } else {
            series.name.clone()
        };
        table_text(
            TableCell {
                center: Point::new(layout.frame.x + layout.name_w * 0.5, y),
                value: &label,
                width: layout.name_w - 4.0,
            },
            text,
            theme,
            out,
        );
        for col in 0..layout.cats {
            if let Some(value) = series.values.get(col) {
                table_text(
                    TableCell {
                        center: Point::new(layout.cell_center_x(col), y),
                        value: &value.to_string(),
                        width: layout.cell_w,
                    },
                    text,
                    theme,
                    out,
                );
            }
        }
    }
}

fn draw_data_table(spec: &ChartSpec, frame: Frame, theme: &Theme, out: &mut String) {
    let layout = TableLayout::new(spec, frame);
    let border = theme
        .resolve_color("muted")
        .unwrap_or(Color::DEFAULT_MUTED)
        .to_css();
    let text = theme
        .resolve_color("text")
        .unwrap_or(Color::DEFAULT_TEXT)
        .to_css();
    out.push_str("  <g class=\"chart-data-table\" role=\"table\">\n");
    draw_table_grid(&layout, &border, out);
    draw_table_header(spec, &layout, &text, theme, out);
    draw_table_series_rows(spec, &layout, &text, theme, out);
    out.push_str("  </g>\n");
}

/// Text squeezed into `width`, centred on `center`.
struct TableCell<'a> {
    center: Point,
    value: &'a str,
    width: f32,
}

fn table_text(cell: TableCell<'_>, color: &str, theme: &Theme, out: &mut String) {
    let TableCell {
        center: Point { x, y },
        value,
        width,
    } = cell;
    out.push_str(&format!(
        "    <text x=\"{x:.2}\" y=\"{y:.2}\" text-anchor=\"middle\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"8\" fill=\"{color}\" textLength=\"{:.2}\" lengthAdjust=\"spacingAndGlyphs\">{}</text>\n",
        xml_escape(&theme.body_font), width.max(1.0), xml_escape(value)
    ));
}
