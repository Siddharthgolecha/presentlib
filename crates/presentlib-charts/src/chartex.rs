//! Native Office ChartEx parts and vector previews for waterfall, funnel, and treemap.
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
    let n = spec.entries.len();
    let kind = match spec.kind {
        ChartExKind::Waterfall => "waterfall",
        ChartExKind::Funnel => "funnel",
        ChartExKind::Treemap => "treemap",
    };
    let depth = chart_ex_depth(spec);
    let end_cat_col = excel_col(depth - 1);
    let value_col = excel_col(depth);
    let n_plus_1 = n + 1;
    let numeric_type = if spec.kind == ChartExKind::Treemap {
        "size"
    } else {
        "val"
    };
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
    let values = spec
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| format!("<cx:pt idx=\"{i}\">{}</cx:pt>", e.value))
        .collect::<String>();
    let subtotals = spec
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| spec.kind == ChartExKind::Waterfall && e.total)
        .map(|(i, _)| format!("<cx:idx val=\"{i}\"/>"))
        .collect::<String>();
    let title_xml = title
        .filter(|value| !value.trim().is_empty())
        .map(|value| format!("<cx:title pos=\"t\" align=\"ctr\" overlay=\"0\"><cx:tx><cx:txData><cx:v>{}</cx:v></cx:txData></cx:tx></cx:title>", xml_escape(value)))
        .unwrap_or_default();
    let series = chart_series_xml(spec.kind, kind, &value_col, idx, &subtotals);
    let axes = chart_axes_xml(spec.kind);
    let chart_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace xmlns:cx="{CX}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{REL}"><cx:chartData><cx:externalData r:id="rId1"/><cx:data id="0"><cx:strDim type="cat"><cx:f>Sheet1!$A$2:${end_cat_col}${n_plus_1}</cx:f>{string_dims}</cx:strDim><cx:numDim type="{numeric_type}"><cx:f>Sheet1!${value_col}$2:${value_col}${n_plus_1}</cx:f><cx:lvl ptCount="{n}" formatCode="General">{values}</cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart>{title_xml}<cx:plotArea><cx:plotAreaRegion><cx:plotSurface/>{series}</cx:plotAreaRegion>{axes}</cx:plotArea></cx:chart></cx:chartSpace>"#
    );
    let chart_rels_xml = El::new("Relationships")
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
        .to_document();
    Ok(ChartPackage {
        chart_xml,
        chart_rels_xml,
        xlsx_bytes,
    })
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
        cells.push_str(&numeric_cell(depth, row, entry.value));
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

fn excel_col(mut i: usize) -> String {
    let mut chars = Vec::new();
    loop {
        chars.push((b'A' + (i % 26) as u8) as char);
        if i < 26 {
            break;
        }
        i = i / 26 - 1;
    }
    chars.into_iter().rev().collect()
}

fn inline_cell(col: usize, row: usize, value: &str) -> String {
    format!(
        "<c r=\"{}{row}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
        excel_col(col),
        xml_escape(value)
    )
}

