//! Unified OOXML `<c:chartSpace>` generator supporting all 14 standard PowerPoint chart kinds
//! with embedded `.xlsx` workbook references so PowerPoint's "Edit Data" works natively.

use presentlib_ir::{
    AxisPos, AxisScale, ChartAxis, ChartKind, ChartSeries, ChartSpec, Color, LegendPos, Theme,
};

use crate::xlsx::{build_chart_xlsx, col_letter};
use crate::{ChartError, ChartPackage, resolve_palette, xml_escape};

/// Build a complete OOXML chart package (`chart.xml`, `chart.xml.rels`, and embedded `.xlsx`).
pub fn build_ooxml_chart(
    spec: &ChartSpec,
    chart_idx: usize,
    theme: &Theme,
) -> Result<ChartPackage, ChartError> {
    let xlsx_bytes = build_chart_xlsx(spec)?;
    let chart_xml = build_chart_xml(spec, theme);
    let chart_rels_xml = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/package" Target="../embeddings/chart{chart_idx}.xlsx"/>
</Relationships>
"#
    );
    Ok(ChartPackage {
        chart_xml,
        chart_rels_xml,
        xlsx_bytes,
    })
}

fn build_chart_xml(spec: &ChartSpec, theme: &Theme) -> String {
    let layout_xml = spec
        .plot_area
        .map(|pa| {
            format!(
                r#"      <c:layout>
        <c:manualLayout>
          <c:layoutTarget val="inner"/>
          <c:xMode val="edge"/>
          <c:yMode val="edge"/>
          <c:x val="{:.4}"/>
          <c:y val="{:.4}"/>
          <c:w val="{:.4}"/>
          <c:h val="{:.4}"/>
        </c:manualLayout>
      </c:layout>
"#,
                pa.x, pa.y, pa.w, pa.h
            )
        })
        .unwrap_or_else(|| {
            if matches!(spec.kind, ChartKind::Doughnut | ChartKind::Pie) && !spec.legend.visible {
                r#"      <c:layout>
        <c:manualLayout>
          <c:layoutTarget val="inner"/>
          <c:xMode val="edge"/>
          <c:yMode val="edge"/>
          <c:x val="0.04"/>
          <c:y val="0.04"/>
          <c:w val="0.92"/>
          <c:h val="0.92"/>
        </c:manualLayout>
      </c:layout>
"#
                .to_string()
            } else {
                String::new()
            }
        });

    let plot_body = match spec.kind {
        ChartKind::Pie | ChartKind::Doughnut => build_radial_plot(spec, theme),
        ChartKind::Scatter => build_scatter_plot(spec, theme),
        ChartKind::Bubble => build_bubble_plot(spec, theme),
        ChartKind::Radar => build_radar_plot(spec, theme),
        ChartKind::Line => build_line_plot(spec, theme),
        ChartKind::Area | ChartKind::StackedArea => build_area_plot(spec, theme),
        ChartKind::Bar
        | ChartKind::Column
        | ChartKind::StackedBar
        | ChartKind::StackedColumn
        | ChartKind::StackedBar100
        | ChartKind::StackedColumn100 => build_bar_plot(spec, theme),
    };

    let title_xml = match &spec.title {
        Some(t) if !t.is_empty() => format!(
            r#"    <c:title>
      <c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn="ctr"/><a:r><a:rPr lang="en-US" sz="1400" b="1"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx>
      <c:overlay val="0"/>
    </c:title>
"#,
            xml_escape(t)
        ),
        _ => "    <c:autoTitleDeleted val=\"1\"/>\n".to_string(),
    };

    let show_legend = spec.legend.visible
        && (spec.series.len() > 1
            || (matches!(spec.kind, ChartKind::Pie | ChartKind::Doughnut)
                && !spec.categories.is_empty()));
    let legend_xml = if show_legend {
        let pos = match spec.legend.pos {
            LegendPos::Top => "t",
            LegendPos::Bottom => "b",
            LegendPos::Left => "l",
            LegendPos::Right => "r",
        };
        format!("    <c:legend><c:legendPos val=\"{pos}\"/><c:overlay val=\"0\"/></c:legend>\n")
    } else {
        String::new()
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <c:roundedCorners val="0"/>
  <c:chart>
{title_xml}    <c:plotArea>
{layout_xml}{plot_body}
    </c:plotArea>
{legend_xml}    <c:plotVisOnly val="1"/>
  </c:chart>
  <c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr>
  <c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData>
</c:chartSpace>
"#
    )
}

