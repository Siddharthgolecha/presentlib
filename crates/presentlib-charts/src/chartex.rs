//! Native Office ChartEx parts and vector previews for waterfall, funnel, and treemap.
use crate::xlsx::{col_letter, num_cell};
use crate::{ChartError, ChartPackage};
use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartExKind, ChartExSpec, Theme};
use presentlib_xml::El;
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

const CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const STYLE_REL: &str = "http://schemas.microsoft.com/office/2011/relationships";
const PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Build ChartEx using the MS-ODRAWXML CT_ChartSpace sequence and ChartEx part relationship.
pub fn build_ooxml_chartex(
    spec: &ChartExSpec,
    idx: usize,
    title: Option<&str>,
) -> Result<ChartPackage, ChartError> {
    spec.validate().map_err(ChartError::InvalidChartEx)?;
    let xlsx_bytes = build_chartex_workbook(spec)?;
    Ok(ChartPackage {
        chart_xml: chartex_chart_xml(spec, idx, title),
        chart_rels_xml: chartex_rels_xml(idx),
        xlsx_bytes,
    })
}

/// The `cx:chartSpace` part: data references, title, series and axes.
fn chartex_chart_xml(spec: &ChartExSpec, idx: usize, title: Option<&str>) -> String {
    let n = spec.entries.len();
    let layout = match spec.kind {
        ChartExKind::Waterfall => "waterfall",
        ChartExKind::Funnel => "funnel",
        ChartExKind::Treemap => "treemap",
    };
    let depth = chart_ex_depth(spec);
    let end_cat_col = col_letter(depth - 1);
    let value_col = col_letter(depth);
    let n_plus_1 = n + 1;
    let numeric_type = if spec.kind == ChartExKind::Treemap {
        "size"
    } else {
        "val"
    };
    let string_dims = category_levels_xml(spec, depth);
    let values = value_points_xml(spec);
    let subtotals = subtotal_indices_xml(spec);
    let title_xml = chart_title_xml(title);
    let series = chart_series_xml(spec.kind, layout, &value_col, idx, &subtotals);
    let axes = chart_axes_xml(spec.kind);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace xmlns:cx="{CX}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{REL}"><cx:chartData><cx:externalData r:id="rId1"/><cx:data id="0"><cx:strDim type="cat"><cx:f>Sheet1!$A$2:${end_cat_col}${n_plus_1}</cx:f>{string_dims}</cx:strDim><cx:numDim type="{numeric_type}"><cx:f>Sheet1!${value_col}$2:${value_col}${n_plus_1}</cx:f><cx:lvl ptCount="{n}" formatCode="General">{values}</cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart>{title_xml}<cx:plotArea><cx:plotAreaRegion><cx:plotSurface/>{series}</cx:plotAreaRegion>{axes}</cx:plotArea></cx:chart></cx:chartSpace>"#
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

fn chart_title_xml(title: Option<&str>) -> String {
    title
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("<cx:title pos=\"t\" align=\"ctr\" overlay=\"0\"><cx:tx><cx:txData><cx:v>{}</cx:v></cx:txData></cx:tx></cx:title>", xml_escape(value)))
        .unwrap_or_default()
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
    kind: ChartExKind,
    layout: &str,
    column: &str,
    idx: usize,
    subtotals: &str,
) -> String {
    let properties = match kind {
        ChartExKind::Waterfall if !subtotals.is_empty() => {
            format!("<cx:layoutPr><cx:subtotals>{subtotals}</cx:subtotals></cx:layoutPr>")
        }
        ChartExKind::Treemap => {
            "<cx:layoutPr><cx:parentLabelLayout val=\"banner\"/></cx:layoutPr>".into()
        }
        _ => String::new(),
    };
    format!(
        r#"<cx:series layoutId="{layout}" uniqueId="{{43485254-0000-4000-8000-{idx:012X}}}"><cx:tx><cx:txData><cx:f>Sheet1!${column}$1</cx:f><cx:v>Values</cx:v></cx:txData></cx:tx><cx:dataId val="0"/>{properties}</cx:series>"#
    )
}

