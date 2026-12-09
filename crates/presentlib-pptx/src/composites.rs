//! Native OOXML `<a:tbl>` table emitter.

use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{Color, HAlign, TableBorder, TableCell};
use presentlib_layout::LayoutNode;

use crate::emitter::SlideEmitter;
use crate::text::{RunStyle, build_rich_run_xml};

/// A table node's content and presentation.
pub(crate) struct TableParams<'a> {
    pub rows: &'a [Vec<TableCell>],
    pub col_widths: &'a [f32],
    pub borders: TableBorder,
    pub header_fill: Option<&'a str>,
    pub zebra: bool,
}

pub(crate) fn emit_table(em: &mut SlideEmitter<'_>, ln: &LayoutNode, params: &TableParams<'_>) {
    let TableParams {
        rows,
        col_widths,
        borders,
        header_fill,
        zebra,
    } = *params;
    if rows.is_empty() {
        return;
    }
    let theme = em.theme;
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let r = ln.rect;
    let id = em.alloc_id();

    let x = pt_to_emu(r.x);
    let y = pt_to_emu(r.y);
    let cx = pt_to_emu(r.width.max(40.0));
    let cy = pt_to_emu(r.height.max(20.0));

    let weights: Vec<f32> = if col_widths.len() == cols {
        col_widths.to_vec()
    } else {
        vec![1.0; cols]
    };
    let w_sum: f32 = weights.iter().sum::<f32>().max(0.001);
    let mut grid_xml = String::new();
    for w in &weights {
        let cw = ((cx as f64) * (*w as f64 / w_sum as f64)).round() as i64;
        grid_xml.push_str(&format!("<a:gridCol w=\"{cw}\"/>"));
    }

    let row_h = (cy / rows.len() as i64).max(pt_to_emu(20.0));
    let border_clr = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER)
        .to_ooxml_hex();
    let hdr_bg = header_fill
        .and_then(|c| theme.resolve_color(c))
        .or_else(|| theme.resolve_color("surface"))
        .unwrap_or(Color::rgb(244, 244, 244));
    let zebra_bg = theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(248, 248, 248));
    let cell_fs = ln.style.font_size.min(13.0);

    let mut rows_xml = String::new();
    for (r_idx, row) in rows.iter().enumerate() {
        rows_xml.push_str(&format!("            <a:tr h=\"{row_h}\">\n"));
        for c_idx in 0..cols {
            let cell = row.get(c_idx);
            let merged_h = cell.is_some_and(|c| c.merged_h);
            let merged_v = cell.is_some_and(|c| c.merged_v);
            let colspan = cell.map(|c| c.colspan.max(1)).unwrap_or(1);
            let rowspan = cell.map(|c| c.rowspan.max(1)).unwrap_or(1);
            let mut tc_attrs = String::new();
            if colspan > 1 && !merged_h && !merged_v {
                tc_attrs.push_str(&format!(" gridSpan=\"{colspan}\""));
            }
            if rowspan > 1 && !merged_h && !merged_v {
                tc_attrs.push_str(&format!(" rowSpan=\"{rowspan}\""));
            }
            if merged_h {
                tc_attrs.push_str(" hMerge=\"1\"");
            }
            if merged_v {
                tc_attrs.push_str(" vMerge=\"1\"");
            }

            let is_hdr = cell.is_some_and(|c| c.header);
            let algn = match cell.and_then(|c| c.align) {
                Some(HAlign::Center) => "ctr",
                Some(HAlign::Right) => "r",
                _ => "l",
            };
            let cell_default_clr = cell
                .and_then(|c| c.text_color.as_deref())
                .and_then(|t| theme.resolve_color(t))
                .unwrap_or(ln.style.color);

            let mut runs = String::new();
            if !merged_h
                && !merged_v
                && let Some(c) = cell
            {
                let run_style = RunStyle {
                    font_size_pt: cell_fs,
                    bold: is_hdr,
                    italic: ln.style.italic,
                    color: cell_default_clr,
                    opacity: ln.style.opacity,
                    font_family: &ln.style.font_family,
                    slide: None,
                };
                for sp in &c.spans {
                    runs.push_str(&build_rich_run_xml(sp, &run_style, theme, &mut em.rels));
                }
            }
            let fill = if let Some(fc) = cell
                .and_then(|c| c.fill.as_deref())
                .and_then(|t| theme.resolve_color(t))
            {
                format!(
                    "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
                    fc.to_ooxml_hex()
                )
            } else if is_hdr {
                format!(
                    "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
                    hdr_bg.to_ooxml_hex()
                )
            } else if zebra && r_idx % 2 == 1 {
                format!(
                    "<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>",
                    zebra_bg.to_ooxml_hex()
                )
            } else {
                "<a:noFill/>".to_string()
            };
            let cell_border_hex = cell
                .and_then(|c| c.border_color.as_deref())
                .and_then(|t| theme.resolve_color(t))
                .map(|c| c.to_ooxml_hex())
                .unwrap_or_else(|| border_clr.clone());
            let ln_xml = match borders {
                TableBorder::All => format!(
                    "<a:lnL w=\"6350\"><a:solidFill><a:srgbClr val=\"{cell_border_hex}\"/></a:solidFill></a:lnL><a:lnR w=\"6350\"><a:solidFill><a:srgbClr val=\"{cell_border_hex}\"/></a:solidFill></a:lnR><a:lnT w=\"6350\"><a:solidFill><a:srgbClr val=\"{cell_border_hex}\"/></a:solidFill></a:lnT><a:lnB w=\"6350\"><a:solidFill><a:srgbClr val=\"{cell_border_hex}\"/></a:solidFill></a:lnB>"
                ),
                TableBorder::Horizontal => format!(
                    "<a:lnB w=\"6350\"><a:solidFill><a:srgbClr val=\"{cell_border_hex}\"/></a:solidFill></a:lnB>"
                ),
                TableBorder::None => String::new(),
            };
            rows_xml.push_str(&format!(
                "              <a:tc{tc_attrs}><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{algn}\"/>{runs}</a:p></a:txBody><a:tcPr marL=\"76200\" marR=\"76200\" marT=\"38100\" marB=\"38100\" anchor=\"ctr\">{ln_xml}{fill}</a:tcPr></a:tc>\n"
            ));
        }
        rows_xml.push_str("            </a:tr>\n");
    }

    em.out.push_str(&format!(
        r#"      <p:graphicFrame>
        <p:nvGraphicFramePr><p:cNvPr id="{id}" name="table"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp="1"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr>
        <p:xfrm><a:off x="{x}" y="{y}"/><a:ext cx="{cx}" cy="{cy}"/></p:xfrm>
        <a:graphic>
          <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/table">
            <a:tbl>
              <a:tblPr firstRow="1" bandRow="0"/>
              <a:tblGrid>{grid_xml}</a:tblGrid>
{rows_xml}            </a:tbl>
          </a:graphicData>
        </a:graphic>
      </p:graphicFrame>
"#
    ));
}
