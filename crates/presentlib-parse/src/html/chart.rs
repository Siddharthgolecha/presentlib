use presentlib_ir::{
    AxisAutoscale, AxisPos, AxisScale, ChartAxis, ChartCallout, ChartExEntry, ChartExKind,
    ChartExQuartileMethod, ChartExSpec, ChartKind, ChartLegend, ChartSeries, ChartSpec, DataLabels,
    ErrorBarDirection, ErrorBarKind, ErrorBars, GridlineDash, GridlineStyle, LegendPos,
    MarkerStyle, PlotArea, RawElement as Element, RawNode as DomNode, ReferenceLine, SeriesKind,
    TickMark, TrendlineKind, TrendlineSpec,
};

use super::inline::collect_plain_text;
use super::util::parse_str_list;

const DEFAULT_DOUGHNUT_HOLE_PCT: u32 = 65;
const DOUGHNUT_HOLE_PCT_RANGE: (u32, u32) = (10, 90);
const DEFAULT_GAP_WIDTH: u32 = 80;
const MAX_SUNBURST_ITEMS: usize = 4096;
const DEFAULT_PLOT_AREA: PlotArea = PlotArea {
    x: 0.08,
    y: 0.08,
    w: 0.84,
    h: 0.82,
};

/// Attribute that defaults to true and is only false when explicitly `"false"`.
fn attr_not_false(el: &Element, key: &str) -> Option<bool> {
    el.attrs.get(key).map(|v| !v.eq_ignore_ascii_case("false"))
}

/// Attribute that defaults to false and is true when present-and-empty or `"true"`.
fn attr_true(el: &Element, key: &str) -> Option<bool> {
    el.attrs
        .get(key)
        .map(|v| v.is_empty() || v.eq_ignore_ascii_case("true"))
}

fn parse_chart_values(raw: &str) -> Vec<f64> {
    raw.split(',')
        .filter_map(|value| value.trim().parse().ok())
        .collect()
}

fn attr_f32(el: &Element, key: &str) -> Option<f32> {
    el.attrs.get(key).and_then(|v| v.parse::<f32>().ok())
}

fn attr_str<'a>(el: &'a Element, key: &str) -> &'a str {
    el.attrs.get(key).map(|s| s.as_str()).unwrap_or("")
}

fn attr_lowercase(el: &Element, key: &str) -> Option<String> {
    el.attrs.get(key).map(|s| s.to_ascii_lowercase())
}

pub(super) fn parse_chart_spec(el: &Element) -> Result<ChartSpec, crate::ParseError> {
    let mut spec = parse_chart_attributes(el);

    if let Some(kind) = parse_chart_ex_kind(el) {
        if !el.attrs.contains_key("show-values") {
            spec.data_labels.visible = matches!(kind, ChartExKind::Waterfall | ChartExKind::Funnel);
        }
        spec.chart_ex = Some(ChartExSpec {
            kind,
            entries: if kind == ChartExKind::Sunburst {
                analyze_sunburst_items(el).entries
            } else {
                Vec::new()
            },
            bin_width: el
                .attrs
                .get("bin-width")
                .and_then(|value| value.parse().ok()),
            quartile_method: match el.attrs.get("quartile-method").map(String::as_str) {
                Some("exclusive") => ChartExQuartileMethod::Exclusive,
                _ => ChartExQuartileMethod::Inclusive,
            },
        });
    }

    for child in &el.children {
        let DomNode::Element(entry_el) = child else {
            continue;
        };
        if let Some(cx) = spec.chart_ex.as_mut() {
            if entry_el.tag == "item" || entry_el.tag == "entry" {
                if cx.kind != ChartExKind::Sunburst {
                    cx.entries.push(parse_chart_ex_entry(entry_el));
                }
                continue;
            }
            if entry_el.tag == "categories" {
                continue;
            }
        }
        apply_chart_child(&mut spec, entry_el)?;
    }

    apply_values_shorthand(&mut spec, el);
    fill_chart_ex_entries_from_values(&mut spec, el);
    Ok(spec)
}

fn parse_chart_ex_kind(el: &Element) -> Option<ChartExKind> {
    chart_kind_attribute(el).and_then(|(_, kind)| parse_chart_ex_name(kind))
}

pub(super) fn chart_kind_attribute(el: &Element) -> Option<(&'static str, &str)> {
    super::util::first_attribute(el, &["kind", "chart-type"])
}

