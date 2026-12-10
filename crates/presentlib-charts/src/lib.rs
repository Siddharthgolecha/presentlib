//! Dedicated chart library for presentlib: unified OOXML `<c:chartSpace>`, embedded `.xlsx`
//! workbooks (for native PowerPoint "Edit Data"), and matching vector SVG renderers across all
//! 14 standard PowerPoint chart kinds.

mod math;
mod ooxml;
mod svg;
mod xlsx;

pub use ooxml::build_ooxml_chart;
pub use svg::render_chart_svg;
pub use xlsx::build_chart_xlsx;

use presentlib_ir::{ChartSeries, ChartSpec, Color, Theme};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChartError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

/// Complete OOXML chart payload ready to embed in a `.pptx` archive.
#[derive(Debug, Clone)]
pub struct ChartPackage {
    pub chart_xml: String,
    pub chart_rels_xml: String,
    pub xlsx_bytes: Vec<u8>,
}

const PALETTE: &[&str] = &[
    "primary", "purple", "teal", "navy", "orange", "red", "neutral",
];

pub(crate) fn resolve_palette(theme: &Theme, token: Option<&str>, idx: usize) -> Color {
    if let Some(t) = token
        && let Some(c) = theme.resolve_color(t)
    {
        return c;
    }
    theme
        .resolve_color(PALETTE[idx % PALETTE.len()])
        .unwrap_or(Color::DEFAULT_PRIMARY)
}

/// Colour of series `idx`: its own colour, else the spec's colour list, else the theme palette.
pub(crate) fn series_color(spec: &ChartSpec, theme: &Theme, s: &ChartSeries, idx: usize) -> Color {
    resolve_palette(
        theme,
        s.color
            .as_deref()
            .or_else(|| spec.colors.get(idx).map(|c| c.as_str())),
        idx,
    )
}