fn numeric_cell(col: usize, row: usize, value: f32) -> String {
    format!("<c r=\"{}{row}\"><v>{value}</v></c>", excel_col(col))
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
    let n = spec.entries.len();
    if spec.kind == ChartExKind::Treemap {
        let mut root = TreemapNode::default();
        for e in &spec.entries {
            let path = if e.path.is_empty() {
                vec![e.label.as_str()]
            } else {
                e.path.iter().map(String::as_str).collect()
            };
            root.insert(&path, e.value.max(0.0), &e.label);
        }
        out.push_str("<g class=\"chartex treemap\">");
        let palette = ["#4472C4", "#70AD47", "#ED7D31", "#8064A2", "#4BACC6"];
        root.draw(x, y, w, h, 0, &palette, out);
        out.push_str("</g>");
        return;
    }
    let gap = 8.0;
    let bw = ((w - gap * (n as f32 + 1.0)) / n as f32).max(0.0);
    let mut min_level = 0.0_f32;
    let mut max_level = 0.0_f32;
    let mut level = 0.0_f32;
    for e in &spec.entries {
        level = if e.total { e.value } else { level + e.value };
        min_level = min_level.min(level);
        max_level = max_level.max(level);
    }
    let span = (max_level - min_level).max(1.0);
    let mut cumulative = 0.0_f32;
    out.push_str(&format!("<g class=\"chartex {:?}\">", spec.kind));
    for (i, e) in spec.entries.iter().enumerate() {
        let (yy, hh, color) = match spec.kind {
            ChartExKind::Waterfall => {
                if e.total {
                    cumulative = e.value;
                    let top = e.value.max(0.0);
                    let bottom = e.value.min(0.0);
                    (
                        y + h * (max_level - top) / span,
                        h * (top - bottom) / span,
                        "#4472C4",
                    )
                } else {
                    let before = cumulative;
                    cumulative += e.value;
                    let top = before.max(cumulative);
                    let bottom = before.min(cumulative);
                    (
                        y + h * (max_level - top) / span,
                        h * (top - bottom) / span,
                        if e.value < 0.0 { "#C0504D" } else { "#70AD47" },
                    )
                }
            }
            ChartExKind::Funnel => (y + h * i as f32 / n as f32, h / n as f32 - 2.0, "#4472C4"),
            ChartExKind::Treemap => unreachable!(),
        };
        let ww = if spec.kind == ChartExKind::Funnel {
            let max = spec
                .entries
                .iter()
                .map(|entry| entry.value.abs())
                .fold(1.0_f32, f32::max);
            let width = w * (e.value.abs() / max).clamp(0.08, 1.0);
            x + (w - width) / 2.0
        } else {
            x + gap + (bw + gap) * i as f32
        };
        let width = if spec.kind == ChartExKind::Funnel {
            let max = spec
                .entries
                .iter()
                .map(|entry| entry.value.abs())
                .fold(1.0_f32, f32::max);
            w * (e.value.abs() / max).clamp(0.08, 1.0)
        } else {
            bw
        };
        out.push_str(&format!("<rect x=\"{ww:.2}\" y=\"{yy:.2}\" width=\"{width:.2}\" height=\"{hh:.2}\" fill=\"{color}\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>",ww+width/2.0,(yy+hh/2.0).max(y+12.0),xml_escape(&e.label)));
        if spec.kind == ChartExKind::Waterfall && !e.total {
            let before_y = y + h * (max_level - (cumulative - e.value)) / span;
            out.push_str(&format!("<line x1=\"{:.2}\" y1=\"{before_y:.2}\" x2=\"{:.2}\" y2=\"{before_y:.2}\" stroke=\"#777777\" stroke-dasharray=\"3,2\"/>",ww+bw,ww+bw+gap));
        }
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
        if let Some((head, tail)) = path.split_first() {
            let child = self.children.entry((*head).to_string()).or_default();
            child.value += value;
            if tail.is_empty() {
                child.label = Some(label.to_string());
            }
            child.insert(tail, value, label);
        } else {
            self.label = Some(label.to_string());
        }
    }

    #[allow(clippy::too_many_arguments)] // recursive partitioning carries rectangle and depth state
    fn draw(
        &self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        depth: usize,
        colors: &[&str],
        out: &mut String,
    ) {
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
                child.draw(cx, cy, cw, ch, depth, colors, out);
            } else {
                out.push_str(&format!("<rect x=\"{cx:.2}\" y=\"{cy:.2}\" width=\"{cw:.2}\" height=\"{ch:.2}\" fill=\"{}\" stroke=\"white\"/><text x=\"{:.2}\" y=\"{:.2}\">{}</text>", colors[depth%colors.len()],cx+4.0,cy+13.0,xml_escape(name)));
                let inset = 14.0_f32.min((ch * 0.25).max(0.0));
                child.draw(
                    cx + 2.0,
                    cy + inset,
                    (cw - 4.0).max(0.0),
                    (ch - inset - 2.0).max(0.0),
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