fn chart_axes_xml(kind: ChartExKind) -> &'static str {
    const CATEGORIES: &str =
        r#"<cx:axis id="1"><cx:catScaling gapWidth="0.06"/><cx:tickLabels/></cx:axis>"#;
    const WATERFALL: &str = r#"<cx:axis id="0"><cx:catScaling gapWidth="0.5"/><cx:tickLabels/></cx:axis><cx:axis id="1"><cx:valScaling/><cx:majorGridlines/><cx:tickLabels/></cx:axis>"#;
    match kind {
        ChartExKind::Waterfall => WATERFALL,
        ChartExKind::Funnel => CATEGORIES,
        ChartExKind::Treemap => "",
    }
}

fn build_chartex_workbook(spec: &ChartExSpec) -> Result<Vec<u8>, ChartError> {
    let depth = chart_ex_depth(spec);
    let mut rows = String::new();
    let mut header = String::from("<row r=\"1\">");
    for col in 0..depth {
        header.push_str(&inline_cell(
            col,
            1,
            if spec.kind == ChartExKind::Treemap {
                "Hierarchy"
            } else {
                "Category"
            },
        ));
    }
    header.push_str(&inline_cell(depth, 1, "Value"));
    header.push_str("</row>");
    rows.push_str(&header);
    for (i, entry) in spec.entries.iter().enumerate() {
        let row = i + 2;
        let mut cells = format!("<row r=\"{row}\">");
        for level in 0..depth {
            let text = hierarchy_label(entry, level, depth);
            cells.push_str(&inline_cell(level, row, text));
        }
        cells.push_str(&num_cell(depth, row, entry.value));
        cells.push_str("</row>");
        rows.push_str(&cells);
    }
    let sheet = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{rows}</sheetData></worksheet>"
    );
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
        add("xl/worksheets/sheet1.xml", &sheet)?;
        zip.finish()?;
    }
    Ok(cursor.into_inner())
}

fn hierarchy_label(entry: &presentlib_ir::ChartExEntry, level: usize, depth: usize) -> &str {
    if level == 0 {
        return entry.path.last().unwrap_or(&entry.label);
    }
    let root_index = depth - level - 1;
    entry.path[..entry.path.len().saturating_sub(1)]
        .get(root_index)
        .map(String::as_str)
        .unwrap_or("")
}

