//! Native Office ChartEx parts and vector previews for native ChartEx layouts.
use crate::axis::{axis_line_color, nice_unit};
use crate::ooxml::chart_text_properties;
use crate::xlsx::{col_letter, num_cell};
use crate::{ChartError, ChartPackage};
use presentlib_ir::chart::ChartTypography;
use presentlib_ir::text::xml_escape;
use presentlib_ir::{
    AxisPos, ChartAxis, ChartExEntry, ChartExKind, ChartExQuartileMethod, ChartExSpec, ChartSpec,
    Color, Theme,
};
use presentlib_xml::El;
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

mod preview;
pub use preview::render_chartex_svg;
pub(crate) use preview::render_preview;

const TREEMAP_LABEL_FONT_SZ: u32 = 800;
const TREEMAP_BANNER_FONT_SZ: u32 = 1100;
const CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const STYLE_REL: &str = "http://schemas.microsoft.com/office/2011/relationships";
const PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const MAX_HISTOGRAM_BINS: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct HistogramBin {
    pub lower: f64,
    pub upper: f64,
    pub count: usize,
}

pub(super) fn histogram_bins(spec: &ChartExSpec) -> Vec<HistogramBin> {
    let Some(width) = spec
        .bin_width
        .filter(|width| width.is_finite() && *width > 0.0)
    else {
        return Vec::new();
    };
    let Some(min) = spec
        .entries
        .iter()
        .map(|entry| entry.value)
        .reduce(f64::min)
    else {
        return Vec::new();
    };
    let max = spec
        .entries
        .iter()
        .map(|entry| entry.value)
        .fold(min, f64::max);
    let origin = (min / width).floor() * width;
    let span = ((max - origin) / width).floor();
    if !span.is_finite() || span < 0.0 || span >= MAX_HISTOGRAM_BINS as f64 {
        return Vec::new();
    }
    let count = span as usize + 1;
    let mut bins: Vec<_> = (0..count)
        .map(|index| HistogramBin {
            lower: origin + index as f64 * width,
            upper: origin + (index + 1) as f64 * width,
            count: 0,
        })
        .collect();
    for entry in &spec.entries {
        let index = (((entry.value - origin) / width).floor() as usize).min(count - 1);
        bins[index].count += 1;
    }
    bins
}

#[derive(Clone, Copy, Default)]
struct ChartExOptions<'a> {
    typography: Option<&'a ChartTypography>,
    axis: Option<&'a ChartAxis>,
    name: Option<&'a str>,
    format: Option<&'a str>,
    label_color: Option<&'a str>,
    show_values: bool,
}

impl<'a> From<&'a ChartSpec> for ChartExOptions<'a> {
    fn from(spec: &'a ChartSpec) -> Self {
        let series = spec.series.first();
        Self {
            typography: Some(&spec.typography),
            axis: spec
                .axes
                .iter()
                .find(|axis| matches!(axis.pos, AxisPos::Left | AxisPos::Right)),
            name: series
                .map(|series| series.name.as_str())
                .filter(|name| !name.is_empty()),
            format: series
                .and_then(|series| series.format.as_deref())
                .or(spec.data_labels.format.as_deref()),
            label_color: series
                .and_then(|series| series.label_color.as_deref())
                .or(spec.data_labels.color.as_deref()),
            show_values: spec.data_labels.visible
                || series.is_some_and(|series| series.show_values == Some(true)),
        }
    }
}

impl ChartExOptions<'_> {
    fn axis_size(self, pos: AxisPos) -> f32 {
        self.typography
            .map_or(8.5, |style| style.axis_size(pos, 8.5))
    }

    fn label_size(self, default: f32) -> f32 {
        self.typography.map_or(default, |style| {
            style
                .labels_pt
                .or(style.chart_pt)
                .unwrap_or(default * style.scale)
        })
    }

    fn bounds(self) -> (Option<f64>, Option<f64>) {
        let Some(axis) = self.axis else {
            return (None, None);
        };
        let min = axis.min.filter(|value| value.is_finite());
        let max = axis.max.filter(|value| value.is_finite());
        match (min, max) {
            (Some(min), Some(max)) if min >= max => (None, None),
            _ => (min, max),
        }
    }
}

fn entry_value(e: &ChartExEntry) -> f64 {
    if e.value.is_finite() { e.value } else { 0.0 }
}

