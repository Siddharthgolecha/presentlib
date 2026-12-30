//! Chart settings that must survive decompile and rebuild.

use std::io::{Read, Seek};

use roxmltree::{Document, Node};
use zip::ZipArchive;

use crate::pipeline::CliResult;

use super::package::{internal_xml_targets, parse_part, read_part, read_slide_relationships};

const CHART: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const CHARTEX: &str = "http://schemas.microsoft.com/office/drawing/2014/chartex";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(super) fn signatures(
    slide_doc: &Document<'_>,
    slide: usize,
    archive: &mut ZipArchive<impl Read + Seek>,
    remaining: &mut u64,
) -> CliResult<Vec<String>> {
    let charts: Vec<_> = slide_doc
        .descendants()
        .filter(|node| node.has_tag_name((CHART, "chart")) || node.has_tag_name((CHARTEX, "chart")))
        .collect();
    if charts.is_empty() {
        return Ok(Vec::new());
    }
    let rels = read_slide_relationships(archive, slide, remaining)?;
    let rels = rels.as_deref().map(parse_part).transpose()?;
    let targets = internal_xml_targets(rels.as_ref(), "../charts/");

    let mut out = Vec::new();
    for (ordinal, chart) in charts.into_iter().enumerate() {
        if let Some(part) = chart.attribute((REL, "id")).and_then(|id| targets.get(id))
            && let Some(xml) = read_part(archive, &format!("ppt/charts/{part}"), remaining)?
        {
            let doc = parse_part(&xml)?;
            if chart.has_tag_name((CHARTEX, "chart")) {
                push_chartex_signatures(&doc, ordinal + 1, &mut out);
            } else {
                push_chart_signatures(&doc, ordinal + 1, &mut out);
            }
        }
    }
    Ok(out)
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children()
        .find(|node| node.has_tag_name((CHART, name)))
}

fn val<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    child(node, name)?.attribute("val")
}

fn push_chart_signatures(doc: &Document<'_>, ordinal: usize, out: &mut Vec<String>) {
    let Some(plot) = child(doc.root_element(), "chart").and_then(|chart| child(chart, "plotArea"))
    else {
        return;
    };
    out.push(format!("chart {ordinal} frame"));
    if let Some(legend) = plot
        .parent_element()
        .and_then(|chart| child(chart, "legend"))
    {
        for entry in legend
            .children()
            .filter(|n| n.has_tag_name((CHART, "legendEntry")))
        {
            if matches!(val(entry, "delete"), Some("1" | "true")) {
                let index = val(entry, "idx").unwrap_or("?");
                out.push(format!("chart {ordinal} legend entry {index} hidden"));
            }
        }
    }

    for node in plot.children().filter(Node::is_element) {
        let name = node.tag_name().name();
        if name == "catAx"
            && let Some(position) = val(node, "tickLblPos")
        {
            let side = val(node, "axPos").unwrap_or("?");
            out.push(format!(
                "chart {ordinal} category axis {side} tickLblPos={position}"
            ));
        }
        if name == "valAx" || name == "dateAx" {
            let pos = val(node, "axPos").unwrap_or("?");
            if let Some(format) =
                child(node, "numFmt").and_then(|format| format.attribute("formatCode"))
            {
                out.push(format!("chart {ordinal} axis {pos} format={format:?}"));
            }
            for unit in ["majorUnit", "minorUnit"] {
                push_number(
                    out,
                    &format!("chart {ordinal} axis {pos} {unit}"),
                    val(node, unit),
                );
            }
            if let Some(scaling) = child(node, "scaling") {
                for bound in ["min", "max", "logBase"] {
                    push_number(
                        out,
                        &format!("chart {ordinal} axis {pos} {bound}"),
                        val(scaling, bound),
                    );
                }
            }
        }
        if name.ends_with("Chart") {
            push_number(
                out,
                &format!("chart {ordinal} {name} gapWidth"),
                val(node, "gapWidth"),
            );
            let plot_labels = child(node, "dLbls");
            for s in node
                .children()
                .filter(|node| node.has_tag_name((CHART, "ser")))
            {
                let index = val(s, "idx").unwrap_or("?");
                let prefix = format!("chart {ordinal} series {index}");
                if name == "barChart"
                    && let Some(invert) = val(s, "invertIfNegative")
                {
                    out.push(format!("{prefix} invertIfNegative={invert}"));
                }
                if matches!(name, "lineChart" | "scatterChart") {
                    let smooth = child(s, "smooth").or_else(|| child(node, "smooth"));
                    let mode = smooth.map_or("implicit", |value| {
                        if matches!(value.attribute("val"), Some("0" | "false")) {
                            "false"
                        } else {
                            "true"
                        }
                    });
                    out.push(format!("{prefix} smooth={mode}"));
                }
                if name == "scatterChart" {
                    let connect = child(s, "spPr")
                        .and_then(|props| props.children().find(|node| node.has_tag_name("ln")))
                        .map_or_else(
                            || {
                                matches!(
                                    val(node, "scatterStyle"),
                                    Some("line" | "lineMarker" | "smooth" | "smoothMarker")
                                )
                            },
                            |line| !line.children().any(|child| child.has_tag_name("noFill")),
                        );
                    out.push(format!("{prefix} scatter connects points={connect}"));
                }
                push_error_bars(s, &prefix, out);
                if let Some(labels) = child(s, "dLbls").or(plot_labels) {
                    data_labels(labels, &prefix, out);
                    for point in labels
                        .children()
                        .filter(|node| node.has_tag_name((CHART, "dLbl")))
                    {
                        let index = val(point, "idx").unwrap_or("?");
                        data_labels(point, &format!("{prefix} point {index}"), out);
                    }
                }
            }
        }
    }
}