pub(super) fn parse_chart_ex_name(kind: &str) -> Option<ChartExKind> {
    match kind.to_ascii_lowercase().as_str() {
        "waterfall" => Some(ChartExKind::Waterfall),
        "funnel" => Some(ChartExKind::Funnel),
        "treemap" => Some(ChartExKind::Treemap),
        "histogram" => Some(ChartExKind::Histogram),
        "box-whisker" | "box_whisker" | "boxwhisker" => Some(ChartExKind::BoxWhisker),
        "sunburst" => Some(ChartExKind::Sunburst),
        _ => None,
    }
}

fn parse_chart_ex_entry(entry_el: &Element) -> ChartExEntry {
    let value = entry_el
        .attrs
        .get("value")
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(f64::NAN);
    let path = entry_el
        .attrs
        .get("path")
        .map(|p| {
            p.split('/')
                .take(presentlib_ir::MAX_TREEMAP_DEPTH + 1)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    ChartExEntry {
        label: entry_el
            .attrs
            .get("label")
            .or_else(|| entry_el.attrs.get("name"))
            .cloned()
            .unwrap_or_default(),
        value,
        total: attr_true(entry_el, "total").unwrap_or(false),
        path,
    }
}

struct SunburstItems {
    entries: Vec<ChartExEntry>,
    diagnostics: Vec<&'static str>,
}

fn is_chart_ex_item(node: &DomNode) -> bool {
    matches!(node, DomNode::Element(el) if el.tag == "item" || el.tag == "entry")
}

/// Collect flat path entries or flatten a nested sunburst hierarchy into leaf entries.
/// The traversal is iterative and caps both visited items and path depth.
fn analyze_sunburst_items(el: &Element) -> SunburstItems {
    let mut flat_entries = Vec::new();
    let mut nested_entries = Vec::new();
    let mut diagnostics = Vec::new();
    let mut nested = false;
    let mut saw_path = false;
    let mut interior_value = false;
    let mut depth_exceeded = false;
    let mut item_limit_exceeded = false;
    let mut visited = 0usize;
    let mut stack = vec![(el.children.as_slice(), 0usize, Vec::<String>::new(), true)];

    while !stack.is_empty() {
        let next = {
            let (nodes, index, ancestors, top_level) = stack.last_mut().unwrap();
            if *index >= nodes.len() {
                None
            } else {
                let node = &nodes[*index];
                *index += 1;
                Some((node, ancestors.clone(), *top_level))
            }
        };
        let Some((DomNode::Element(item), ancestors, top_level)) = next else {
            if next.is_none() {
                stack.pop();
            }
            continue;
        };
        if item.tag != "item" && item.tag != "entry" {
            continue;
        }
        visited += 1;
        if visited > MAX_SUNBURST_ITEMS {
            item_limit_exceeded = true;
            break;
        }

        let children = item.children.iter().any(is_chart_ex_item);
        let label = item
            .attrs
            .get("label")
            .or_else(|| item.attrs.get("name"))
            .cloned()
            .unwrap_or_default();
        let mut path = ancestors;
        path.push(label.clone());

        let path_attribute = item.attrs.contains_key("path");
        let path_too_deep = if let Some(value) = item.attrs.get("path") {
            let too_deep = value
                .split('/')
                .nth(presentlib_ir::MAX_TREEMAP_DEPTH)
                .is_some();
            depth_exceeded |= too_deep;
            too_deep
        } else {
            false
        };
        if path_attribute {
            saw_path = true;
        }
        if top_level && !path_too_deep {
            flat_entries.push(parse_chart_ex_entry(item));
        }

        if children {
            nested = true;
            interior_value |= item.attrs.contains_key("value");
            if path.len() >= presentlib_ir::MAX_TREEMAP_DEPTH {
                depth_exceeded = true;
            } else {
                stack.push((item.children.as_slice(), 0, path, false));
            }
        } else if path.len() <= presentlib_ir::MAX_TREEMAP_DEPTH && !path_attribute {
            let mut entry = parse_chart_ex_entry(item);
            entry.path = path;
            nested_entries.push(entry);
        }
    }

    if nested && saw_path {
        diagnostics
            .push("Sunburst nested items and path= entries are mixed; path= entries were ignored");
    }
    if interior_value {
        diagnostics.push(
            "Sunburst interior items must not have a value attribute; interior values were ignored",
        );
    }
    if depth_exceeded {
        diagnostics
            .push("Sunburst hierarchy depth exceeds the maximum of 16; deeper items were ignored");
    }
    if item_limit_exceeded {
        diagnostics.push("Sunburst item limit of 4096 exceeded; remaining items were ignored");
    }

    SunburstItems {
        entries: if nested { nested_entries } else { flat_entries },
        diagnostics,
    }
}

/// Structural parse diagnostics for sunburst markup, also used by HTML advisory collection.
pub(super) fn sunburst_diagnostics(el: &Element) -> Vec<&'static str> {
    analyze_sunburst_items(el).diagnostics
}

/// Without explicit entries, a chart-ex takes its entries from `categories` zipped with `values`.
fn fill_chart_ex_entries_from_values(spec: &mut ChartSpec, el: &Element) {
    let Some(kind) = spec.chart_ex.as_ref().map(|cx| cx.kind) else {
        return;
    };
    if spec
        .chart_ex
        .as_ref()
        .is_some_and(|cx| !cx.entries.is_empty())
    {
        return;
    }
    if kind == ChartExKind::Sunburst
        && el.children.iter().any(|node| {
            matches!(node, DomNode::Element(item) if item.tag == "item" || item.tag == "entry")
        })
    {
        return;
    }
    let values = spec
        .series
        .first()
        .map(|series| series.values.as_slice())
        .unwrap_or(&[]);
    let values = if kind == ChartExKind::Histogram {
        if values.is_empty() {
            el.attrs
                .get("values")
                .map(|raw| parse_chart_values(raw))
                .unwrap_or_default()
        } else {
            values.to_vec()
        }
    } else if values.is_empty() {
        el.attrs
            .get("values")
            .map(|raw| parse_chart_values(raw))
            .unwrap_or_default()
    } else {
        values.to_vec()
    };
    if kind == ChartExKind::Histogram {
        spec.chart_ex.as_mut().unwrap().entries = values
            .into_iter()
            .map(|value| ChartExEntry {
                label: String::new(),
                value,
                total: false,
                path: Vec::new(),
            })
            .collect();
    } else {
        let labels = if spec.categories.len() == values.len() {
            spec.categories.clone()
        } else if spec.categories.len() == 1 {
            vec![spec.categories[0].clone(); values.len()]
        } else {
            Vec::new()
        };
        if kind == ChartExKind::BoxWhisker && labels.len() != values.len() && !values.is_empty() {
            spec.chart_ex.as_mut().unwrap().entries.clear();
            return;
        }
        spec.chart_ex.as_mut().unwrap().entries = labels
            .into_iter()
            .zip(values)
            .map(|(label, value)| ChartExEntry {
                label,
                value,
                total: false,
                path: Vec::new(),
            })
            .collect();
    }
    if matches!(kind, ChartExKind::Histogram | ChartExKind::BoxWhisker)
        && let Some(series) = spec.series.first_mut()
    {
        series.values.clear();
    }
}

pub(super) fn parse_chart_kind(kind: &str) -> Option<ChartKind> {
    Some(match kind.to_ascii_lowercase().as_str() {
        "column" => ChartKind::Column,
        "bar" => ChartKind::Bar,
        "stacked_bar" | "stacked-bar" => ChartKind::StackedBar,
        "stacked_column" | "stacked-column" => ChartKind::StackedColumn,
        "stacked_bar_100" | "stacked-bar-100" => ChartKind::StackedBar100,
        "stacked_column_100" | "stacked-column-100" => ChartKind::StackedColumn100,
        "line" => ChartKind::Line,
        "area" => ChartKind::Area,
        "stacked_area" | "stacked-area" => ChartKind::StackedArea,
        "pie" => ChartKind::Pie,
        "doughnut" | "donut" => ChartKind::Doughnut,
        "scatter" => ChartKind::Scatter,
        "bubble" => ChartKind::Bubble,
        "radar" => ChartKind::Radar,
        "combo" => ChartKind::Combo,
        _ => return None,
    })
}

/// Parse everything that is expressed as attributes on the `<chart>` element itself.
fn parse_chart_attributes(el: &Element) -> ChartSpec {
    let categories_raw = el
        .attrs
        .get("categories")
        .or_else(|| el.attrs.get("labels"))
        .map(|s| s.as_str())
        .unwrap_or("");
    let (hole_min, hole_max) = DOUGHNUT_HOLE_PCT_RANGE;
    ChartSpec {
        kind: chart_kind_attribute(el)
            .and_then(|(_, kind)| parse_chart_kind(kind))
            .unwrap_or(ChartKind::Column),
        title: el.attrs.get("title").cloned(),
        categories: parse_categories(categories_raw),
        colors: parse_str_list(attr_str(el, "colors")),
        hole_pct: el
            .attrs
            .get("hole")
            .and_then(|s| s.trim_end_matches('%').parse::<u32>().ok())
            .unwrap_or(DEFAULT_DOUGHNUT_HOLE_PCT)
            .clamp(hole_min, hole_max),
        gap_width: el
            .attrs
            .get("gap-width")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(DEFAULT_GAP_WIDTH),
        first_angle: el
            .attrs
            .get("first-angle")
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0),
        legend: ChartLegend {
            visible: attr_not_false(el, "show-legend").unwrap_or(true),
            pos: LegendPos::Bottom,
        },
        data_labels: DataLabels {
            visible: attr_true(el, "show-values").unwrap_or(false),
            color: el.attrs.get("label-color").cloned(),
            show_percent: attr_true(el, "show-percent").unwrap_or(false),
            format: el.attrs.get("format").cloned(),
        },
        ..Default::default()
    }
}