fn running_level(before: f64, e: &ChartExEntry) -> f64 {
    if e.total {
        entry_value(e)
    } else {
        before + entry_value(e)
    }
}

struct LevelScale {
    min: f64,
    max: f64,
    step: f64,
}

impl LevelScale {
    fn new(spec: &ChartExSpec, options: ChartExOptions<'_>) -> Self {
        let mut level = 0.0;
        let mut min = 0.0_f64;
        let mut max = 0.0_f64;
        for entry in &spec.entries {
            level = running_level(level, entry);
            min = min.min(level);
            max = max.max(level);
        }
        let (fixed_min, fixed_max) = options.bounds();
        min = fixed_min.unwrap_or(min);
        max = fixed_max.unwrap_or(max);
        if min >= max {
            let span = min.abs().max(max.abs()).max(1.0) / 10.0;
            if fixed_max.is_some() {
                min = max - span;
            } else {
                max = min + span;
            }
        }
        let step = options
            .axis
            .and_then(|axis| axis.major_unit)
            .filter(|step| step.is_finite() && *step > 0.0 && (max - min) / step <= 200.0)
            .unwrap_or_else(|| nice_unit((max - min) / 7.0));
        Self {
            min: if fixed_min.is_some() {
                min
            } else {
                (min / step).floor() * step
            },
            max: if fixed_max.is_some() {
                max
            } else {
                (max / step).ceil() * step
            },
            step,
        }
    }
}

pub fn build_configured_chartex(spec: &ChartSpec, idx: usize) -> Result<ChartPackage, ChartError> {
    build_themed_chartex(spec, idx, &Theme::default_theme())
}

pub fn build_themed_chartex(
    spec: &ChartSpec,
    idx: usize,
    theme: &Theme,
) -> Result<ChartPackage, ChartError> {
    let cx = spec
        .chart_ex
        .as_ref()
        .ok_or_else(|| ChartError::InvalidChartEx("missing ChartEx data".into()))?;
    spec.validate_native_features()
        .map_err(ChartError::InvalidChartEx)?;
    let theme = crate::chart_theme(spec, theme);
    build_chartex(cx, idx, spec.title.as_deref(), spec.into(), &theme)
}

/// Build ChartEx using the MS-ODRAWXML CT_ChartSpace sequence and ChartEx part relationship.
pub fn build_ooxml_chartex(
    spec: &ChartExSpec,
    idx: usize,
    title: Option<&str>,
) -> Result<ChartPackage, ChartError> {
    build_chartex(
        spec,
        idx,
        title,
        ChartExOptions::default(),
        &Theme::default_theme(),
    )
}

fn build_chartex(
    spec: &ChartExSpec,
    idx: usize,
    title: Option<&str>,
    options: ChartExOptions<'_>,
    theme: &Theme,
) -> Result<ChartPackage, ChartError> {
    spec.validate().map_err(ChartError::InvalidChartEx)?;
    let ordered;
    let spec = if matches!(spec.kind, ChartExKind::Treemap | ChartExKind::Sunburst) {
        let tree = TreemapNode::from_spec(spec);
        ordered = {
            let mut copy = spec.clone();
            copy.entries.sort_by_cached_key(|entry| tree.row_key(entry));
            copy
        };
        &ordered
    } else {
        spec
    };
    let xlsx_bytes = build_chartex_workbook(spec, options.name.unwrap_or("Value"))?;
    Ok(ChartPackage {
        chart_xml: chartex_chart_xml(spec, idx, title, options, theme),
        chart_rels_xml: chartex_rels_xml(idx),
        xlsx_bytes,
        drawing_xml: None,
    })
}

