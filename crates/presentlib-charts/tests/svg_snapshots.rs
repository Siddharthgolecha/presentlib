//! Snapshot tests for `render_chart_svg`: every chart kind over several data shapes and sizes.
//!
//! Update the stored output with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-charts`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;

use presentlib_charts::render_chart_svg;
use presentlib_ir::{
    AxisPos, AxisScale, ChartAxis, ChartKind, ChartSeries, ChartSpec, ReferenceLine, SeriesKind,
    Theme, TrendlineKind, TrendlineSpec,
};

const ALL_KINDS: [ChartKind; 15] = [
    ChartKind::Bar,
    ChartKind::Column,
    ChartKind::StackedBar,
    ChartKind::StackedColumn,
    ChartKind::StackedBar100,
    ChartKind::StackedColumn100,
    ChartKind::Line,
    ChartKind::Area,
    ChartKind::StackedArea,
    ChartKind::Pie,
    ChartKind::Doughnut,
    ChartKind::Scatter,
    ChartKind::Bubble,
    ChartKind::Radar,
    ChartKind::Combo,
];

fn series(name: &str, color: Option<&str>, values: &[f64]) -> ChartSeries {
    ChartSeries {
        name: name.into(),
        color: color.map(String::from),
        values: values.to_vec(),
        x_values: (1..=values.len()).map(|i| i as f64 * 1.5).collect(),
        sizes: values.iter().map(|v| v.abs() / 4.0 + 1.0).collect(),
        ..ChartSeries::default()
    }
}

fn spec(kind: ChartKind, categories: &[&str], series: Vec<ChartSeries>) -> ChartSpec {
    ChartSpec {
        kind,
        categories: categories.iter().map(|c| (*c).into()).collect(),
        series,
        ..ChartSpec::default()
    }
}

fn two_series() -> Vec<ChartSeries> {
    vec![
        series("Revenue", Some("primary"), &[12.0, 18.0, 24.0, 31.0]),
        series("Cost", None, &[8.0, 10.0, 13.0, 15.0]),
    ]
}

const CATS: [&str; 4] = ["Q1", "Q2", "Q3", "Q4"];

fn titled_labels(kind: ChartKind) -> ChartSpec {
    let mut titled = spec(kind, &CATS, two_series());
    titled.title = Some("Quarterly <results> & more".into());
    titled.data_labels.visible = true;
    titled
}

fn axes_and_ref_line(kind: ChartKind) -> ChartSpec {
    let mut with_axes = spec(kind, &CATS, two_series());
    with_axes.axes = vec![
        ChartAxis {
            pos: AxisPos::Left,
            title: Some("Amount".into()),
            min: Some(0.0),
            max: Some(40.0),
            ..ChartAxis::default()
        },
        ChartAxis {
            pos: AxisPos::Bottom,
            title: Some("Quarter".into()),
            gridlines: false,
            ..ChartAxis::default()
        },
    ];
    with_axes.ref_lines = vec![ReferenceLine {
        axis: AxisPos::Left,
        value: 20.0,
        label: Some("Target".into()),
        label_size_pt: None,
        color: Some("red".into()),
        dashed: true,
    }];
    with_axes
}

fn log_axis(kind: ChartKind) -> ChartSpec {
    let mut log_axis = spec(
        kind,
        &CATS,
        vec![series("Growth", None, &[1.0, 10.0, 100.0, 1000.0])],
    );
    log_axis.axes = vec![ChartAxis {
        pos: AxisPos::Left,
        scale: AxisScale::Log,
        log_base: Some(10.0),
        ..ChartAxis::default()
    }];
    log_axis
}

fn negatives_no_legend(kind: ChartKind) -> ChartSpec {
    let mut negatives = spec(
        kind,
        &CATS,
        vec![series("Delta", None, &[-5.0, 3.0, -1.5, 8.0])],
    );
    negatives.legend.visible = false;
    negatives
}

fn trendlines(kind: ChartKind) -> ChartSpec {
    let mut trend = spec(kind, &CATS, two_series());
    trend.series[0].trendlines = vec![
        TrendlineSpec {
            kind: TrendlineKind::Linear,
            color: Some("navy".into()),
            dashed: true,
            label: Some("fit".into()),
            display_eq: true,
            display_r2: true,
        },
        TrendlineSpec {
            kind: TrendlineKind::Polynomial(2),
            color: None,
            dashed: false,
            label: None,
            display_eq: false,
            display_r2: false,
        },
        TrendlineSpec {
            kind: TrendlineKind::MovingAverage(2),
            color: None,
            dashed: true,
            label: None,
            display_eq: false,
            display_r2: false,
        },
    ];
    trend
}

fn dual_axis(kind: ChartKind) -> ChartSpec {
    let mut dual = spec(kind, &CATS, two_series());
    dual.series[0].kind = Some(SeriesKind::Column);
    dual.series[1].kind = Some(SeriesKind::Line);
    dual.series[1].secondary_axis = true;
    dual.axes = vec![
        ChartAxis::default(),
        ChartAxis {
            pos: AxisPos::Right,
            gridlines: false,
            title: Some("Margin".into()),
            ..ChartAxis::default()
        },
    ];
    dual
}

fn fractional_values(kind: ChartKind) -> ChartSpec {
    let mut fractional = spec(
        kind,
        &CATS,
        vec![
            series("Rate", Some("teal"), &[0.04, 0.37, 2.3, 12.34]),
            series("Share", None, &[0.125, 0.5, 0.875, 1.3]),
        ],
    );
    fractional.data_labels.visible = true;
    fractional.series[0].show_values = Some(true);
    fractional
}

/// Named data shapes applied to every chart kind.
fn data_shapes(kind: ChartKind) -> Vec<(&'static str, ChartSpec)> {
    vec![
        ("two_series", spec(kind, &CATS, two_series())),
        ("fractional_values", fractional_values(kind)),
        ("titled_labels", titled_labels(kind)),
        ("axes_and_ref_line", axes_and_ref_line(kind)),
        ("log_axis", log_axis(kind)),
        ("negatives_no_legend", negatives_no_legend(kind)),
        ("trendlines", trendlines(kind)),
        ("dual_axis", dual_axis(kind)),
        (
            "single_point",
            spec(kind, &["Only"], vec![series("One", None, &[7.0])]),
        ),
        ("empty", spec(kind, &[], vec![])),
    ]
}

#[test]
fn every_chart_kind_renders_the_same_svg() {
    let theme = Theme::default_theme();
    let sizes = [(0.0, 0.0, 400.0, 300.0), (20.0, 10.0, 160.0, 120.0)];
    let mut log = String::new();
    for kind in ALL_KINDS {
        for (shape, chart) in data_shapes(kind) {
            for (x, y, w, h) in sizes {
                let mut svg = String::new();
                render_chart_svg(&chart, x, y, w, h, &theme, &mut svg);
                writeln!(log, "=== {kind:?} / {shape} / {w}x{h} @ ({x},{y})").unwrap();
                log.push_str(&svg);
                log.push('\n');
            }
        }
    }
    snapshot::assert_snapshot("chart_svg_all_kinds", &log);
}