fn push_error_bars(series: Node<'_, '_>, prefix: &str, out: &mut Vec<String>) {
    for bars in series
        .children()
        .filter(|node| node.has_tag_name((CHART, "errBars")))
    {
        let axis = val(bars, "errDir").unwrap_or("?");
        let direction = val(bars, "errBarType").unwrap_or("?");
        let kind = val(bars, "errValType").unwrap_or("?");
        let name = format!("{prefix} error bars axis={axis} direction={direction} type={kind}");
        out.push(name.clone());
        if let Some(color) = child(bars, "spPr")
            .and_then(|props| {
                props
                    .descendants()
                    .find(|node| node.has_tag_name("srgbClr"))
            })
            .and_then(|node| node.attribute("val"))
        {
            out.push(format!("{name} color={color}"));
        }
        push_number(out, &format!("{name} value"), val(bars, "val"));
        if kind == "cust" {
            for side in ["plus", "minus"] {
                if direction != "both" && direction != side {
                    continue;
                }
                let points = child(bars, side).into_iter().flat_map(|range| {
                    range
                        .descendants()
                        .filter(|node| node.has_tag_name((CHART, "pt")))
                });
                for point in points {
                    if let Some(i) = point.attribute("idx") {
                        push_number(
                            out,
                            &format!("{name} {side}[{i}]"),
                            child(point, "v").and_then(|v| v.text()),
                        );
                    }
                }
            }
        }
    }
}

fn push_chartex_signatures(doc: &Document<'_>, ordinal: usize, out: &mut Vec<String>) {
    out.push(format!("chart {ordinal} ChartEx frame"));
    for node in doc
        .descendants()
        .filter(|node| node.tag_name().namespace() == Some(CHARTEX))
    {
        let parent_id = || {
            node.parent_element()
                .and_then(|parent| parent.attribute("id"))
                .unwrap_or("?")
        };
        match node.tag_name().name() {
            "catScaling" | "valScaling" => {
                for name in ["min", "max", "majorUnit", "minorUnit", "gapWidth"] {
                    push_number(
                        out,
                        &format!("chart {ordinal} ChartEx axis {} {name}", parent_id()),
                        node.attribute(name),
                    );
                }
            }
            "tickLabels" => out.push(format!(
                "chart {ordinal} ChartEx axis {} visible",
                parent_id()
            )),
            "dataLabels" => {
                out.push(format!("chart {ordinal} ChartEx data labels"));
                if let Some(color) = node
                    .children()
                    .find(|child| child.has_tag_name((CHARTEX, "txPr")))
                    .and_then(text_fill_color)
                {
                    out.push(format!("chart {ordinal} ChartEx data label color={color}"));
                }
                if let Some(format) = node
                    .children()
                    .find(|child| child.has_tag_name((CHARTEX, "numFmt")))
                    .and_then(|format| format.attribute("formatCode"))
                {
                    out.push(format!(
                        "chart {ordinal} ChartEx data label format={format:?}"
                    ));
                }
            }
            _ => {}
        }
    }
}

fn push_number(out: &mut Vec<String>, key: &str, value: Option<&str>) {
    if let Some(value) = value.and_then(|value| value.parse::<f64>().ok()) {
        out.push(format!("{key}={value}"));
    }
}

fn data_labels(labels: Node<'_, '_>, prefix: &str, out: &mut Vec<String>) {
    if let Some(position) = val(labels, "dLblPos") {
        out.push(format!("{prefix} data label position={position}"));
    }
    for flag in ["showVal", "showPercent", "delete"] {
        if matches!(val(labels, flag), Some("1" | "true")) {
            out.push(format!("{prefix} data labels {flag}=true"));
        }
    }
    if let Some(format) = child(labels, "numFmt").and_then(|node| node.attribute("formatCode")) {
        out.push(format!("{prefix} data label format={format:?}"));
    }
    if let Some(color) = child(labels, "txPr").and_then(text_fill_color) {
        out.push(format!("{prefix} data label color={color}"));
    }
}

fn text_fill_color<'doc>(props: Node<'doc, '_>) -> Option<&'doc str> {
    props
        .descendants()
        .find(|node| node.has_tag_name("solidFill"))?
        .children()
        .find(Node::is_element)?
        .attribute("val")
}