/// The `cx:chartSpace` part: data references, title, series and axes.
fn chartex_chart_xml(
    spec: &ChartExSpec,
    idx: usize,
    title: Option<&str>,
    options: ChartExOptions<'_>,
    theme: &Theme,
) -> String {
    let n = spec.entries.len();
    let layout = match spec.kind {
        ChartExKind::Waterfall => "waterfall",
        ChartExKind::Funnel => "funnel",
        ChartExKind::Treemap => "treemap",
        ChartExKind::Histogram => "clusteredColumn",
        ChartExKind::BoxWhisker => "boxWhisker",
        ChartExKind::Sunburst => "sunburst",
    };
    let depth = chart_ex_depth(spec);
    let end_cat_col = col_letter(depth - 1);
    let value_col = col_letter(depth);
    let n_plus_1 = n + 1;
    let numeric_type = if matches!(spec.kind, ChartExKind::Treemap | ChartExKind::Sunburst) {
        "size"
    } else {
        "val"
    };
    let string_dims = if spec.kind == ChartExKind::Histogram {
        String::new()
    } else {
        category_levels_xml(spec, depth)
    };
    let values = value_points_xml(spec);
    let subtotals = subtotal_indices_xml(spec);
    let title_xml = chart_title_xml(title, options, theme);
    let (series_name_formula, dimensions) = if spec.kind == ChartExKind::Histogram {
        (
            "Sheet1!$A$1".to_owned(),
            format!(
                "<cx:numDim type=\"val\"><cx:f>Sheet1!$A$2:$A${n_plus_1}</cx:f><cx:lvl ptCount=\"{n}\">{values}</cx:lvl></cx:numDim>"
            ),
        )
    } else {
        (
            format!("Sheet1!${value_col}$1"),
            format!(
                "<cx:strDim type=\"cat\"><cx:f>Sheet1!$A$2:${end_cat_col}${n_plus_1}</cx:f>{string_dims}</cx:strDim><cx:numDim type=\"{numeric_type}\"><cx:f>Sheet1!${value_col}$2:${value_col}${n_plus_1}</cx:f><cx:lvl ptCount=\"{n}\" formatCode=\"{}\">{values}</cx:lvl></cx:numDim>",
                xml_escape(&crate::native_number_format(
                    options.format.unwrap_or("General")
                ))
            ),
        )
    };
    let series = chart_series_xml(
        spec,
        layout,
        &series_name_formula,
        idx,
        &subtotals,
        options,
        theme,
    );
    let axes = chart_axes_xml(spec, options, theme);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace xmlns:cx="{CX}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{REL}"><cx:chartData><cx:externalData r:id="rId1"/><cx:data id="0">{dimensions}</cx:data></cx:chartData><cx:chart>{title_xml}<cx:plotArea><cx:plotAreaRegion><cx:plotSurface/>{series}</cx:plotAreaRegion>{axes}</cx:plotArea></cx:chart></cx:chartSpace>"#
    )
}

/// One `cx:lvl` of category labels per hierarchy level.
fn category_levels_xml(spec: &ChartExSpec, depth: usize) -> String {
    let n = spec.entries.len();
    let mut string_dims = String::new();
    for level in 0..depth {
        let labels = spec
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let text = hierarchy_label(e, level, depth);
                format!("<cx:pt idx=\"{i}\">{}</cx:pt>", xml_escape(text))
            })
            .collect::<String>();
        string_dims.push_str(&format!("<cx:lvl ptCount=\"{n}\">{labels}</cx:lvl>"));
    }
    string_dims
}

fn value_points_xml(spec: &ChartExSpec) -> String {
    spec.entries
        .iter()
        .enumerate()
        .map(|(i, e)| format!("<cx:pt idx=\"{i}\">{}</cx:pt>", e.value))
        .collect()
}

/// Indices of the waterfall entries that are totals.
fn subtotal_indices_xml(spec: &ChartExSpec) -> String {
    spec.entries
        .iter()
        .enumerate()
        .filter(|(_, e)| spec.kind == ChartExKind::Waterfall && e.total)
        .map(|(i, _)| format!("<cx:idx val=\"{i}\"/>"))
        .collect()
}

fn chart_title_xml(title: Option<&str>, options: ChartExOptions<'_>, theme: &Theme) -> String {
    let Some(title) = title.filter(|value| !value.trim().is_empty()) else {
        return String::new();
    };
    let size = options
        .typography
        .map_or(18.0, |style| style.title_size(18.0));
    let tx_pr = if size == 18.0 {
        String::new()
    } else {
        chart_text_properties("cx:txPr", crate::font_sz(size), Color::DEFAULT_TEXT, theme).to_xml()
    };
    format!(
        r#"<cx:title pos="t" align="ctr" overlay="0"><cx:tx><cx:txData><cx:v>{}</cx:v></cx:txData></cx:tx>{tx_pr}</cx:title>"#,
        xml_escape(title)
    )
}