fn parse_categories(raw: &str) -> Vec<String> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    let mut fields = Vec::new();
    let mut rest = raw;
    loop {
        let (label, tail) = if let Some(quoted) = rest.trim_start().strip_prefix('"')
            && let Some(field) = quoted_category(quoted)
        {
            field
        } else {
            let (label, tail) = rest
                .split_once(',')
                .map_or((rest, None), |(label, tail)| (label, Some(tail)));
            (label.trim().to_owned(), tail)
        };
        fields.push(label);
        let Some(tail) = tail else { break };
        rest = tail;
    }
    fields
}

fn quoted_category(mut rest: &str) -> Option<(String, Option<&str>)> {
    let mut label = String::new();
    loop {
        let (segment, after_quote) = rest.split_once('"')?;
        label.push_str(segment);
        if let Some(tail) = after_quote.strip_prefix('"') {
            label.push('"');
            rest = tail;
        } else {
            let tail = after_quote.trim_start();
            return if tail.is_empty() {
                Some((label, None))
            } else {
                Some((label, Some(tail.strip_prefix(',')?)))
            };
        }
    }
}

fn apply_chart_child(spec: &mut ChartSpec, ce: &Element) -> Result<(), crate::ParseError> {
    match ce.tag.as_str() {
        "categories" => {
            let raw = collect_plain_text(&ce.children);
            spec.categories = parse_categories(&raw);
        }
        "series" => apply_series(spec, ce)?,
        "axis" => spec.axes.push(parse_axis(ce)),
        "ref-line" | "reference-line" => {
            if let Some(line) = parse_reference_line(ce, spec.kind) {
                spec.ref_lines.push(line);
            }
        }
        "legend" | "datalabels" | "data-labels" => {
            if ce.tag == "legend" {
                apply_legend(spec, ce);
            } else {
                apply_data_labels(spec, ce);
            }
            spec.typography.children.push(presentlib_ir::SourceElement {
                tag: ce.tag.clone(),
                attrs: ce.attrs.clone(),
                inline_style: ce
                    .attrs
                    .get("style")
                    .map(|style| crate::css::parse_declarations(style))
                    .unwrap_or_default(),
                span: ce.span,
            });
        }
        "plot-area" | "plot_area" => spec.plot_area = Some(parse_plot_area(ce)),
        "data-table" | "data_table" => {
            spec.data_table = attr_not_false(ce, "visible").unwrap_or(true);
        }
        _ => {}
    }
    Ok(())
}

