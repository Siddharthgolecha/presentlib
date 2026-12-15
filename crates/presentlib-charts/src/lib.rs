//! Dedicated chart library for presentlib: unified OOXML `<c:chartSpace>`, embedded `.xlsx`
//! workbooks (for native PowerPoint "Edit Data"), and matching vector SVG renderers across all
//! 14 standard PowerPoint chart kinds.

mod axis;
mod chartex;
mod math;
mod ooxml;
mod svg;
mod xlsx;

pub use chartex::{build_chartex_styles, build_ooxml_chartex, render_chartex_svg};
pub use ooxml::build_ooxml_chart;
pub use svg::{
    ChartCalloutGeometry, chart_callout_geometry, render_animated_chart_svg, render_chart_svg,
};
pub use xlsx::build_chart_xlsx;

use presentlib_ir::{ChartSeries, ChartSpec, Color, Theme};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChartError {
    #[error("invalid ChartEx data: {0}")]
    InvalidChartEx(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("invalid chart feature input: {0}")]
    InvalidInput(String),
}

/// Complete OOXML chart payload ready to embed in a `.pptx` archive.
#[derive(Debug, Clone)]
pub struct ChartPackage {
    pub chart_xml: String,
    pub chart_rels_xml: String,
    pub xlsx_bytes: Vec<u8>,
}

/// Bubble size used when a series defines none for a point.
pub(crate) const DEFAULT_BUBBLE_SIZE: f32 = 10.0;

/// Display name of series `idx`, falling back to `Series N`.
pub(crate) fn series_name(s: &ChartSeries, idx: usize) -> String {
    if s.name.is_empty() {
        format!("Series {}", idx + 1)
    } else {
        s.name.clone()
    }
}