/// Relationships from the chart part to its workbook, style and colour parts.
fn chartex_rels_xml(idx: usize) -> String {
    El::new("Relationships")
        .attr("xmlns", PKG_REL)
        .child(
            El::new("Relationship")
                .attr("Id", "rId1")
                .attr("Type", format!("{REL}/package"))
                .attr("Target", format!("../embeddings/chart{idx}.xlsx")),
        )
        .child(
            El::new("Relationship")
                .attr("Id", "rId2")
                .attr("Type", format!("{STYLE_REL}/chartStyle"))
                .attr("Target", format!("style{idx}.xml")),
        )
        .child(
            El::new("Relationship")
                .attr("Id", "rId3")
                .attr("Type", format!("{STYLE_REL}/chartColorStyle"))
                .attr("Target", format!("colors{idx}.xml")),
        )
        .to_document()
}

fn chart_series_xml(
    spec: &ChartExSpec,
    layout: &str,
    name_formula: &str,
    idx: usize,
    subtotals: &str,
    options: ChartExOptions<'_>,
    theme: &Theme,
) -> String {
    let kind = spec.kind;
    let properties = match kind {
        ChartExKind::Waterfall if !subtotals.is_empty() => {
            format!("<cx:layoutPr><cx:subtotals>{subtotals}</cx:subtotals></cx:layoutPr>")
        }
        ChartExKind::Treemap => {
            "<cx:layoutPr><cx:parentLabelLayout val=\"banner\"/></cx:layoutPr>".into()
        }
        ChartExKind::Histogram => format!(
            "<cx:layoutPr><cx:binning intervalClosed=\"l\"><cx:binSize val=\"{}\"/></cx:binning></cx:layoutPr>",
            spec.bin_width.expect("validated histogram has a bin width")
        ),
        ChartExKind::BoxWhisker => format!(
            "<cx:layoutPr><cx:visibility outliers=\"1\" nonoutliers=\"0\"/><cx:statistics quartileMethod=\"{}\"/></cx:layoutPr>",
            match spec.quartile_method {
                ChartExQuartileMethod::Inclusive => "inclusive",
                ChartExQuartileMethod::Exclusive => "exclusive",
            }
        ),
        _ => String::new(),
    };
    let name = xml_escape(options.name.unwrap_or("Value"));
    let mut point_colors = Vec::new();
    if matches!(kind, ChartExKind::Treemap | ChartExKind::Sunburst) {
        TreemapNode::from_spec(spec).push_point_colors(&accents(theme), None, &mut point_colors);
    }
    let points = point_colors
        .iter()
        .enumerate()
        .map(|(i, (color, _))| {
            El::new("cx:dataPt")
                .attr("idx", i)
                .child(
                    El::new("cx:spPr").child(
                        El::new("a:solidFill")
                            .child(El::new("a:srgbClr").attr("val", color.to_ooxml_hex())),
                    ),
                )
                .to_xml()
        })
        .collect::<String>();
    let label_size = options.label_size(8.5);
    let label_color = options
        .label_color
        .and_then(|color| theme.resolve_color(color))
        .map(|color| Color {
            theme: None,
            ..color
        });
    let tile_size = crate::font_sz(options.label_size(TREEMAP_LABEL_FONT_SZ as f32 / 100.0));
    let labels = if options.show_values {
        El::new("cx:dataLabels")
            .child_opt(options.format.map(|format| {
                El::new("cx:numFmt")
                    .attr("formatCode", crate::native_number_format(format))
                    .attr("sourceLinked", 0)
            }))
            .child_opt(match kind {
                _ if label_color.is_some() => label_color.map(|color| {
                    chart_text_properties("cx:txPr", crate::font_sz(label_size), color, theme)
                }),
                ChartExKind::Waterfall => Some(waterfall_text_properties(theme, false, label_size)),
                ChartExKind::Funnel => Some(chart_text_properties(
                    "cx:txPr",
                    crate::font_sz(label_size),
                    preview::label_on_fill(accents(theme)[0]),
                    theme,
                )),
                ChartExKind::Treemap => None,
                ChartExKind::Histogram | ChartExKind::BoxWhisker | ChartExKind::Sunburst => {
                    Some(waterfall_text_properties(theme, false, label_size))
                }
            })
            .child(El::new("cx:visibility").attr("value", 1).attr(
                "categoryName",
                u8::from(matches!(kind, ChartExKind::Treemap | ChartExKind::Sunburst)),
            ))
            .child_opt(
                (matches!(kind, ChartExKind::Treemap | ChartExKind::Sunburst))
                    .then(|| El::new("cx:separator").text(" · ")),
            )
            .children(
                point_colors
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, leaf))| *leaf)
                    .map(|(index, (color, _))| {
                        El::new("cx:dataLabel")
                            .attr("idx", index)
                            .child(chart_text_properties(
                                "cx:txPr",
                                tile_size,
                                label_color.unwrap_or_else(|| preview::label_on_fill(*color)),
                                theme,
                            ))
                            .child(
                                El::new("cx:visibility")
                                    .attr("value", 1)
                                    .attr("categoryName", 1),
                            )
                    }),
            )
            .to_xml()
    } else {
        String::new()
    };
    format!(
        r#"<cx:series layoutId="{layout}" uniqueId="{{43485254-0000-4000-8000-{idx:012X}}}"><cx:tx><cx:txData><cx:f>{name_formula}</cx:f><cx:v>{name}</cx:v></cx:txData></cx:tx>{points}{labels}<cx:dataId val="0"/>{properties}</cx:series>"#
    )
}