fn parse_series_kind(ce: &Element) -> Option<SeriesKind> {
    ce.attrs
        .get("kind")
        .or_else(|| ce.attrs.get("type"))
        .and_then(|v| match v.trim().to_ascii_lowercase().as_str() {
            "column" | "col" | "bar" => Some(SeriesKind::Column),
            "line" => Some(SeriesKind::Line),
            "area" => Some(SeriesKind::Area),
            _ => None,
        })
}

fn is_secondary_axis_series(ce: &Element) -> bool {
    ce.attrs.get("axis").is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "right" | "secondary" | "y2"
        )
    }) || attr_true(ce, "secondary-axis").unwrap_or(false)
}

/// The trendlines and (last) error-bars child of a `<series>` element.
/// A series is positional. An empty or invalid field occupies a gap instead of
/// shifting every point that follows. A wholly empty attribute has no points.
fn parse_series_points(raw: &str) -> Vec<f64> {
    if raw.trim().is_empty() {
        return Vec::new();
    }
    raw.split(',')
        .map(|value| value.trim().parse().unwrap_or(f64::NAN))
        .collect()
}

fn apply_series(spec: &mut ChartSpec, ce: &Element) -> Result<(), crate::ParseError> {
    let x_values = parse_series_points(
        ce.attrs
            .get("x")
            .or_else(|| ce.attrs.get("x-values"))
            .map(|s| s.as_str())
            .unwrap_or(""),
    );
    if let Some(c) = ce.attrs.get("colors")
        && spec.colors.is_empty()
    {
        spec.colors = parse_str_list(c);
    }
    if let Some(l) = ce.attrs.get("labels")
        && spec.categories.is_empty()
    {
        spec.categories = parse_categories(l);
    }
    let label_points: Vec<usize> = ce
        .attrs
        .get("label-points")
        .map(|s| {
            s.split(',')
                .filter_map(|p| p.trim().parse::<usize>().ok())
                .collect()
        })
        .unwrap_or_default();
    let kind = parse_series_kind(ce);
    let secondary_axis = is_secondary_axis_series(ce);
    let mut trendlines = Vec::new();
    let mut error_bars = None;
    let mut x_error_bars = None;
    for child in ce.children.iter().filter_map(|node| match node {
        DomNode::Element(el) => Some(el),
        _ => None,
    }) {
        match child.tag.as_str() {
            "trendline" => trendlines.push(parse_trendline(child)),
            "error-bars" => {
                let slot = match attr_lowercase(child, "axis").as_deref().unwrap_or("y") {
                    "x" => &mut x_error_bars,
                    "y" => &mut error_bars,
                    _ => return Err(chart_error(child, "error-bars axis must be x or y")),
                };
                if slot.is_some() {
                    return Err(chart_error(
                        child,
                        "duplicate error-bars axis on a chart series",
                    ));
                }
                *slot = Some(parse_error_bars(child).ok_or_else(|| {
                    chart_error(child, "invalid error-bars type, direction or magnitude")
                })?);
            }
            _ => {}
        }
    }
    spec.series.push(ChartSeries {
        name: ce.attrs.get("name").cloned().unwrap_or_default(),
        color: ce.attrs.get("color").cloned(),
        values: parse_series_points(attr_str(ce, "values")),
        x_values,
        sizes: parse_series_points(attr_str(ce, "sizes")),
        show_values: attr_not_false(ce, "show-values"),
        label_color: ce.attrs.get("label-color").cloned(),
        label_position: ce
            .attrs
            .get("label-position")
            .and_then(|position| presentlib_ir::LineLabelPosition::parse(position)),
        format: ce.attrs.get("format").cloned(),
        label_points,
        kind,
        secondary_axis,
        trendlines,
        error_bars,
        x_error_bars,
        marker: ce.attrs.get("marker").and_then(|m| MarkerStyle::parse(m)),
        connect_points: attr_true(ce, "connect-points"),
        smooth: attr_true(ce, "smooth").unwrap_or(false),
    });
    Ok(())
}