fn dlbls_xml(
    show_val: bool,
    show_pct: bool,
    color: Option<Color>,
    fmt: Option<&str>,
    label_points: &[usize],
) -> String {
    let tx_pr = color
        .map(|c| {
            format!(
                "<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr sz=\"1050\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>",
                c.to_ooxml_hex()
            )
        })
        .unwrap_or_default();
    let num_fmt = fmt
        .map(|f| {
            format!(
                "<c:numFmt formatCode=\"{}\" sourceLinked=\"0\"/>",
                xml_escape(f)
            )
        })
        .unwrap_or_default();
    if !label_points.is_empty() {
        let mut pts_xml = String::new();
        for &idx in label_points {
            pts_xml.push_str(&format!(
                "<c:dLbl><c:idx val=\"{idx}\"/>{num_fmt}{tx_pr}<c:showLegendKey val=\"0\"/><c:showVal val=\"1\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"{}\"/></c:dLbl>",
                if show_pct { "1" } else { "0" }
            ));
        }
        return format!(
            "<c:dLbls>{pts_xml}{num_fmt}{tx_pr}<c:showLegendKey val=\"0\"/><c:showVal val=\"0\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"0\"/></c:dLbls>"
        );
    }
    format!(
        "<c:dLbls>{num_fmt}{tx_pr}<c:showLegendKey val=\"0\"/><c:showVal val=\"{}\"/><c:showCatName val=\"0\"/><c:showSerName val=\"0\"/><c:showPercent val=\"{}\"/></c:dLbls>",
        if show_val { "1" } else { "0" },
        if show_pct { "1" } else { "0" }
    )
}

fn cat_ref_xml(categories: &[String], count: usize) -> String {
    let n = categories.len().max(count);
    let end_row = n + 1;
    let mut pts = String::new();
    for i in 0..n {
        let lbl = categories
            .get(i)
            .cloned()
            .unwrap_or_else(|| format!("Item {}", i + 1));
        pts.push_str(&format!(
            "            <c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>\n",
            xml_escape(&lbl)
        ));
    }
    format!(
        "          <c:cat><c:strRef><c:f>Sheet1!$A$2:$A${end_row}</c:f><c:strCache><c:ptCount val=\"{n}\"/>\n{pts}          </c:strCache></c:strRef></c:cat>"
    )
}

fn num_ref_xml(tag: &str, col_idx: usize, values: &[f32]) -> String {
    let col = col_letter(col_idx);
    let end_row = values.len() + 1;
    let mut pts = String::new();
    for (i, &v) in values.iter().enumerate() {
        pts.push_str(&format!(
            "            <c:pt idx=\"{i}\"><c:v>{v}</c:v></c:pt>\n"
        ));
    }
    format!(
        "          <{tag}><c:numRef><c:f>Sheet1!${col}$2:${col}${end_row}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val=\"{}\"/>\n{pts}          </c:numCache></c:numRef></{tag}>",
        values.len()
    )
}

fn series_tx_ref(col_idx: usize, name: &str) -> String {
    let col = col_letter(col_idx);
    format!(
        "          <c:tx><c:strRef><c:f>Sheet1!${col}$1</c:f><c:strCache><c:ptCount val=\"1\"/><c:pt idx=\"0\"><c:v>{}</c:v></c:pt></c:strCache></c:strRef></c:tx>",
        xml_escape(name)
    )
}