fn waterfall_text_properties(theme: &Theme, muted: bool, size: f32) -> El {
    let color = if muted {
        axis_line_color(theme)
    } else {
        theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT)
    };
    chart_text_properties("cx:txPr", crate::font_sz(size), color, theme)
}

fn chart_axes_xml(spec: &ChartExSpec, options: ChartExOptions<'_>, theme: &Theme) -> String {
    let category = |id, gap| {
        let pos = if spec.kind == ChartExKind::Funnel {
            AxisPos::Left
        } else {
            AxisPos::Bottom
        };
        El::new("cx:axis")
            .attr("id", id)
            .child(El::new("cx:catScaling").attr("gapWidth", gap))
            .child(El::new("cx:tickLabels"))
            .child_opt(
                (spec.kind == ChartExKind::Funnel)
                    .then(|| El::new("cx:spPr").child(El::new("a:ln").child(El::new("a:noFill")))),
            )
            .child(waterfall_text_properties(
                theme,
                false,
                options.axis_size(pos),
            ))
            .to_xml()
    };
    match spec.kind {
        ChartExKind::Waterfall => {
            let pos = options.axis.map_or(AxisPos::Left, |axis| axis.pos);
            let scale = LevelScale::new(spec, options);
            let scaling = El::new("cx:valScaling")
                .attr("min", scale.min)
                .attr("max", scale.max)
                .attr("majorUnit", scale.step);
            let value_axis = El::new("cx:axis")
                .attr("id", 1)
                .attr_opt(
                    "hidden",
                    options.axis.is_some_and(|axis| !axis.visible).then_some(1),
                )
                .child(scaling)
                .child_opt(
                    options
                        .axis
                        .is_none_or(|axis| axis.gridlines)
                        .then(|| El::new("cx:majorGridlines")),
                )
                .child_opt(
                    options
                        .axis
                        .is_none_or(|axis| axis.visible)
                        .then(|| El::new("cx:tickLabels")),
                )
                .child(waterfall_text_properties(
                    theme,
                    true,
                    options.axis_size(pos),
                ));
            category(0, "0.5") + &value_axis.to_xml()
        }
        ChartExKind::Funnel => category(1, "0.06"),
        ChartExKind::Treemap | ChartExKind::Sunburst => String::new(),
        ChartExKind::Histogram => {
            let category = category(1, "0.5");
            let max = histogram_bins(spec)
                .iter()
                .map(|bin| bin.count)
                .max()
                .unwrap_or(1)
                .max(1) as f64;
            category + &chart_value_axis(0.0, max, options, theme)
        }
        ChartExKind::BoxWhisker => {
            let category = category(1, "0.5");
            let min = spec
                .entries
                .iter()
                .map(|entry| entry.value)
                .reduce(f64::min)
                .unwrap_or(0.0);
            let max = spec
                .entries
                .iter()
                .map(|entry| entry.value)
                .reduce(f64::max)
                .unwrap_or(1.0);
            category + &chart_value_axis(min, max, options, theme)
        }
    }
}