fn chart_error(el: &Element, message: &str) -> crate::ParseError {
    crate::ParseError::Html {
        line: el.span.line,
        col: el.span.col,
        message: message.into(),
    }
}

fn parse_error_magnitudes(raw: &str) -> Option<Vec<f64>> {
    if raw.trim().is_empty() {
        return Some(Vec::new());
    }
    raw.split(',')
        .map(|token| {
            let token = token.trim();
            if token.is_empty() {
                Some(f64::NAN)
            } else {
                token
                    .parse::<f64>()
                    .ok()
                    .filter(|value| value.is_finite() && *value >= 0.0)
            }
        })
        .collect()
}

fn parse_error_bars(el: &Element) -> Option<ErrorBars> {
    let kind = match attr_lowercase(el, "type").as_deref().unwrap_or("fixed") {
        "fixed" | "fixed-value" => ErrorBarKind::Fixed {
            value: el.attrs.get("value")?.parse().ok()?,
        },
        "percentage" | "percent" => ErrorBarKind::Percentage {
            value: el.attrs.get("value")?.parse().ok()?,
        },
        "custom" => ErrorBarKind::Custom {
            plus: parse_error_magnitudes(attr_str(el, "plus"))?,
            minus: parse_error_magnitudes(attr_str(el, "minus"))?,
        },
        _ => return None,
    };
    Some(ErrorBars {
        kind,
        color: el.attrs.get("color").cloned(),
        direction: ErrorBarDirection::parse(
            attr_lowercase(el, "direction").as_deref().unwrap_or("both"),
        )?,
    })
}