fn build_category_series_xml(spec: &ChartSpec, theme: &Theme, is_line: bool) -> String {
    let mut out = String::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let color = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
        let sp_pr = if is_line {
            format!(
                "<c:spPr><a:ln w=\"25400\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></c:spPr>",
                color.to_ooxml_hex()
            )
        } else {
            format!(
                "<c:spPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr>",
                color.to_ooxml_hex()
            )
        };
        let show_val = s.show_values.unwrap_or(spec.data_labels.visible);
        let lbl_clr = s
            .label_color
            .as_deref()
            .or(spec.data_labels.color.as_deref())
            .and_then(|c| theme.resolve_color(c));
        let fmt = s.format.as_deref().or(spec.data_labels.format.as_deref());
        let dlbls = dlbls_xml(
            show_val,
            spec.data_labels.show_percent,
            lbl_clr,
            fmt,
            &s.label_points,
        );
        let col_idx = s_idx + 1;
        let name = if s.name.is_empty() {
            format!("Series {}", s_idx + 1)
        } else {
            s.name.clone()
        };
        out.push_str(&format!(
            "        <c:ser>\n          <c:idx val=\"{s_idx}\"/>\n          <c:order val=\"{s_idx}\"/>\n{}\n          {sp_pr}\n          {dlbls}\n{}\n{}\n        </c:ser>\n",
            series_tx_ref(col_idx, &name),
            cat_ref_xml(&spec.categories, s.values.len()),
            num_ref_xml("c:val", col_idx, &s.values)
        ));
    }
    out
}

fn find_axis(axes: &[ChartAxis], pos: AxisPos) -> Option<&ChartAxis> {
    axes.iter().find(|a| a.pos == pos)
}

fn axes_xml(spec: &ChartSpec, horizontal_bars: bool) -> String {
    let (cat_pos, val_pos) = if horizontal_bars {
        (AxisPos::Left, AxisPos::Bottom)
    } else {
        (AxisPos::Bottom, AxisPos::Left)
    };
    let cat_ax = find_axis(&spec.axes, cat_pos);
    let val_ax = find_axis(&spec.axes, val_pos);

    let cat_del = if cat_ax.is_some_and(|a| !a.visible) {
        "1"
    } else {
        "0"
    };
    let val_del = if val_ax.is_some_and(|a| !a.visible) {
        "1"
    } else {
        "0"
    };
    let val_grid = if val_ax.is_none_or(|a| a.gridlines) {
        "<c:majorGridlines/>"
    } else {
        ""
    };
    let cat_pos_str = match cat_pos {
        AxisPos::Left => "l",
        AxisPos::Bottom => "b",
        AxisPos::Top => "t",
        AxisPos::Right => "r",
    };
    let val_pos_str = match val_pos {
        AxisPos::Left => "l",
        AxisPos::Bottom => "b",
        AxisPos::Top => "t",
        AxisPos::Right => "r",
    };
    let log_tag = val_ax
        .filter(|a| a.scale == AxisScale::Log)
        .map(|a| format!("<c:logBase val=\"{}\"/>", a.log_base.unwrap_or(10.0)))
        .unwrap_or_default();
    let val_scaling = format!(
        "<c:scaling>{log_tag}<c:orientation val=\"minMax\"/>{}{}</c:scaling>",
        val_ax
            .and_then(|a| a.max)
            .map(|m| format!("<c:max val=\"{m}\"/>"))
            .unwrap_or_default(),
        val_ax
            .and_then(|a| a.min)
            .map(|m| format!("<c:min val=\"{m}\"/>"))
            .unwrap_or_default()
    );
    let axis_title = |ax: Option<&ChartAxis>| -> String {
        ax.and_then(|a| a.title.as_deref())
            .map(|t| {
                format!(
                    "<c:title><c:tx><c:rich><a:bodyPr/><a:lstStyle/><a:p><a:r><a:rPr lang=\"en-US\" sz=\"1000\"/><a:t>{}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val=\"0\"/></c:title>",
                    xml_escape(t)
                )
            })
            .unwrap_or_default()
    };

    format!(
        r#"      <c:catAx>
        <c:axId val="1001"/><c:scaling><c:orientation val="minMax"/></c:scaling><c:delete val="{cat_del}"/><c:axPos val="{cat_pos_str}"/>{}
        <c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/>
      </c:catAx>
      <c:valAx>
        <c:axId val="1002"/>{val_scaling}<c:delete val="{val_del}"/><c:axPos val="{val_pos_str}"/>{val_grid}{}
        <c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/>
      </c:valAx>"#,
        axis_title(cat_ax),
        axis_title(val_ax)
    )
}