fn chart_value_axis(
    data_min: f64,
    data_max: f64,
    options: ChartExOptions<'_>,
    theme: &Theme,
) -> String {
    let (bound_min, bound_max) = options.bounds();
    let mut min = bound_min.unwrap_or(data_min);
    let mut max = bound_max.unwrap_or(data_max);
    if min >= max {
        min -= 0.5;
        max += 0.5;
    }
    let step = options
        .axis
        .and_then(|axis| axis.major_unit)
        .filter(|step| step.is_finite() && *step > 0.0)
        .unwrap_or_else(|| nice_unit((max - min) / 5.0));
    if bound_min.is_none() {
        min = (min / step).floor() * step;
    }
    if bound_max.is_none() {
        max = (max / step).ceil() * step;
    }
    let axis = options.axis;
    El::new("cx:axis")
        .attr("id", 2)
        .attr_opt(
            "hidden",
            axis.is_some_and(|value| !value.visible).then_some(1),
        )
        .child(
            El::new("cx:valScaling")
                .attr("min", min)
                .attr("max", max)
                .attr("majorUnit", step),
        )
        .child_opt(
            axis.is_none_or(|value| value.gridlines)
                .then(|| El::new("cx:majorGridlines")),
        )
        .child_opt(
            axis.is_none_or(|value| value.visible)
                .then(|| El::new("cx:tickLabels")),
        )
        .child(waterfall_text_properties(
            theme,
            false,
            options.axis_size(AxisPos::Left),
        ))
        .to_xml()
}

fn build_chartex_workbook(spec: &ChartExSpec, name: &str) -> Result<Vec<u8>, ChartError> {
    if spec.kind == ChartExKind::Histogram {
        return build_histogram_workbook(spec, name);
    }
    let depth = chart_ex_depth(spec);
    let mut rows = String::new();
    let mut header = String::from("<row r=\"1\">");
    for col in 0..depth {
        header.push_str(&inline_cell(
            col,
            1,
            if matches!(spec.kind, ChartExKind::Treemap | ChartExKind::Sunburst) {
                "Hierarchy"
            } else {
                "Category"
            },
        ));
    }
    header.push_str(&inline_cell(depth, 1, name));
    header.push_str("</row>");
    rows.push_str(&header);
    for (i, entry) in spec.entries.iter().enumerate() {
        let row = i + 2;
        let mut cells = format!("<row r=\"{row}\">");
        for level in 0..depth {
            // ChartEx caches are leaf-first. Excel's worksheet lists parents first.
            let text = hierarchy_label(entry, depth - level - 1, depth);
            cells.push_str(&inline_cell(level, row, text));
        }
        cells.push_str(&num_cell(depth, row, entry.value));
        cells.push_str("</row>");
        rows.push_str(&cells);
    }
    let sheet = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows}</sheetData></worksheet>"
    );
    build_embedded_workbook(&sheet)
}

fn build_histogram_workbook(spec: &ChartExSpec, name: &str) -> Result<Vec<u8>, ChartError> {
    let mut rows = format!("<row r=\"1\">{}</row>", inline_cell(0, 1, name));
    for (index, entry) in spec.entries.iter().enumerate() {
        let row = index + 2;
        rows.push_str(&format!(
            "<row r=\"{row}\">{}</row>",
            num_cell(0, row, entry.value)
        ));
    }
    let sheet = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows}</sheetData></worksheet>"
    );
    build_embedded_workbook(&sheet)
}

fn build_embedded_workbook(sheet: &str) -> Result<Vec<u8>, ChartError> {
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut add = |name: &str, body: &str| -> Result<(), ChartError> {
            zip.start_file(name, opts)?;
            zip.write_all(body.as_bytes())?;
            Ok(())
        };
        add(
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
        )?;
        add(
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        )?;
        add(
            "xl/workbook.xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Sheet1" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        )?;
        add(
            "xl/_rels/workbook.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        )?;
        add("xl/worksheets/sheet1.xml", sheet)?;
        zip.finish()?;
    }
    Ok(cursor.into_inner())
}

fn entry_path(entry: &ChartExEntry) -> &[String] {
    if entry.path.is_empty() {
        std::slice::from_ref(&entry.label)
    } else {
        &entry.path
    }
}

fn hierarchy_label(entry: &ChartExEntry, level: usize, depth: usize) -> &str {
    // PowerPoint carries blank parent cells forward. Keep short paths at the
    // root and pad the leaf side so a standalone item starts a new branch.
    entry_path(entry)
        .get(depth - level - 1)
        .map_or("", String::as_str)
}

fn accents(theme: &Theme) -> [Color; 6] {
    let slots = presentlib_ir::theme::DRAWINGML_THEME_TOKENS;
    std::array::from_fn(|i| {
        let (slot, token) = slots[i + 4];
        theme
            .resolve_color(slot)
            .or_else(|| theme.resolve_color(token))
            .unwrap_or(Color::DEFAULT_PRIMARY)
    })
}