fn parse_trendline(tl: &Element) -> TrendlineSpec {
    let raw_kind = tl
        .attrs
        .get("type")
        .or_else(|| tl.attrs.get("kind"))
        .map(|s| s.trim().to_ascii_lowercase());
    let order = tl
        .attrs
        .get("order")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(2)
        .clamp(2, 6);
    let period = tl
        .attrs
        .get("period")
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(2)
        .max(2);
    let kind = match raw_kind.as_deref() {
        Some("exponential") | Some("exp") => TrendlineKind::Exponential,
        Some("logarithmic") | Some("log") => TrendlineKind::Logarithmic,
        Some("polynomial") | Some("poly") => TrendlineKind::Polynomial(order),
        Some("power") => TrendlineKind::Power,
        Some("moving-average")
        | Some("moving_average")
        | Some("moving-avg")
        | Some("movingavg") => TrendlineKind::MovingAverage(period),
        _ => TrendlineKind::Linear,
    };
    TrendlineSpec {
        kind,
        color: tl.attrs.get("color").cloned(),
        dashed: attr_not_false(tl, "dashed").unwrap_or(true),
        label: tl.attrs.get("label").cloned(),
        display_eq: attr_true(tl, "display-eq").unwrap_or(false),
        display_r2: attr_true(tl, "display-r2").unwrap_or(false),
    }
}

fn parse_axis(ce: &Element) -> ChartAxis {
    let pos = match attr_lowercase(ce, "pos").as_deref() {
        Some("bottom") | Some("x") => AxisPos::Bottom,
        Some("top") => AxisPos::Top,
        Some("right") => AxisPos::Right,
        _ => AxisPos::Left,
    };
    let scale = match attr_lowercase(ce, "scale").as_deref() {
        Some("log") | Some("logarithmic") => AxisScale::Log,
        _ => AxisScale::Linear,
    };
    let autoscale = match attr_lowercase(ce, "autoscale")
        .or_else(|| attr_lowercase(ce, "scale-mode"))
        .as_deref()
    {
        Some("auto") | Some("powerpoint") | Some("dynamic") => AxisAutoscale::Auto,
        _ => AxisAutoscale::Locked,
    };
    let major_gridlines = attr_not_false(ce, "major-gridlines");
    let minor_gridlines = attr_not_false(ce, "minor-gridlines");
    let gridlines =
        major_gridlines.unwrap_or_else(|| attr_not_false(ce, "gridlines").unwrap_or(true));
    let axis_unit = |key| {
        ce.attrs
            .get(key)
            .and_then(|value| value.trim().parse::<f64>().ok())
    };
    let major_unit = axis_unit("major-interval")
        .or_else(|| axis_unit("major-unit"))
        .filter(|v| v.is_finite() && *v > 0.0);
    let minor_unit = axis_unit("minor-interval")
        .or_else(|| axis_unit("minor-unit"))
        .filter(|v| v.is_finite() && *v > 0.0);
    let major_tick_mark = ce
        .attrs
        .get("tick-direction")
        .or_else(|| ce.attrs.get("major-tick"))
        .or_else(|| ce.attrs.get("major-tick-mark"))
        .and_then(|s| TickMark::parse(s));
    let minor_tick_mark = ce
        .attrs
        .get("minor-tick-direction")
        .or_else(|| ce.attrs.get("minor-tick"))
        .or_else(|| ce.attrs.get("minor-tick-mark"))
        .and_then(|s| TickMark::parse(s));
    let (gridline_style, minor_gridline_style) = parse_axis_gridline_styles(ce);
    ChartAxis {
        pos,
        title: ce.attrs.get("title").cloned(),
        visible: attr_not_false(ce, "visible").unwrap_or(true),
        gridlines,
        min: ce.attrs.get("min").and_then(|v| v.trim().parse().ok()),
        max: ce.attrs.get("max").and_then(|v| v.trim().parse().ok()),
        scale,
        log_base: attr_f32(ce, "log-base"),
        format: ce.attrs.get("format").cloned(),
        major_unit,
        label_interval: ce
            .attrs
            .get("label-interval")
            .and_then(|value| value.parse().ok())
            .filter(|interval| *interval > 0),
        minor_unit,
        major_tick_mark,
        minor_tick_mark,
        major_gridlines,
        minor_gridlines,
        autoscale,
        gridline_style,
        minor_gridline_style,
        source: Some(presentlib_ir::SourceElement {
            tag: ce.tag.clone(),
            attrs: ce.attrs.clone(),
            inline_style: ce
                .attrs
                .get("style")
                .map_or_else(Vec::new, |s| crate::css::parse_declarations(s)),
            span: ce.span,
        }),
    }
}