fn chart_ex_depth(spec: &ChartExSpec) -> usize {
    if spec.kind == ChartExKind::Treemap {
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

/// SVG preview rendered from ChartEx-specific entries, including cumulative waterfall totals.
pub fn render_chartex_svg(
    spec: &ChartExSpec,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    _theme: &Theme,
    out: &mut String,
) {
    if spec.entries.is_empty() || w <= 0.0 || h <= 0.0 {
        return;
    }
    let area = Area { x, y, w, h };
    match spec.kind {
        ChartExKind::Treemap => render_treemap_svg(spec, area, out),
        ChartExKind::Waterfall => render_waterfall_svg(spec, area, out),
        ChartExKind::Funnel => render_funnel_svg(spec, area, out),
    }
}

/// Rectangle a ChartEx preview is drawn into, in SVG user units.
#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// Horizontal space between waterfall bars.
const BAR_GAP: f32 = 8.0;
/// Smallest funnel bar width as a share of the full width.
const FUNNEL_MIN_WIDTH_SHARE: f32 = 0.08;
/// Lowest y offset of a bar label, from the top of the area.
const BAR_LABEL_MIN_OFFSET: f32 = 12.0;
const TOTAL_COLOR: &str = "#4472C4";
const INCREASE_COLOR: &str = "#70AD47";
const DECREASE_COLOR: &str = "#C0504D";
const TREEMAP_PALETTE: [&str; 5] = ["#4472C4", "#70AD47", "#ED7D31", "#8064A2", "#4BACC6"];

fn finite_entry_value(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

fn render_treemap_svg(spec: &ChartExSpec, area: Area, out: &mut String) {
    let mut root = TreemapNode::default();
    for e in &spec.entries {
        let path = if e.path.is_empty() {
            vec![e.label.as_str()]
        } else {
            e.path.iter().map(String::as_str).collect()
        };
        root.insert(&path, finite_entry_value(e.value).max(0.0), &e.label);
    }
    out.push_str("<g class=\"chartex treemap\">");
    root.draw(area, 0, &TREEMAP_PALETTE, out);
    out.push_str("</g>");
}

/// Vertical scale of a waterfall: the highest running level and the span down to the lowest.
struct LevelScale {
    max_level: f32,
    span: f32,
}

impl LevelScale {
    fn of(spec: &ChartExSpec) -> Self {
        let mut min_level = 0.0_f32;
        let mut max_level = 0.0_f32;
        let mut level = 0.0_f32;
        for e in &spec.entries {
            let val = finite_entry_value(e.value);
            level = if e.total { val } else { level + val };
            min_level = min_level.min(level);
            max_level = max_level.max(level);
        }
        Self {
            max_level,
            span: (max_level - min_level).max(1.0),
        }
    }

    /// Y coordinate of `level` inside `area`.
    fn y_of(&self, area: Area, level: f32) -> f32 {
        area.y + area.h * (self.max_level - level) / self.span
    }
}

/// One drawn bar of a waterfall or funnel preview.
struct Bar {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: &'static str,
}

/// Waterfall bar of `e`, moving the running `cumulative` level past it.
fn waterfall_bar(
    e: &presentlib_ir::ChartExEntry,
    cumulative: &mut f32,
    area: Area,
    scale: &LevelScale,
) -> (f32, f32, &'static str) {
    let val = finite_entry_value(e.value);
    let (top, bottom, color) = if e.total {
        *cumulative = val;
        (val.max(0.0), val.min(0.0), TOTAL_COLOR)
    } else {
        let before = *cumulative;
        *cumulative += val;
        let color = if val < 0.0 {
            DECREASE_COLOR
        } else {
            INCREASE_COLOR
        };
        (before.max(*cumulative), before.min(*cumulative), color)
    };
    (
        scale.y_of(area, top),
        area.h * (top - bottom) / scale.span,
        color,
    )
}

/// Width of the funnel bar of `e`, relative to the largest absolute value `max`.
fn funnel_bar_width(e: &presentlib_ir::ChartExEntry, max: f32, area_w: f32) -> f32 {
    area_w * (finite_entry_value(e.value).abs() / max).clamp(FUNNEL_MIN_WIDTH_SHARE, 1.0)
}

fn push_bar_svg(bar: &Bar, label: &str, area: Area, out: &mut String) {
    let Bar { x, y, w, h, color } = *bar;
    out.push_str(&format!("<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{color}\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>",x+w/2.0,(y+h/2.0).max(area.y+BAR_LABEL_MIN_OFFSET),xml_escape(label)));
}

/// Dashed connector from the right edge of a waterfall bar back to the level it started from.
fn push_waterfall_connector_svg(bar_right: f32, start_y: f32, out: &mut String) {
    out.push_str(&format!("<line x1=\"{:.2}\" y1=\"{start_y:.2}\" x2=\"{:.2}\" y2=\"{start_y:.2}\" stroke=\"#777777\" stroke-dasharray=\"3,2\"/>",bar_right,bar_right+BAR_GAP));
}

/// Waterfall preview: one labelled bar per entry, connected by dashed level lines.
fn render_waterfall_svg(spec: &ChartExSpec, area: Area, out: &mut String) {
    let n = spec.entries.len();
    let bar_w = ((area.w - BAR_GAP * (n as f32 + 1.0)) / n as f32).max(0.0);
    let scale = LevelScale::of(spec);
    let mut cumulative = 0.0_f32;
    out.push_str(&format!("<g class=\"chartex {:?}\">", spec.kind));
    for (i, e) in spec.entries.iter().enumerate() {
        let (y, h, color) = waterfall_bar(e, &mut cumulative, area, &scale);
        let bar = Bar {
            x: area.x + BAR_GAP + (bar_w + BAR_GAP) * i as f32,
            y,
            w: bar_w,
            h,
            color,
        };
        push_bar_svg(&bar, &e.label, area, out);
        if !e.total {
            let start_y = scale.y_of(area, cumulative - finite_entry_value(e.value));
            push_waterfall_connector_svg(bar.x + bar_w, start_y, out);
        }
    }
    out.push_str("</g>");
}

/// Funnel preview: one centred, labelled bar per entry.
fn render_funnel_svg(spec: &ChartExSpec, area: Area, out: &mut String) {
    let n = spec.entries.len();
    let funnel_max = spec
        .entries
        .iter()
        .map(|entry| finite_entry_value(entry.value).abs())
        .fold(1.0_f32, f32::max);
    out.push_str(&format!("<g class=\"chartex {:?}\">", spec.kind));
    for (i, e) in spec.entries.iter().enumerate() {
        let width = funnel_bar_width(e, funnel_max, area.w);
        let bar = Bar {
            x: area.x + (area.w - width) / 2.0,
            y: area.y + area.h * i as f32 / n as f32,
            w: width,
            h: area.h / n as f32 - 2.0,
            color: TOTAL_COLOR,
        };
        push_bar_svg(&bar, &e.label, area, out);
    }
    out.push_str("</g>");
}

#[derive(Default)]
struct TreemapNode {
    value: f32,
    label: Option<String>,
    children: std::collections::BTreeMap<String, TreemapNode>,
}

impl TreemapNode {
    fn insert(&mut self, path: &[&str], value: f32, label: &str) {
        let mut cur = self;
        for head in path.iter().take(presentlib_ir::MAX_TREEMAP_DEPTH) {
            cur = cur.children.entry((*head).to_string()).or_default();
            cur.value += value;
        }
        cur.label = Some(label.to_string());
    }

    fn draw(&self, area: Area, depth: usize, colors: &[&str], out: &mut String) {
        let Area { x, y, w, h } = area;
        if depth > presentlib_ir::MAX_TREEMAP_DEPTH {
            return;
        }
        if self.children.is_empty() {
            if let Some(label) = &self.label {
                out.push_str(&format!("<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" fill=\"{}\" stroke=\"white\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>", colors[depth%colors.len()], x+w/2.0,y+h/2.0,xml_escape(label)));
            }
            return;
        }
        let total = self
            .children
            .values()
            .map(|c| c.value)
            .sum::<f32>()
            .max(f32::EPSILON);
        let horizontal = w >= h;
        let mut offset = 0.0;
        for (name, child) in &self.children {
            let fraction = child.value / total;
            let (cx, cy, cw, ch) = if horizontal {
                let cw = w * fraction;
                let r = (x + offset, y, cw, h);
                offset += cw;
                r
            } else {
                let ch = h * fraction;
                let r = (x, y + offset, w, ch);
                offset += ch;
                r
            };
            if child.children.is_empty() {
                child.draw(
                    Area {
                        x: cx,
                        y: cy,
                        w: cw,
                        h: ch,
                    },
                    depth,
                    colors,
                    out,
                );
            } else {
                out.push_str(&format!("<rect x=\"{cx:.2}\" y=\"{cy:.2}\" width=\"{cw:.2}\" height=\"{ch:.2}\" fill=\"{}\" stroke=\"white\"/><text x=\"{:.2}\" y=\"{:.2}\">{}</text>", colors[depth%colors.len()],cx+4.0,cy+13.0,xml_escape(name)));
                let inset = 14.0_f32.min((ch * 0.25).max(0.0));
                child.draw(
                    Area {
                        x: cx + 2.0,
                        y: cy + inset,
                        w: (cw - 4.0).max(0.0),
                        h: (ch - inset - 2.0).max(0.0),
                    },
                    depth + 1,
                    colors,
                    out,
                );
            }
        }
    }
}

/// Build the chart and palette parts desktop PowerPoint expects beside a ChartEx part.
pub fn build_chartex_styles() -> (String, String) {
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
        .children(entries.into_iter().map(chartex_style_entry));
    let colors = El::new("cs:colorStyle")
        .attr("xmlns:cs", CS)
        .attr("xmlns:a", A)
        .attr("meth", "cycle")
        .attr("id", "10")
        .children((1..=6).map(|n| El::new("a:schemeClr").attr("val", format!("accent{n}"))))
        .child(El::new("cs:variation"));
    (style.to_document(), colors.to_document())
}

fn chartex_style_entry(name: &str) -> El {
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
    let font_size = match name {
        "title" => Some(1800),
        "chartArea" => Some(1300),
        "axisTitle" | "categoryAxis" | "valueAxis" | "legend" | "dataLabel" => Some(1100),
        _ => None,
    };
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
        .children(font_size.map(|size| El::new("cs:defRPr").attr("sz", size)))
}