fn treemap_color(accents: &[Color; 6], parent: Option<Color>, order: usize) -> Color {
    parent.map_or(accents[order % accents.len()], |base| {
        let tint = 0.12 * (1 + order % 5) as f32;
        let blend = |channel: u8| (f32::from(channel) * (1.0 - tint) + 255.0 * tint).round() as u8;
        Color::rgba(blend(base.r), blend(base.g), blend(base.b), base.a)
    })
}

#[derive(Default)]
struct TreemapNode {
    order: usize,
    value: f64,
    children: std::collections::BTreeMap<String, TreemapNode>,
}

impl TreemapNode {
    fn from_spec(spec: &ChartExSpec) -> Self {
        let mut root = Self::default();
        for entry in &spec.entries {
            let mut node = &mut root;
            let value = entry_value(entry).max(0.0);
            node.value += value;
            for name in entry_path(entry)
                .iter()
                .take(presentlib_ir::MAX_TREEMAP_DEPTH)
            {
                let order = node.children.len();
                node = node.children.entry(name.clone()).or_insert_with(|| Self {
                    order,
                    ..Self::default()
                });
                node.value += value;
            }
        }
        root
    }

    fn row_key(&self, entry: &ChartExEntry) -> Vec<usize> {
        let mut node = self;
        entry_path(entry)
            .iter()
            .map(|name| {
                node = &node.children[name];
                node.order
            })
            .collect()
    }

    fn push_point_colors(
        &self,
        palette: &[Color; 6],
        parent: Option<Color>,
        colors: &mut Vec<(Color, bool)>,
    ) {
        // The ChartEx style index counts parent nodes as well as data leaves.
        let mut children: Vec<_> = self.children.values().collect();
        children.sort_by_key(|node| node.order);
        for child in children {
            let color = treemap_color(palette, parent, child.order);
            colors.push((color, child.children.is_empty()));
            child.push_point_colors(palette, Some(color), colors);
        }
    }
}

fn chart_ex_depth(spec: &ChartExSpec) -> usize {
    if matches!(spec.kind, ChartExKind::Treemap | ChartExKind::Sunburst) {
        spec.entries
            .iter()
            .map(|entry| entry.path.len())
            .max()
            .unwrap_or(0)
            .max(1)
    } else {
        1
    }
}

fn inline_cell(col: usize, row: usize, value: &str) -> String {
    format!(
        "<c r=\"{}{row}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
        col_letter(col),
        xml_escape(value)
    )
}

/// Build the chart and palette parts desktop PowerPoint expects beside a ChartEx part.
pub fn build_chartex_styles() -> (String, String) {
    chartex_styles(None, None, None)
}

pub fn build_themed_chartex_styles(spec: &ChartSpec, theme: &Theme) -> (String, String) {
    let effective_theme = crate::chart_theme(spec, theme);
    let waterfall_theme = spec
        .chart_ex
        .as_ref()
        .filter(|chart| chart.kind == ChartExKind::Waterfall)
        .map(|_| theme);
    chartex_styles(
        waterfall_theme,
        Some(&spec.typography),
        Some(effective_theme.as_ref()),
    )
}

fn chartex_styles(
    waterfall_theme: Option<&Theme>,
    typography: Option<&ChartTypography>,
    font_theme: Option<&Theme>,
) -> (String, String) {
    const CS: &str = "http://schemas.microsoft.com/office/drawing/2012/chartStyle";
    const A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
    let entries = [
        "axisTitle",
        "categoryAxis",
        "chartArea",
        "dataLabel",
        "dataLabelCallout",
        "dataPoint",
        "dataPoint3D",
        "dataPointLine",
        "dataPointMarker",
        "dataPointMarkerLayout",
        "dataPointWireframe",
        "dataTable",
        "downBar",
        "dropLine",
        "errorBar",
        "floor",
        "gridlineMajor",
        "gridlineMinor",
        "hiLoLine",
        "leaderLine",
        "legend",
        "plotArea",
        "plotArea3D",
        "seriesAxis",
        "seriesLine",
        "title",
        "trendline",
        "trendlineLabel",
        "upBar",
        "valueAxis",
        "wall",
    ];
    let style = El::new("cs:chartStyle")
        .attr("xmlns:cs", CS)
        .attr("xmlns:a", A)
        .attr("id", "395")
        .children(
            entries
                .into_iter()
                .map(|name| chartex_style_entry(name, waterfall_theme, typography, font_theme)),
        );
    let colors = El::new("cs:colorStyle")
        .attr("xmlns:cs", CS)
        .attr("xmlns:a", A)
        .attr("meth", "cycle")
        .attr("id", "10")
        .children((1..=6).map(|n| El::new("a:schemeClr").attr("val", format!("accent{n}"))))
        .child(El::new("cs:variation"));
    (style.to_document(), colors.to_document())
}

