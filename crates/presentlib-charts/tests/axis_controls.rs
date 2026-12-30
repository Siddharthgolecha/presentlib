use presentlib_charts::{build_ooxml_chart, render_chart_svg};
use presentlib_ir::{
    AxisAutoscale, AxisPos, ChartAxis, ChartKind, ChartLegend, ChartSeries, ChartSpec,
    GridlineDash, GridlineStyle, MarkerStyle, PlotArea, SeriesKind, Theme, TickMark, TrendlineKind,
    TrendlineSpec,
};

#[test]
fn axis_controls_apply_to_both_ooxml_and_svg() {
    let spec = ChartSpec {
        kind: ChartKind::Column,
        categories: vec!["Q1".into(), "Q2".into(), "Q3".into()],
        series: vec![ChartSeries {
            name: "Revenue".into(),
            values: vec![12.0, 28.0, 44.0],
            ..Default::default()
        }],
        axes: vec![ChartAxis {
            pos: AxisPos::Left,
            min: Some(0.0),
            max: Some(50.0),
            major_unit: Some(10.0),
            minor_unit: Some(5.0),
            major_tick_mark: Some(TickMark::Cross),
            minor_tick_mark: Some(TickMark::Inside),
            major_gridlines: Some(true),
            minor_gridlines: Some(true),
            gridline_style: Some(GridlineStyle {
                color: Some("#CBD5E1".into()),
                width_pt: Some(1.0),
                dash: Some(GridlineDash::Dashed),
            }),
            minor_gridline_style: Some(GridlineStyle {
                color: Some("#E2E8F0".into()),
                width_pt: Some(0.5),
                dash: Some(GridlineDash::Dotted),
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    let theme = Theme::default_theme();
    let pkg = build_ooxml_chart(&spec, 1, &theme).expect("ooxml chart");
    assert!(pkg.chart_xml.contains("<c:majorUnit val=\"10\"/>"));
    assert!(pkg.chart_xml.contains("<c:minorUnit val=\"5\"/>"));
    assert!(pkg.chart_xml.contains("<c:majorTickMark val=\"cross\"/>"));
    assert!(pkg.chart_xml.contains("<c:minorTickMark val=\"in\"/>"));
    assert!(pkg.chart_xml.contains("<c:majorGridlines>"));
    assert!(pkg.chart_xml.contains("<c:minorGridlines>"));
    assert!(pkg.chart_xml.contains("val=\"CBD5E1\""));
    assert!(pkg.chart_xml.contains("<a:prstDash val=\"dash\"/>"));
    assert!(pkg.chart_xml.contains("<a:prstDash val=\"sysDot\"/>"));

    let mut svg = String::new();
    render_chart_svg(&spec, 0.0, 0.0, 400.0, 240.0, &theme, &mut svg);
    assert!(svg.to_ascii_lowercase().contains("stroke=\"#cbd5e1\""));
    assert!(svg.contains("stroke-dasharray=\"4 3\""));
    assert!(svg.contains("stroke-dasharray=\"1.5 2\""));
}

#[test]
fn autoscale_auto_omits_unauthored_bounds_for_powerpoint_edit_data() {
    let spec = ChartSpec {
        kind: ChartKind::Column,
        categories: vec!["A".into(), "B".into()],
        series: vec![ChartSeries {
            name: "Sales".into(),
            values: vec![10.0, 35.0],
            ..Default::default()
        }],
        axes: vec![ChartAxis {
            pos: AxisPos::Left,
            autoscale: AxisAutoscale::Auto,
            ..Default::default()
        }],
        ..Default::default()
    };
    let theme = Theme::default_theme();
    let pkg = build_ooxml_chart(&spec, 1, &theme).expect("ooxml chart");
    assert!(!pkg.chart_xml.contains("<c:min "));
    assert!(!pkg.chart_xml.contains("<c:max "));
    assert!(!pkg.chart_xml.contains("<c:majorUnit "));
    assert!(!pkg.chart_xml.contains("<c:minorUnit "));
}

#[test]
fn horizontal_bar_labels_sit_outside_and_combo_legend_includes_trendline() {
    let theme = Theme::default_theme();
    let bar_spec = ChartSpec {
        kind: ChartKind::Bar,
        categories: vec!["Alpha".into(), "Beta".into()],
        series: vec![ChartSeries {
            name: "Score".into(),
            values: vec![42.0, 88.0],
            show_values: Some(true),
            ..Default::default()
        }],
        plot_area: Some(PlotArea {
            x: 0.25,
            y: 0.1,
            w: 0.65,
            h: 0.75,
        }),
        ..Default::default()
    };
    let mut bar_svg = String::new();
    render_chart_svg(&bar_spec, 0.0, 0.0, 420.0, 220.0, &theme, &mut bar_svg);
    assert!(bar_svg.contains("text-anchor=\"start\""));
    assert!(bar_svg.contains(">42<"));

    let combo_spec = ChartSpec {
        kind: ChartKind::Combo,
        categories: vec!["Q1".into(), "Q2".into(), "Q3".into()],
        series: vec![
            ChartSeries {
                name: "Actual".into(),
                values: vec![10.0, 20.0, 30.0],
                kind: Some(SeriesKind::Column),
                ..Default::default()
            },
            ChartSeries {
                name: "Target".into(),
                values: vec![12.0, 18.0, 28.0],
                kind: Some(SeriesKind::Line),
                marker: Some(MarkerStyle::Diamond),
                trendlines: vec![TrendlineSpec {
                    kind: TrendlineKind::Linear,
                    color: Some("#EF4444".into()),
                    dashed: true,
                    label: Some("Linear Trend".into()),
                    display_eq: false,
                    display_r2: false,
                }],
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    let combo_pkg = build_ooxml_chart(&combo_spec, 1, &theme).expect("combo ooxml");
    assert!(combo_pkg.chart_xml.contains("<c:symbol val=\"diamond\"/>"));
    let mut combo_svg = String::new();
    render_chart_svg(&combo_spec, 0.0, 0.0, 420.0, 240.0, &theme, &mut combo_svg);
    assert!(combo_svg.contains("Linear Trend"));
}

fn svg_coord(element: &str, attr: &str) -> f32 {
    element
        .split_once(&format!(" {attr}=\""))
        .unwrap()
        .1
        .split_once('"')
        .unwrap()
        .0
        .parse()
        .unwrap()
}

#[test]
fn authored_plot_fractions_are_relative_to_the_full_chart() {
    let mut spec = ChartSpec {
        kind: ChartKind::Column,
        categories: vec!["A".into(), "B".into()],
        series: vec![
            ChartSeries {
                name: "One".into(),
                color: Some("#F00000".into()),
                values: vec![1.0, 2.0],
                ..Default::default()
            },
            ChartSeries {
                name: "Two".into(),
                values: vec![2.0, 1.0],
                ..Default::default()
            },
        ],
        plot_area: Some(PlotArea {
            x: 0.1,
            y: 0.1,
            w: 0.7,
            h: 0.6,
        }),
        ..Default::default()
    };
    let theme = Theme::default_theme();
    let render = |spec: &ChartSpec| {
        let mut svg = String::new();
        render_chart_svg(spec, 10.0, 20.0, 400.0, 200.0, &theme, &mut svg);
        // Only the actual columns, whose width exceeds the legend swatch.
        svg.lines()
            .filter(|line| line.contains("<rect") && line.contains("#f00000"))
            .filter(|line| svg_coord(line, "width") > 10.0)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    spec.legend.visible = false;
    let bare = render(&spec);
    assert_eq!(bare.len(), 2);
    spec.title = Some("Header".into());
    spec.legend.visible = true;
    spec.legend.pos = presentlib_ir::LegendPos::Top;
    assert_eq!(render(&spec), bare);
}

#[test]
fn dashed_category_reference_uses_one_segment_and_keeps_authored_gaps() {
    let mut spec = ChartSpec {
        kind: ChartKind::Line,
        categories: (0..6).map(|x| x.to_string()).collect(),
        series: vec![ChartSeries {
            values: vec![1.0, 2.0, 3.0, 2.0, 4.0, 5.0],
            ..Default::default()
        }],
        ref_lines: vec![presentlib_ir::ReferenceLine {
            axis: AxisPos::Left,
            value: 3.0,
            label: Some("Reference".into()),
            label_size_pt: None,
            color: None,
            dashed: true,
        }],
        ..Default::default()
    };
    let theme = Theme::default_theme();
    let pkg = build_ooxml_chart(&spec, 1, &theme).unwrap();
    let values = pkg
        .chart_xml
        .split_once("<c:numLit>")
        .unwrap()
        .1
        .split_once("</c:numLit>")
        .unwrap()
        .0;
    assert_eq!(values.matches("<c:pt idx=").count(), 2);
    assert!(values.contains("<c:pt idx=\"0\">") && values.contains("<c:pt idx=\"5\">"));
    assert!(pkg.chart_xml.contains("<c:dispBlanksAs val=\"span\"/>"));
    assert!(pkg.drawing_xml.is_none());

    spec.series[0].values[2] = f64::NAN;
    let pkg = build_ooxml_chart(&spec, 1, &theme).unwrap();
    assert!(!pkg.chart_xml.contains("<c:numLit>"));
    assert!(pkg.chart_xml.contains("<c:dispBlanksAs val=\"gap\"/>"));
    let drawing = pkg.drawing_xml.unwrap();
    assert_eq!(drawing.matches("<cdr:cxnSp>").count(), 1);
    assert!(drawing.contains("<a:prstDash val=\"dash\"/>"));
}

#[test]
fn preview_gap_is_measured_in_bar_widths() {
    let theme = Theme::default_theme();
    for (kind, dimension, bars) in [
        (ChartKind::Column, "width", 2.0),
        (ChartKind::Bar, "height", 2.0),
        (ChartKind::StackedColumn, "width", 1.0),
        (ChartKind::StackedBar100, "height", 1.0),
        (ChartKind::Combo, "width", 1.0),
    ] {
        let mut spec = ChartSpec {
            kind,
            categories: vec!["A".into(), "B".into()],
            legend: ChartLegend {
                visible: false,
                ..Default::default()
            },
            series: vec![
                ChartSeries {
                    color: Some("#123456".into()),
                    values: vec![1.0, 2.0],
                    kind: (kind == ChartKind::Combo).then_some(SeriesKind::Column),
                    ..Default::default()
                },
                ChartSeries {
                    values: vec![2.0, 1.0],
                    kind: (kind == ChartKind::Combo).then_some(SeriesKind::Line),
                    ..Default::default()
                },
            ],
            ..Default::default()
        };
        let [wide, narrow, max_gap, clamped] = [20, 400, 500, 900].map(|gap| {
            spec.gap_width = gap;
            let mut svg = String::new();
            render_chart_svg(&spec, 0.0, 0.0, 400.0, 240.0, &theme, &mut svg);
            let mark = svg
                .lines()
                .find(|line| {
                    line.trim_start().starts_with("<rect") && line.contains("fill=\"#123456\"")
                })
                .unwrap();
            svg_coord(mark, dimension)
        });
        let expected_ratio = (bars + 4.0) / (bars + 0.2);
        assert!((wide / narrow - expected_ratio).abs() < 0.01, "{kind:?}");
        assert_eq!(max_gap, clamped, "{kind:?}");
    }
}

#[test]
fn horizontal_reference_label_reserves_room_above_the_plot() {
    let theme = Theme::default_theme();
    let spec = ChartSpec {
        kind: ChartKind::Bar,
        gap_width: 0,
        categories: vec!["A".into()],
        series: vec![ChartSeries {
            values: vec![2.0],
            ..Default::default()
        }],
        ref_lines: vec![presentlib_ir::ReferenceLine {
            axis: AxisPos::Bottom,
            value: 1.0,
            label: Some("Reference".into()),
            label_size_pt: None,
            color: None,
            dashed: true,
        }],
        ..Default::default()
    };
    let mut svg = String::new();
    render_chart_svg(&spec, 0.0, 20.0, 260.0, 120.0, &theme, &mut svg);
    let line = svg
        .lines()
        .find(|line| line.contains("chart-reference-line"))
        .unwrap();
    let label = svg
        .lines()
        .find(|line| line.contains(">Reference<"))
        .unwrap();
    let label_y = svg_coord(label, "y");
    assert!(label_y >= 28.5 && label_y < svg_coord(line, "y1"), "{svg}");
    assert_eq!(svg_coord(line, "y2"), 114.8);
}
