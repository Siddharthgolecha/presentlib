use presentlib_ir::{ChartKind, ChartSpec, Color};

use super::common::{Frame, category_count};
use super::text::ChartText;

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
    table_frame: Frame,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    if spec.data_table && is_category_chart(spec.kind) {
        draw_data_table(spec, table_frame, text, out);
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
    color: Color,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    for col in 0..layout.cats {
        if let Some(category) = spec.categories.get(col) {
            text.draw(
                category,
                (layout.cell_center_x(col), layout.top + layout.row_h * 0.5),
                layout.cell_w - 4.0,
                8.0,
                color,
                out,
            );
        }
    }
}

/// One row per series: its name, then its values.
fn draw_table_series_rows(
    spec: &ChartSpec,
    layout: &TableLayout,
    color: Color,
    text: &mut ChartText<'_>,
    out: &mut String,
) {
    for (idx, series) in spec.series.iter().enumerate() {
        let y = layout.top + (idx as f32 + 1.5) * layout.row_h;
        let label = if series.name.is_empty() {
            format!("Series {}", idx + 1)
        } else {
            series.name.clone()
        };
        text.draw(
            &label,
            (layout.frame.x + layout.name_w * 0.5, y),
            layout.name_w - 4.0,
            8.0,
            color,
            out,
        );
        for col in 0..layout.cats {
            if let Some(value) = series.values.get(col) {
                text.draw(
                    &value.to_string(),
                    (layout.cell_center_x(col), y),
                    layout.cell_w - 4.0,
                    8.0,
                    color,
                    out,
                );
            }
        }
    }
}

fn draw_data_table(spec: &ChartSpec, frame: Frame, text: &mut ChartText<'_>, out: &mut String) {
    let layout = TableLayout::new(spec, frame);
    let border = text
        .theme
        .resolve_color("muted")
        .unwrap_or(Color::DEFAULT_MUTED)
        .to_css();
    let color = text
        .theme
        .resolve_color("text")
        .unwrap_or(Color::DEFAULT_TEXT);
    out.push_str("  <g class=\"chart-data-table\" role=\"table\">\n");
    draw_table_grid(&layout, &border, out);
    draw_table_header(spec, &layout, color, text, out);
    draw_table_series_rows(spec, &layout, color, text, out);
    out.push_str("  </g>\n");
}
