//! Native Office ChartEx parts and vector previews for waterfall, funnel, and treemap.
use crate::{ChartError, ChartPackage};
use presentlib_ir::text::xml_escape;
use presentlib_ir::{ChartExKind, ChartExSpec, ChartSpec, Theme};
use presentlib_xml::El;

const CX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG_REL: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Build ChartEx using the MS-ODRAWXML CT_ChartSpace sequence and ChartEx part relationship.
pub fn build_ooxml_chartex(spec: &ChartExSpec, idx: usize) -> Result<ChartPackage, ChartError> {
    let mut data = ChartSpec::default();
    data.categories = spec.entries.iter().map(|e| e.label.clone()).collect();
    data.series.push(presentlib_ir::ChartSeries {
        name: "Values".into(),
        values: spec.entries.iter().map(|e| e.value).collect(),
        ..Default::default()
    });
    let xlsx_bytes = crate::build_chart_xlsx(&data)?;
    let n = spec.entries.len();
    let kind = match spec.kind {
        ChartExKind::Waterfall => "waterfall",
        ChartExKind::Funnel => "funnel",
        ChartExKind::Treemap => "treemap",
    };
    let depth = spec
        .entries
        .iter()
        .map(|e| e.path.len())
        .max()
        .unwrap_or(0)
        .max(1);
    let mut string_dims = String::new();
    for level in 0..depth {
        let labels = spec
            .entries
            .iter()
            .enumerate()
            .map(|(i, e)| {
                let text = if e.path.is_empty() {
                    e.label.as_str()
                } else {
                    e.path.get(level).map(String::as_str).unwrap_or("")
                };
                format!(
                    "<cx:pt idx=\"{i}\"><cx:v>{}</cx:v></cx:pt>",
                    xml_escape(text)
                )
            })
            .collect::<String>();
        string_dims.push_str(&format!("<cx:lvl ptCount=\"{n}\">{labels}</cx:lvl>"));
    }
    let values = spec
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| format!("<cx:pt idx=\"{i}\"><cx:v>{}</cx:v></cx:pt>", e.value))
        .collect::<String>();
    let subtotals = spec
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.total)
        .map(|(i, _)| format!("<cx:idx val=\"{i}\"/>"))
        .collect::<String>();
    let chart_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<cx:chartSpace xmlns:cx="{CX}" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="{REL}" version="1.1"><cx:chartData><cx:externalData r:id="rId1"/><cx:data id="0"><cx:strDim type="cat">{string_dims}</cx:strDim><cx:numDim type="val"><cx:lvl ptCount="{n}" formatCode="General">{values}</cx:lvl></cx:numDim></cx:data></cx:chartData><cx:chart><cx:plotArea><cx:plotAreaRegion><cx:series layoutId="{kind}"><cx:dataId val="0"/><cx:layoutPr><cx:subtotals>{subtotals}</cx:subtotals></cx:layoutPr></cx:series></cx:plotAreaRegion></cx:plotArea></cx:chart></cx:chartSpace>"#
    );
    let chart_rels_xml = El::new("Relationships")
        .attr("xmlns", PKG_REL)
        .child(
            El::new("Relationship")
                .attr("Id", "rId1")
                .attr("Type", format!("{REL}/package"))
                .attr("Target", format!("../embeddings/chart{idx}.xlsx")),
        )
        .to_document();
    Ok(ChartPackage {
        chart_xml,
        chart_rels_xml,
        xlsx_bytes,
    })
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
    let gap = 8.0;
    let bw = (w - gap * (n as f32 + 1.0)) / n as f32;
    let max = spec
        .entries
        .iter()
        .map(|e| e.value.abs())
        .fold(1.0_f32, f32::max);
    let mut cumulative = 0.0_f32;
    out.push_str(&format!("<g class=\"chartex {:?}\">", spec.kind));
    for (i, e) in spec.entries.iter().enumerate() {
        let xx = x + gap + (bw + gap) * i as f32;
        let (yy, hh, color) = match spec.kind {
            ChartExKind::Waterfall => {
                let before = cumulative;
                if e.total {
                    (y + h * (1.0 - e.value / max), h * e.value / max, "#4472C4")
                } else {
                    cumulative += e.value;
                    let top = before.max(cumulative);
                    let bottom = before.min(cumulative);
                    (
                        y + h * (1.0 - top / max),
                        h * (top - bottom) / max,
                        if e.value < 0.0 { "#C0504D" } else { "#70AD47" },
                    )
                }
            }
            ChartExKind::Funnel => {
                let hh = h * (e.value / max).clamp(0.06, 1.0);
                (y + (h - hh) / 2.0, hh, "#4472C4")
            }
            ChartExKind::Treemap => {
                let cols = (n as f32).sqrt().ceil() as usize;
                let rows = n.div_ceil(cols);
                let ch = h / rows as f32;
                (y + (i / cols) as f32 * ch, ch - 2.0, "#70AD47")
            }
        };
        let xx = if spec.kind == ChartExKind::Treemap {
            x + (i as f32 % ((n as f32).sqrt().ceil())) * w / (n as f32).sqrt().ceil()
        } else {
            xx
        };
        let ww = if spec.kind == ChartExKind::Treemap {
            w / (n as f32).sqrt().ceil() - 2.0
        } else {
            bw
        };
        out.push_str(&format!("<rect x=\"{xx:.2}\" y=\"{yy:.2}\" width=\"{ww:.2}\" height=\"{hh:.2}\" fill=\"{color}\"/><text x=\"{:.2}\" y=\"{:.2}\" text-anchor=\"middle\">{}</text>",xx+ww/2.0,(yy+hh/2.0).max(y+12.0),xml_escape(&e.label)));
    }
    out.push_str("</g>");
}