pub(crate) fn contrasting_text(bg: Color) -> Color {
    let lum = 0.2126 * (bg.r as f32) + 0.7152 * (bg.g as f32) + 0.0722 * (bg.b as f32);
    if lum < 185.0 {
        Color::WHITE
    } else {
        Color::DEFAULT_TEXT
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use presentlib_ir::{ChartKind, ChartSeries, ChartSpec, Theme};

    use super::*;

    #[test]
    fn builds_scatter_bubble_radar_and_valid_xlsx() {
        let theme = Theme::default_theme();
        for kind in [
            ChartKind::Column,
            ChartKind::StackedBar100,
            ChartKind::Doughnut,
            ChartKind::Scatter,
            ChartKind::Bubble,
            ChartKind::Radar,
        ] {
            let spec = ChartSpec {
                kind,
                categories: vec!["A".into(), "B".into(), "C".into()],
                series: vec![ChartSeries {
                    name: "S1".into(),
                    color: Some("primary".into()),
                    values: vec![10.0, 25.0, 15.0],
                    x_values: vec![1.0, 2.0, 3.0],
                    sizes: vec![5.0, 15.0, 10.0],
                    show_values: Some(true),
                    label_color: None,
                    format: None,
                    label_points: Vec::new(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            let pkg = build_ooxml_chart(&spec, 1, &theme).unwrap();
            assert!(pkg.chart_xml.contains("<c:externalData r:id=\"rId1\">"));
            assert!(pkg.chart_rels_xml.contains("../embeddings/chart1.xlsx"));

            let mut archive = zip::ZipArchive::new(Cursor::new(pkg.xlsx_bytes)).unwrap();
            assert!(archive.by_name("xl/worksheets/sheet1.xml").is_ok());

            let mut svg_out = String::new();
            render_chart_svg(&spec, 0.0, 0.0, 300.0, 200.0, &theme, &mut svg_out);
            assert!(!svg_out.is_empty());
        }
    }

    #[test]
    fn builds_log_scale_selective_labels_and_reference_line() {
        use presentlib_ir::{AxisPos, AxisScale, ChartAxis, ReferenceLine};
        let theme = Theme::default_theme();
        let spec = ChartSpec {
            kind: ChartKind::Line,
            categories: vec!["0".into(), "1".into(), "2".into(), "3".into()],
            series: vec![ChartSeries {
                name: "Paths".into(),
                values: vec![1.0, 20.0, 400.0, 8902.0],
                label_points: vec![0, 3],
                ..Default::default()
            }],
            axes: vec![ChartAxis {
                pos: AxisPos::Left,
                scale: AxisScale::Log,
                log_base: Some(10.0),
                ..Default::default()
            }],
            ref_lines: vec![ReferenceLine {
                axis: AxisPos::Left,
                value: 100.0,
                label: Some("Threshold".into()),
                color: Some("muted".into()),
                dashed: true,
            }],
            ..Default::default()
        };
        let pkg = build_ooxml_chart(&spec, 1, &theme).unwrap();
        assert!(pkg.chart_xml.contains("<c:logBase val=\"10\"/>"));
        assert!(pkg.chart_xml.contains("<c:dLbl><c:idx val=\"3\"/>"));
        assert!(pkg.chart_xml.contains("<a:prstDash val=\"dash\"/>"));

        let mut svg_out = String::new();
        render_chart_svg(&spec, 0.0, 0.0, 300.0, 200.0, &theme, &mut svg_out);
        assert!(svg_out.contains("8902"));
        assert!(svg_out.contains("Threshold"));
        assert!(svg_out.contains("stroke-dasharray=\"4,3\""));
    }

    #[test]
    fn builds_combo_chart_with_secondary_axis_and_trendlines() {
        use presentlib_ir::{AxisPos, ChartAxis, SeriesKind, TrendlineKind, TrendlineSpec};
        let theme = Theme::default_theme();
        let spec = ChartSpec {
            kind: ChartKind::Combo,
            categories: vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
            series: vec![
                ChartSeries {
                    name: "Revenue".into(),
                    kind: Some(SeriesKind::Column),
                    values: vec![100.0, 140.0, 180.0, 230.0],
                    trendlines: vec![TrendlineSpec {
                        kind: TrendlineKind::Linear,
                        color: Some("navy".into()),
                        dashed: true,
                        label: Some("Trend".into()),
                        display_eq: true,
                        display_r2: true,
                    }],
                    ..Default::default()
                },
                ChartSeries {
                    name: "Margin %".into(),
                    kind: Some(SeriesKind::Line),
                    secondary_axis: true,
                    values: vec![18.0, 21.0, 24.0, 27.0],
                    ..Default::default()
                },
            ],
            axes: vec![
                ChartAxis {
                    pos: AxisPos::Left,
                    title: Some("Revenue ($M)".into()),
                    ..Default::default()
                },
                ChartAxis {
                    pos: AxisPos::Right,
                    title: Some("Margin (%)".into()),
                    gridlines: false,
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let pkg = build_ooxml_chart(&spec, 1, &theme).unwrap();
        assert!(pkg.chart_xml.contains("<c:barChart>"));
        assert!(pkg.chart_xml.contains("<c:lineChart>"));
        assert!(pkg.chart_xml.contains("<c:axId val=\"1003\"/>"));
        assert!(pkg.chart_xml.contains("<c:axPos val=\"r\"/>"));
        assert!(pkg.chart_xml.contains("<c:trendline>"));
        assert!(pkg.chart_xml.contains("<c:trendlineType val=\"linear\"/>"));
        assert!(pkg.chart_xml.contains("<c:dispRSqr val=\"1\"/>"));
        assert!(pkg.chart_xml.contains("<c:dispEq val=\"1\"/>"));

        let mut svg_out = String::new();
        render_chart_svg(&spec, 0.0, 0.0, 400.0, 220.0, &theme, &mut svg_out);
        assert!(svg_out.contains("<rect "));
        assert!(svg_out.contains("<polyline "));
        assert!(svg_out.contains("stroke-dasharray=\"5,3\""));
    }
}