fn build_bar_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let horizontal = matches!(
        spec.kind,
        ChartKind::Bar | ChartKind::StackedBar | ChartKind::StackedBar100
    );
    let dir = if horizontal { "bar" } else { "col" };
    let grouping = match spec.kind {
        ChartKind::StackedBar | ChartKind::StackedColumn => "stacked",
        ChartKind::StackedBar100 | ChartKind::StackedColumn100 => "percentStacked",
        _ => "clustered",
    };
    let overlap = if grouping != "clustered" {
        "        <c:overlap val=\"100\"/>\n"
    } else {
        ""
    };
    let ser = build_category_series_xml(spec, theme, false);
    let ref_overlay = build_ref_lines_overlay_xml(spec, theme);
    format!(
        "      <c:barChart>\n        <c:barDir val=\"{dir}\"/>\n        <c:grouping val=\"{grouping}\"/>\n        <c:varyColors val=\"0\"/>\n{ser}        <c:gapWidth val=\"{}\"/>\n{overlap}        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:barChart>\n{ref_overlay}{}",
        spec.gap_width.min(500),
        axes_xml(spec, horizontal)
    )
}

fn build_line_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let ser = build_category_series_xml(spec, theme, true);
    let ref_overlay = build_ref_lines_overlay_xml(spec, theme);
    format!(
        "      <c:lineChart>\n        <c:grouping val=\"standard\"/>\n        <c:varyColors val=\"0\"/>\n{ser}        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:lineChart>\n{ref_overlay}{}",
        axes_xml(spec, false)
    )
}

fn build_area_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let grouping = if spec.kind == ChartKind::StackedArea {
        "stacked"
    } else {
        "standard"
    };
    let ser = build_category_series_xml(spec, theme, false);
    let ref_overlay = build_ref_lines_overlay_xml(spec, theme);
    format!(
        "      <c:areaChart>\n        <c:grouping val=\"{grouping}\"/>\n        <c:varyColors val=\"0\"/>\n{ser}        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:areaChart>\n{ref_overlay}{}",
        axes_xml(spec, false)
    )
}

fn build_ref_lines_overlay_xml(spec: &ChartSpec, theme: &Theme) -> String {
    if spec.ref_lines.is_empty() {
        return String::new();
    }
    let n_cats = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(1),
    );
    let base_idx = spec.series.len();
    let mut sers = String::new();
    for (r_idx, rl) in spec.ref_lines.iter().enumerate() {
        let idx = base_idx + r_idx;
        let clr = rl
            .color
            .as_deref()
            .and_then(|c| theme.resolve_color(c))
            .unwrap_or(Color::DEFAULT_MUTED);
        let dash = if rl.dashed {
            "<a:prstDash val=\"dash\"/>"
        } else {
            ""
        };
        let title = rl.label.as_deref().unwrap_or("Reference");
        let mut cat_pts = String::new();
        let mut val_pts = String::new();
        for i in 0..n_cats {
            let lbl = spec
                .categories
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("Item {}", i + 1));
            cat_pts.push_str(&format!(
                "<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>",
                xml_escape(&lbl)
            ));
            val_pts.push_str(&format!("<c:pt idx=\"{i}\"><c:v>{}</c:v></c:pt>", rl.value));
        }
        sers.push_str(&format!(
            "        <c:ser>\n          <c:idx val=\"{idx}\"/>\n          <c:order val=\"{idx}\"/>\n          <c:tx><c:v>{}</c:v></c:tx>\n          <c:spPr><a:ln w=\"19050\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>{dash}</a:ln></c:spPr>\n          <c:marker><c:symbol val=\"none\"/></c:marker>\n          <c:cat><c:strLit><c:ptCount val=\"{n_cats}\"/>{cat_pts}</c:strLit></c:cat>\n          <c:val><c:numLit><c:formatCode>General</c:formatCode><c:ptCount val=\"{n_cats}\"/>{val_pts}</c:numLit></c:val>\n        </c:ser>\n",
            xml_escape(title),
            clr.to_ooxml_hex()
        ));
    }
    format!(
        "      <c:lineChart>\n        <c:grouping val=\"standard\"/>\n        <c:varyColors val=\"0\"/>\n{sers}        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:lineChart>\n"
    )
}

