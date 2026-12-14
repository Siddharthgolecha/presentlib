use presentlib_charts::{build_ooxml_chart, render_chart_svg};
use presentlib_ir::{
    AxisAutoscale, AxisPos, ChartAxis, ChartKind, ChartSeries, ChartSpec, GridlineDash,
    GridlineStyle, MarkerStyle, PlotArea, SeriesKind, Theme, TickMark, TrendlineKind,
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