fn parse_axis_gridline_styles(ce: &Element) -> (Option<GridlineStyle>, Option<GridlineStyle>) {
    let mut major = GridlineStyle::default();
    let mut minor = GridlineStyle::default();
    if let Some(c) = ce.attrs.get("gridline-color") {
        major.color = Some(c.clone());
    }
    if let Some(w) = ce
        .attrs
        .get("gridline-width")
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
    {
        major.width_pt = Some(w);
    }
    if let Some(d) = ce
        .attrs
        .get("gridline-dash")
        .and_then(|s| GridlineDash::parse(s))
    {
        major.dash = Some(d);
    }
    if let Some(style_str) = ce.attrs.get("style") {
        for decl in crate::css::parse_declarations(style_str) {
            apply_gridline_decl(&decl.name, &decl.value, &mut major, &mut minor);
        }
    }
    let major_opt = (major != GridlineStyle::default()).then_some(major);
    let minor_opt = (minor != GridlineStyle::default()).then_some(minor);
    (major_opt, minor_opt)
}

fn apply_gridline_decl(
    name: &str,
    value: &str,
    major: &mut GridlineStyle,
    minor: &mut GridlineStyle,
) {
    match name {
        "gridline-color" | "--gridline-color" | "border-color" => {
            major.color = Some(value.trim().to_string());
        }
        "gridline-width" | "--gridline-width" | "border-width" => {
            if let Ok(pt) = presentlib_ir::units::parse_pt(value) {
                major.width_pt = Some(pt);
            }
        }
        "gridline-dash" | "--gridline-dash" | "border-style" => {
            if let Some(dash) = GridlineDash::parse(value) {
                major.dash = Some(dash);
            }
        }
        "minor-gridline-color" | "--minor-gridline-color" => {
            minor.color = Some(value.trim().to_string());
        }
        "minor-gridline-width" | "--minor-gridline-width" => {
            if let Ok(pt) = presentlib_ir::units::parse_pt(value) {
                minor.width_pt = Some(pt);
            }
        }
        "minor-gridline-dash" | "--minor-gridline-dash" => {
            if let Some(dash) = GridlineDash::parse(value) {
                minor.dash = Some(dash);
            }
        }
        _ => {}
    }
}

fn parse_reference_line(ce: &Element, kind: ChartKind) -> Option<ReferenceLine> {
    let axis = match ce
        .attrs
        .get("axis")
        .or_else(|| ce.attrs.get("pos"))
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("bottom") | Some("x") => AxisPos::Bottom,
        None if matches!(
            kind,
            ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100
        ) =>
        {
            AxisPos::Bottom
        }
        _ => AxisPos::Left,
    };
    let value = ce.attrs.get("value")?.parse().ok()?;
    Some(ReferenceLine {
        axis,
        value,
        label: ce.attrs.get("label").cloned(),
        label_size_pt: ce.attrs.get("label-size").and_then(|size| {
            size.trim()
                .trim_end_matches("pt")
                .trim()
                .parse::<f32>()
                .ok()
                .filter(|size| size.is_finite() && (1.0..=400.0).contains(size))
        }),
        color: ce.attrs.get("color").cloned(),
        dashed: attr_not_false(ce, "dashed").unwrap_or(true),
    })
}