fn build_radar_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let ser = build_category_series_xml(spec, theme, true);
    format!(
        "      <c:radarChart>\n        <c:radarStyle val=\"marker\"/>\n        <c:varyColors val=\"0\"/>\n{ser}        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:radarChart>\n{}",
        axes_xml(spec, false)
    )
}

fn build_radial_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let s = spec.series.first();
    let values: &[f32] = s.map(|sr| sr.values.as_slice()).unwrap_or(&[]);
    let mut dpts = String::new();
    for (i, _) in values.iter().enumerate() {
        let color = resolve_palette(theme, spec.colors.get(i).map(|c| c.as_str()), i);
        dpts.push_str(&format!(
            "          <c:dPt><c:idx val=\"{i}\"/><c:spPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:dPt>\n",
            color.to_ooxml_hex()
        ));
    }
    let show_val = s
        .and_then(|sr| sr.show_values)
        .unwrap_or(spec.data_labels.visible);
    let lbl_clr = s
        .and_then(|sr| sr.label_color.as_deref())
        .or(spec.data_labels.color.as_deref())
        .and_then(|c| theme.resolve_color(c))
        .or(Some(Color::WHITE));
    let dlbls = dlbls_xml(
        show_val,
        spec.data_labels.show_percent,
        lbl_clr,
        spec.data_labels.format.as_deref(),
        s.map(|sr| sr.label_points.as_slice()).unwrap_or(&[]),
    );
    let (tag, extra) = if spec.kind == ChartKind::Doughnut {
        (
            "c:doughnutChart",
            format!(
                "        <c:firstSliceAng val=\"{}\"/>\n        <c:holeSize val=\"{}\"/>\n",
                spec.first_angle % 360,
                spec.hole_pct.clamp(10, 90)
            ),
        )
    } else {
        (
            "c:pieChart",
            format!(
                "        <c:firstSliceAng val=\"{}\"/>\n",
                spec.first_angle % 360
            ),
        )
    };
    format!(
        "      <{tag}>\n        <c:varyColors val=\"1\"/>\n        <c:ser>\n          <c:idx val=\"0\"/>\n          <c:order val=\"0\"/>\n{dpts}          {dlbls}\n{}\n{}\n        </c:ser>\n{extra}      </{tag}>",
        cat_ref_xml(&spec.categories, values.len()),
        num_ref_xml("c:val", 1, values)
    )
}

fn xy_axes_xml(spec: &ChartSpec) -> String {
    let x_ax = find_axis(&spec.axes, AxisPos::Bottom);
    let y_ax = find_axis(&spec.axes, AxisPos::Left);
    let x_del = if x_ax.is_some_and(|a| !a.visible) {
        "1"
    } else {
        "0"
    };
    let y_del = if y_ax.is_some_and(|a| !a.visible) {
        "1"
    } else {
        "0"
    };
    let y_grid = if y_ax.is_none_or(|a| a.gridlines) {
        "<c:majorGridlines/>"
    } else {
        ""
    };
    let x_log = x_ax
        .filter(|a| a.scale == AxisScale::Log)
        .map(|a| format!("<c:logBase val=\"{}\"/>", a.log_base.unwrap_or(10.0)))
        .unwrap_or_default();
    let y_log = y_ax
        .filter(|a| a.scale == AxisScale::Log)
        .map(|a| format!("<c:logBase val=\"{}\"/>", a.log_base.unwrap_or(10.0)))
        .unwrap_or_default();
    format!(
        r#"      <c:valAx>
        <c:axId val="1001"/><c:scaling>{x_log}<c:orientation val="minMax"/></c:scaling><c:delete val="{x_del}"/><c:axPos val="b"/>
        <c:tickLblPos val="nextTo"/><c:crossAx val="1002"/><c:crosses val="autoZero"/>
      </c:valAx>
      <c:valAx>
        <c:axId val="1002"/><c:scaling>{y_log}<c:orientation val="minMax"/></c:scaling><c:delete val="{y_del}"/><c:axPos val="l"/>{y_grid}
        <c:tickLblPos val="nextTo"/><c:crossAx val="1001"/><c:crosses val="autoZero"/>
      </c:valAx>"#
    )
}