/// Label of category `idx`, falling back to `Item N`.
pub(crate) fn category_label(categories: &[String], idx: usize) -> String {
    categories
        .get(idx)
        .cloned()
        .unwrap_or_else(|| format!("Item {}", idx + 1))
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
    use std::io::{Cursor, Read};

    use presentlib_ir::{
        ChartKind, ChartSeries, ChartSpec, ErrorBarKind, ErrorBars, SeriesKind, Theme,
    };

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
    fn emits_native_custom_error_bars_and_category_data_table() {
        let spec = ChartSpec {
            kind: ChartKind::Column,
            categories: vec!["A".into(), "B".into()],
            data_table: true,
            series: vec![ChartSeries {
                name: "Measured".into(),
                values: vec![10.0, 12.0],
                error_bars: Some(ErrorBars {
                    kind: ErrorBarKind::Custom {
                        plus: vec![1.0, 2.0],
                        minus: vec![0.5, 1.5],
                    },
                    both_directions: true,
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        let pkg = build_ooxml_chart(&spec, 1, &Theme::default_theme()).unwrap();
        assert!(pkg.chart_xml.contains("<c:errBars>"));
        assert!(pkg.chart_xml.contains("<c:errValType val=\"cust\"/>"));
        assert!(pkg.chart_xml.contains("<c:plus><c:numRef>"));
        assert!(pkg.chart_xml.contains("<c:f>Sheet1!$C$2:$C$3</c:f>"));
        assert!(pkg.chart_xml.contains("<c:f>Sheet1!$D$2:$D$3</c:f>"));
        let table_pos = pkg.chart_xml.find("<c:dTable>").unwrap();
        for axis in ["</c:catAx>", "</c:valAx>"] {
            assert!(pkg.chart_xml.find(axis).unwrap() < table_pos);
        }
        let mut book = zip::ZipArchive::new(Cursor::new(pkg.xlsx_bytes)).unwrap();
        let mut sheet = String::new();
        book.by_name("xl/worksheets/sheet1.xml")
            .unwrap()
            .read_to_string(&mut sheet)
            .unwrap();
        assert!(sheet.contains("C2\"><v>1</v>"));
        assert!(sheet.contains("D3\"><v>1.5</v>"));
    }

    #[test]
    fn rejects_chart_data_tables_with_combo_series_or_axes() {
        let mut spec = ChartSpec {
            kind: ChartKind::Column,
            categories: vec!["A".into(), "B".into()],
            series: vec![ChartSeries {
                values: vec![2.0, 3.0],
                ..Default::default()
            }],
            data_table: true,
            ..Default::default()
        };
        let theme = Theme::default_theme();
        for (kind, series_kind, secondary_axis) in [
            (ChartKind::Column, None, true),
            (ChartKind::Column, Some(SeriesKind::Line), false),
            (ChartKind::Combo, None, false),
        ] {
            spec.kind = kind;
            spec.series[0].kind = series_kind;
            spec.series[0].secondary_axis = secondary_axis;
            assert!(matches!(
                build_ooxml_chart(&spec, 1, &theme),
                Err(ChartError::InvalidInput(message)) if message.contains("data-table is unsupported on combo charts")
            ));
        }
    }

    #[test]
    fn rejects_malformed_custom_errors_and_unsupported_error_bar_kinds() {
        let mut spec = ChartSpec {
            kind: ChartKind::Column,
            series: vec![ChartSeries {
                values: vec![2.0, 3.0],
                error_bars: Some(ErrorBars {
                    kind: ErrorBarKind::Custom {
                        plus: vec![0.5],
                        minus: vec![0.5, 0.5],
                    },
                    both_directions: true,
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert!(matches!(
            build_ooxml_chart(&spec, 1, &Theme::default_theme()),
            Err(ChartError::InvalidInput(_))
        ));
        spec.kind = ChartKind::Pie;
        assert!(matches!(
            build_ooxml_chart(&spec, 1, &Theme::default_theme()),
            Err(ChartError::InvalidInput(_))
        ));
    }

    #[test]
    fn svg_draws_error_bars_and_reserves_a_data_table() {
        let spec = ChartSpec {
            kind: ChartKind::Column,
            categories: vec!["Alpha".into(), "Beta".into()],
            data_table: true,
            series: vec![ChartSeries {
                name: "Samples".into(),
                values: vec![8.0, 12.0],
                error_bars: Some(ErrorBars {
                    kind: ErrorBarKind::Fixed { value: 2.0 },
                    both_directions: true,
                }),
                ..Default::default()
            }],
            ..Default::default()
        };
        let svg = svg_of(&spec);
        assert!(svg.contains("class=\"chart-error-bar\""));
        assert!(svg.contains("class=\"chart-data-table\""));
        assert!(svg.contains(">Alpha</text>"));
        assert!(svg.contains(">Samples</text>"));
        assert!(svg.contains(">12</text>"));
    }

    #[test]
    fn svg_error_bars_cover_fixed_percentage_and_custom_values() {
        let mut spec = ChartSpec {
            kind: ChartKind::Line,
            categories: vec!["A".into(), "B".into()],
            series: vec![ChartSeries {
                name: "Observed".into(),
                values: vec![8.0, 12.0],
                ..Default::default()
            }],
            ..Default::default()
        };
        for kind in [
            ErrorBarKind::Fixed { value: 1.0 },
            ErrorBarKind::Percentage { value: 10.0 },
            ErrorBarKind::Custom {
                plus: vec![1.0, 2.0],
                minus: vec![0.5, 1.0],
            },
        ] {
            spec.series[0].error_bars = Some(ErrorBars {
                kind,
                both_directions: true,
            });
            let svg = svg_of(&spec);
            assert_eq!(svg.matches("class=\"chart-error-bar\"").count(), 2);
        }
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

    fn two_series_spec(kind: ChartKind) -> ChartSpec {
        let series = |name: &str, values: Vec<f32>| ChartSeries {
            name: name.into(),
            values,
            ..Default::default()
        };
        ChartSpec {
            kind,
            categories: vec!["Q1".into(), "Q2".into()],
            series: vec![
                series("Revenue", vec![10.0, 20.0]),
                series("Cost", vec![5.0, 8.0]),
            ],
            ..Default::default()
        }
    }

    fn svg_of(spec: &ChartSpec) -> String {
        let mut out = String::new();
        render_chart_svg(
            spec,
            0.0,
            0.0,
            400.0,
            300.0,
            &Theme::default_theme(),
            &mut out,
        );
        out
    }

    /// Value of the first `y="…"` attribute of the `<text>` element that contains `needle`.
    fn text_y(svg: &str, needle: &str) -> f32 {
        let line = svg
            .lines()
            .find(|l| l.contains("<text ") && l.contains(&format!(">{needle}</text>")))
            .unwrap_or_else(|| panic!("no <text> element for {needle}"));
        let after = line.split(" y=\"").nth(1).expect("y attribute");
        after.split('"').next().unwrap().parse().unwrap()
    }

    #[test]
    fn legend_lists_every_series_when_there_are_several() {
        let svg = svg_of(&two_series_spec(ChartKind::Column));
        assert!(svg.contains(">Revenue</text>"));
        assert!(svg.contains(">Cost</text>"));
    }

    #[test]
    fn legend_is_omitted_for_a_single_series_or_when_hidden() {
        let mut one = two_series_spec(ChartKind::Column);
        one.series.truncate(1);
        assert!(!svg_of(&one).contains(">Revenue</text>"));

        let mut hidden = two_series_spec(ChartKind::Column);
        hidden.legend.visible = false;
        assert!(!svg_of(&hidden).contains(">Revenue</text>"));
    }

    #[test]
    fn pie_legend_lists_the_categories() {
        let mut spec = two_series_spec(ChartKind::Pie);
        spec.series.truncate(1);
        let svg = svg_of(&spec);
        assert!(svg.contains(">Q1</text>"));
        assert!(svg.contains(">Q2</text>"));
    }

    #[test]
    fn legend_position_moves_the_entries() {
        use presentlib_ir::LegendPos;
        let mut spec = two_series_spec(ChartKind::Column);
        spec.legend.pos = LegendPos::Top;
        let top = text_y(&svg_of(&spec), "Revenue");
        spec.legend.pos = LegendPos::Bottom;
        let bottom = text_y(&svg_of(&spec), "Revenue");
        assert!(top < 30.0, "top legend at {top}");
        assert!(bottom > 270.0, "bottom legend at {bottom}");
    }

    #[test]
    fn legend_shrinks_the_plot() {
        let mut spec = two_series_spec(ChartKind::Column);
        spec.legend.visible = false;
        let without = text_y(&svg_of(&spec), "Q1");
        spec.legend.visible = true;
        let with = text_y(&svg_of(&spec), "Q1");
        assert!(with < without, "{with} should sit above {without}");
    }

    #[test]
    fn column_value_labels_follow_the_data_label_setting() {
        // 17 and 9 are not on the axis (0, 5, 10, 15, 20), so any `>17<` is a data label.
        let mut spec = two_series_spec(ChartKind::Column);
        spec.series[0].values = vec![9.0, 17.0];
        spec.series[1].values = vec![1.0, 20.0];
        assert!(!svg_of(&spec).contains(">17</text>"));
        spec.data_labels.visible = true;
        assert!(svg_of(&spec).contains(">17</text>"));
        spec.data_labels.visible = false;
        spec.series[0].label_points = vec![1];
        let svg = svg_of(&spec);
        assert!(svg.contains(">17</text>"));
        assert!(!svg.contains(">9</text>"));
    }

    #[test]
    fn value_axis_gets_numbers_and_a_title() {
        use presentlib_ir::{AxisPos, ChartAxis};
        let mut spec = two_series_spec(ChartKind::Column);
        spec.axes = vec![ChartAxis {
            pos: AxisPos::Left,
            title: Some("Amount".into()),
            ..Default::default()
        }];
        let svg = svg_of(&spec);
        assert!(svg.contains(">Amount</text>"));
        assert!(svg.contains(">20</text>"), "axis maximum is labelled");
        assert!(svg.contains(">10</text>"), "axis midpoint is labelled");
    }

    #[test]
    fn hidden_axis_has_no_numbers() {
        use presentlib_ir::{AxisPos, ChartAxis};
        let mut spec = two_series_spec(ChartKind::Column);
        spec.axes = vec![ChartAxis {
            pos: AxisPos::Left,
            visible: false,
            ..Default::default()
        }];
        assert!(!svg_of(&spec).contains(">20</text>"));
    }

    #[test]
    fn hundred_percent_stack_is_labelled_in_percent() {
        let svg = svg_of(&two_series_spec(ChartKind::StackedColumn100));
        assert!(svg.contains(">100%</text>"));
        assert!(svg.contains(">50%</text>"));
    }

    #[test]
    fn horizontal_bars_number_the_bottom_axis() {
        let svg = svg_of(&two_series_spec(ChartKind::Bar));
        assert!(svg.contains(">20</text>"));
        assert!(svg.contains(">10</text>"));
        assert!(text_y(&svg, "Q1") > text_y(&svg, "Q2"));
    }

    #[test]
    fn stacked_area_uses_cumulative_values_on_each_side_of_zero() {
        let mut spec = two_series_spec(ChartKind::StackedArea);
        spec.series[0].values[0] = -10.0;
        spec.series[1].values[0] = -5.0;
        let svg = svg_of(&spec);
        assert!(svg.contains(">30</text>"));
        assert!(svg.contains(">-20</text>"));
        assert_eq!(svg.matches("<polygon").count(), 2);
    }

    #[test]
    fn native_chart_and_preview_share_gridlines_ticks_and_axis_bounds() {
        use presentlib_ir::{AxisPos, ChartAxis};

        let mut spec = two_series_spec(ChartKind::Column);
        spec.series[0].values = vec![12.0, 38.0];
        let chart = build_ooxml_chart(&spec, 1, &Theme::default_theme())
            .unwrap()
            .chart_xml;
        let svg = svg_of(&spec);
        for xml in [
            "<c:min val=\"0\"/>",
            "<c:max val=\"40\"/>",
            "<c:majorUnit val=\"10\"/>",
            "<c:minorUnit val=\"2\"/>",
            "<c:majorTickMark val=\"out\"/>",
            "<c:minorTickMark val=\"out\"/>",
            "<c:majorGridlines>",
        ] {
            assert!(chart.contains(xml), "missing {xml}");
        }
        assert!(svg.contains(">40</text>"));
        assert!(svg.contains(">30</text>"));
        assert!(!svg.contains(">38</text>"));

        spec.axes = vec![ChartAxis {
            pos: AxisPos::Left,
            gridlines: false,
            ..Default::default()
        }];
        let chart = build_ooxml_chart(&spec, 1, &Theme::default_theme())
            .unwrap()
            .chart_xml;
        let no_grid = svg_of(&spec);
        assert!(!chart.contains("c:majorGridlines"));
        assert_eq!(
            svg.matches("<line ").count(),
            no_grid.matches("<line ").count() + 5
        );
        assert!(no_grid.contains(">40</text>"));
    }

    #[test]
    fn emits_native_chartex_layouts_with_editable_workbook_and_totals() {
        use presentlib_ir::{ChartExEntry, ChartExKind, ChartExSpec};
        for kind in [
            ChartExKind::Waterfall,
            ChartExKind::Funnel,
            ChartExKind::Treemap,
        ] {
            let cx = ChartExSpec {
                kind,
                entries: vec![
                    ChartExEntry {
                        label: "Start".into(),
                        value: 12.0,
                        total: true,
                        path: if kind == ChartExKind::Treemap {
                            vec!["Parent".into(), "Start".into()]
                        } else {
                            Vec::new()
                        },
                    },
                    ChartExEntry {
                        label: "Change".into(),
                        value: if kind == ChartExKind::Waterfall {
                            -3.0
                        } else {
                            3.0
                        },
                        total: false,
                        path: if kind == ChartExKind::Treemap {
                            vec!["Parent".into(), "Change".into()]
                        } else {
                            Vec::new()
                        },
                    },
                ],
            };
            let pkg = build_ooxml_chartex(&cx, 3, Some("Quarterly")).unwrap();
            assert!(
                pkg.chart_xml.contains(
                    "xmlns:cx=\"http://schemas.microsoft.com/office/drawing/2014/chartex\""
                )
            );
            assert!(pkg.chart_xml.contains(&format!(
                "layoutId=\"{}\"",
                match kind {
                    ChartExKind::Waterfall => "waterfall",
                    ChartExKind::Funnel => "funnel",
                    ChartExKind::Treemap => "treemap",
                }
            )));
            if kind == ChartExKind::Waterfall {
                assert!(
                    pkg.chart_xml
                        .contains("<cx:subtotals><cx:idx val=\"0\"/></cx:subtotals>")
                );
            }
            assert!(pkg.chart_xml.contains("<cx:pt idx=\"0\">Start</cx:pt>"));
            assert!(pkg.chart_xml.contains("<cx:v>Quarterly</cx:v>"));
            if kind == ChartExKind::Treemap {
                assert!(pkg.chart_xml.contains("<cx:f>Sheet1!$A$2:$B$3</cx:f>"));
                assert!(pkg.chart_xml.contains("<cx:f>Sheet1!$C$2:$C$3</cx:f>"));
            } else {
                assert!(
                    pkg.chart_xml.contains("<cx:f>Sheet1!$A$2:$A$3</cx:f>"),
                    "{}",
                    pkg.chart_xml
                );
                assert!(pkg.chart_xml.contains("<cx:f>Sheet1!$B$2:$B$3</cx:f>"));
            }
            assert!(pkg.chart_rels_xml.contains("../embeddings/chart3.xlsx"));
            let mut archive = zip::ZipArchive::new(Cursor::new(pkg.xlsx_bytes)).unwrap();
            let mut sheet = String::new();
            archive
                .by_name("xl/worksheets/sheet1.xml")
                .unwrap()
                .read_to_string(&mut sheet)
                .unwrap();
            assert!(sheet.contains("<v>12</v>"));
            if kind == ChartExKind::Treemap {
                assert!(sheet.contains("Parent") && sheet.contains("Start"));
            }
            let mut svg = String::new();
            render_chartex_svg(
                &cx,
                0.0,
                0.0,
                320.0,
                180.0,
                &Theme::default_theme(),
                &mut svg,
            );
            assert!(svg.contains("<rect") && svg.contains("Start"));
        }
    }
}