fn chartex_style_entry(
    name: &str,
    waterfall_theme: Option<&Theme>,
    typography: Option<&ChartTypography>,
    font_theme: Option<&Theme>,
) -> El {
    let element = El::new(format!("cs:{name}"));
    if name == "dataPointMarkerLayout" {
        return element.attr("symbol", "circle").attr("size", "5");
    }
    let mut fill = El::new("cs:fillRef").attr("idx", "0");
    let mut line = El::new("cs:lnRef").attr("idx", "0");
    let solid =
        |color: &str| El::new("a:solidFill").child(El::new("a:schemeClr").attr("val", color));
    let auto = || El::new("cs:styleClr").attr("val", "auto");
    let properties = match name {
        "dataPoint" | "dataPoint3D" | "dataPointMarker" => {
            fill = fill.child(auto());
            Some(El::new("cs:spPr").child(solid("phClr")))
        }
        "dataPointLine" | "dataPointWireframe" => {
            line = line.child(auto());
            Some(El::new("cs:spPr").child(El::new("a:ln").child(solid("phClr"))))
        }
        "chartArea" => Some(El::new("cs:spPr").child(solid("bg1"))),
        "categoryAxis" | "valueAxis" | "gridlineMajor" | "gridlineMinor" => Some(
            El::new("cs:spPr").child(
                El::new("a:ln").attr("w", "6350").child(
                    El::new("a:solidFill").child(
                        El::new("a:schemeClr")
                            .attr("val", "tx1")
                            .child(El::new("a:alpha").attr("val", "20000")),
                    ),
                ),
            ),
        ),
        _ => None,
    };
    let text_override = waterfall_theme.and_then(|theme| match name {
        "valueAxis" => Some(axis_line_color(theme)),
        "categoryAxis" | "dataLabel" => {
            Some(theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT))
        }
        _ => None,
    });
    let font_size = match name {
        _ if text_override.is_some() => Some(crate::VALUE_AXIS_FONT_SZ),
        "title" => Some(1800),
        "chartArea" => Some(1300),
        "axisTitle" | "categoryAxis" | "valueAxis" | "legend" | "dataLabel" => Some(1100),
        _ => None,
    };
    let font_size = font_size.map(|size| {
        typography.map_or(size, |style| {
            let size_pt = size as f32 / 100.0;
            let pt = match name {
                "valueAxis" | "axisTitle" => style.axis_size(AxisPos::Left, size_pt),
                "categoryAxis" => style.axis_size(AxisPos::Bottom, size_pt),
                "dataLabel" => style
                    .labels_pt
                    .or(style.chart_pt)
                    .unwrap_or(size_pt * style.scale),
                "legend" => style
                    .legend_pt
                    .or(style.chart_pt)
                    .unwrap_or(size_pt * style.scale),
                _ => style.title_size(size_pt),
            };
            crate::font_sz(pt)
        })
    });
    element
        .child(line)
        .child(fill)
        .child(El::new("cs:effectRef").attr("idx", "0"))
        .child(
            El::new("cs:fontRef")
                .attr("idx", "minor")
                .child(El::new("a:schemeClr").attr("val", "tx1")),
        )
        .children(properties)
        .child_opt(font_size.map(|size| {
            El::new("cs:defRPr")
                .attr("sz", size)
                .child_opt(text_override.map(|color| {
                    El::new("a:solidFill")
                        .child(El::new("a:srgbClr").attr("val", color.to_ooxml_hex()))
                }))
                .children(font_theme.into_iter().flat_map(|theme| {
                    let [latin, east_asian, complex] = crate::ooxml::body_typefaces(theme);
                    [("a:latin", latin), ("a:ea", east_asian), ("a:cs", complex)]
                        .map(|(tag, face)| El::new(tag).attr("typeface", face))
                }))
        }))
}