fn xy_series_x(s: &ChartSeries) -> Vec<f32> {
    if !s.x_values.is_empty() {
        s.x_values.clone()
    } else {
        (1..=s.values.len()).map(|i| i as f32).collect()
    }
}

fn build_scatter_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let mut ser_xml = String::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let color = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
        let xs = xy_series_x(s);
        let base_col = s_idx * 2;
        let name = if s.name.is_empty() {
            format!("Series {}", s_idx + 1)
        } else {
            s.name.clone()
        };
        ser_xml.push_str(&format!(
            "        <c:ser>\n          <c:idx val=\"{s_idx}\"/>\n          <c:order val=\"{s_idx}\"/>\n{}\n          <c:spPr><a:ln><a:noFill/></a:ln></c:spPr>\n          <c:marker><c:symbol val=\"circle\"/><c:size val=\"7\"/><c:spPr><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:ln><a:noFill/></a:ln></c:spPr></c:marker>\n{}\n{}\n        </c:ser>\n",
            series_tx_ref(base_col + 1, &name),
            color.to_ooxml_hex(),
            num_ref_xml("c:xVal", base_col, &xs),
            num_ref_xml("c:yVal", base_col + 1, &s.values),
        ));
    }
    format!(
        "      <c:scatterChart>\n        <c:scatterStyle val=\"lineMarker\"/>\n        <c:varyColors val=\"0\"/>\n{ser_xml}        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:scatterChart>\n{}",
        xy_axes_xml(spec)
    )
}

fn build_bubble_plot(spec: &ChartSpec, theme: &Theme) -> String {
    let mut ser_xml = String::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let color = resolve_palette(
            theme,
            s.color
                .as_deref()
                .or_else(|| spec.colors.get(s_idx).map(|c| c.as_str())),
            s_idx,
        );
        let xs = xy_series_x(s);
        let sizes: Vec<f32> = if !s.sizes.is_empty() {
            s.sizes.clone()
        } else {
            vec![10.0; s.values.len()]
        };
        let base_col = s_idx * 3;
        let name = if s.name.is_empty() {
            format!("Series {}", s_idx + 1)
        } else {
            s.name.clone()
        };
        ser_xml.push_str(&format!(
            "        <c:ser>\n          <c:idx val=\"{s_idx}\"/>\n          <c:order val=\"{s_idx}\"/>\n{}\n          <c:spPr><a:solidFill><a:srgbClr val=\"{}\"><a:alpha val=\"75000\"/></a:srgbClr></a:solidFill><a:ln w=\"9525\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill></a:ln></c:spPr>\n{}\n{}\n{}\n        </c:ser>\n",
            series_tx_ref(base_col + 1, &name),
            color.to_ooxml_hex(),
            color.to_ooxml_hex(),
            num_ref_xml("c:xVal", base_col, &xs),
            num_ref_xml("c:yVal", base_col + 1, &s.values),
            num_ref_xml("c:bubbleSize", base_col + 2, &sizes),
        ));
    }
    format!(
        "      <c:bubbleChart>\n        <c:varyColors val=\"0\"/>\n{ser_xml}        <c:bubbleScale val=\"100\"/>\n        <c:axId val=\"1001\"/>\n        <c:axId val=\"1002\"/>\n      </c:bubbleChart>\n{}",
        xy_axes_xml(spec)
    )
}