fn apply_legend(spec: &mut ChartSpec, ce: &Element) {
    spec.legend.visible = attr_not_false(ce, "visible").unwrap_or(true);
    if let Some(p) = ce.attrs.get("pos") {
        spec.legend.pos = match p.to_ascii_lowercase().as_str() {
            "top" => LegendPos::Top,
            "left" => LegendPos::Left,
            "right" => LegendPos::Right,
            _ => LegendPos::Bottom,
        };
    }
}

fn apply_data_labels(spec: &mut ChartSpec, ce: &Element) {
    spec.data_labels.visible = attr_not_false(ce, "visible").unwrap_or(true);
    if let Some(c) = ce.attrs.get("color") {
        spec.data_labels.color = Some(c.clone());
    }
    if let Some(p) = ce.attrs.get("show-percent") {
        spec.data_labels.show_percent = p.is_empty() || p.eq_ignore_ascii_case("true");
    }
    if let Some(f) = ce.attrs.get("format") {
        spec.data_labels.format = Some(f.clone());
    }
    if let Some(position) = ce.attrs.get("position") {
        spec.line_label_position = presentlib_ir::LineLabelPosition::parse(position);
    }
}

fn parse_plot_area(ce: &Element) -> PlotArea {
    PlotArea {
        x: attr_f32(ce, "x").unwrap_or(DEFAULT_PLOT_AREA.x),
        y: attr_f32(ce, "y").unwrap_or(DEFAULT_PLOT_AREA.y),
        w: attr_f32(ce, "w").unwrap_or(DEFAULT_PLOT_AREA.w),
        h: attr_f32(ce, "h").unwrap_or(DEFAULT_PLOT_AREA.h),
    }
}

/// Shorthand: `<chart kind="doughnut" values="14, 10, 1" colors="primary, purple, navy" />`
fn apply_values_shorthand(spec: &mut ChartSpec, el: &Element) {
    if !spec.series.is_empty() {
        return;
    }
    let Some(vals_raw) = el.attrs.get("values") else {
        return;
    };
    let values = parse_series_points(vals_raw);
    if values.is_empty() {
        return;
    }
    spec.series.push(ChartSeries {
        name: el.attrs.get("name").cloned().unwrap_or_default(),
        color: None,
        values,
        x_values: Vec::new(),
        sizes: Vec::new(),
        show_values: None,
        label_color: None,
        format: None,
        label_points: Vec::new(),
        ..Default::default()
    });
}

pub(super) fn parse_callouts(el: &Element, spec: &mut ChartSpec) -> Result<(), crate::ParseError> {
    for child in &el.children {
        let DomNode::Element(callout) = child else {
            continue;
        };
        if !matches!(callout.tag.as_str(), "callout" | "chart-callout") {
            continue;
        }
        let error = |message: &str| crate::ParseError::Html {
            line: callout.span.line,
            col: callout.span.col,
            message: message.into(),
        };
        if !spec.supports_callouts() {
            return Err(error("callouts support ordinary column and line charts"));
        }
        let index = |key: &str| callout.attrs.get(key).and_then(|s| s.parse::<usize>().ok());
        let series = index("series").unwrap_or(0);
        let Some(point) = index("point") else {
            return Err(error("a callout requires a zero-based point index"));
        };
        if callout.attrs.contains_key("series") && index("series").is_none()
            || spec
                .series
                .get(series)
                .and_then(|series| series.values.get(point))
                .is_none()
        {
            return Err(error("callout series or point index is out of range"));
        }
        let distance = |key: &str, default: f32| {
            let Some(raw) = callout.attrs.get(key) else {
                return Ok(default);
            };
            raw.trim()
                .trim_end_matches("pt")
                .parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| error("callout offsets must be finite distances in points"))
        };
        let text = collect_plain_text(&callout.children).trim().to_string();
        if text.is_empty() {
            return Err(error("a callout requires a label"));
        }
        spec.callouts.push(ChartCallout {
            series,
            point,
            dx: distance("dx", 16.0)?,
            dy: distance("dy", -20.0)?,
            text,
        });
    }
    Ok(())
}

#[cfg(test)]
mod category_tests {
    use super::parse_categories;

    #[test]
    fn parses_quoted_labels_and_preserves_blank_categories() {
        assert_eq!(
            parse_categories(r#" North, "Paris, France", , "A ""quoted"" label", "#),
            ["North", "Paris, France", "", "A \"quoted\" label", ""]
        );
        assert_eq!(
            parse_categories(r#"6" pipe, 8" pipe"#),
            ["6\" pipe", "8\" pipe"]
        );
    }
}
