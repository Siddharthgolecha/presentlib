//! Native OOXML `<a:tbl>` table emitter.

use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_ir::{Color, HAlign, TableBorder, TableCell, Theme};
use presentlib_layout::LayoutNode;

use crate::ooxml::xml_escape;

#[allow(clippy::too_many_arguments)]
pub fn emit_table(
    next_id: &mut u32,
    ln: &LayoutNode,
    rows: &[Vec<TableCell>],
    col_widths: &[f32],
    borders: TableBorder,
    header_fill: Option<&str>,
    zebra: bool,
    theme: &Theme,
    out: &mut String,
) {
    if rows.is_empty() {
        return;
    }
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let r = ln.rect;
    let id = *next_id;
    *next_id += 1;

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
        .unwrap_or(Color::rgb(224, 224, 224))
        .to_ooxml_hex();
    let hdr_bg = header_fill
        .and_then(|c| theme.resolve_color(c))
        .or_else(|| theme.resolve_color("surface"))
        .unwrap_or(Color::rgb(244, 244, 244));
    let zebra_bg = theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(248, 248, 248));
    let fs = pt_to_hundredths(ln.style.font_size.min(13.0));

    let mut rows_xml = String::new();
    for (r_idx, row) in rows.iter().enumerate() {
        rows_xml.push_str(&format!("            <a:tr h=\"{row_h}\">\n"));
        for c_idx in 0..cols {
            let cell = row.get(c_idx);
            let is_hdr = cell.is_some_and(|c| c.header);
            let algn = match cell.and_then(|c| c.align) {
                Some(HAlign::Center) => "ctr",
                Some(HAlign::Right) => "r",
                _ => "l",
            };
            let mut runs = String::new();
            if let Some(c) = cell {
                for sp in &c.spans {
                    let b = if sp.bold.unwrap_or(is_hdr) { "1" } else { "0" };
                    let i = if sp.italic.unwrap_or(false) { "1" } else { "0" };
                    let clr = sp
                        .color
                        .as_deref()
                        .and_then(|t| theme.resolve_color(t))
                        .unwrap_or(ln.style.color);
                    runs.push_str(&format!(
                        "<a:r><a:rPr lang=\"en-US\" sz=\"{fs}\" b=\"{b}\" i=\"{i}\" dirty=\"0\"><a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill><a:latin typeface=\"{}\"/></a:rPr><a:t>{}</a:t></a:r>",
                        clr.to_ooxml_hex(),
                        xml_escape(&ln.style.font_family),
                        xml_escape(&sp.text)
                    ));
                }
            }
            let fill = if is_hdr {
                format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", hdr_bg.to_ooxml_hex())
            } else if zebra && r_idx % 2 == 1 {
                format!("<a:solidFill><a:srgbClr val=\"{}\"/></a:solidFill>", zebra_bg.to_ooxml_hex())
            } else {
                "<a:noFill/>".to_string()
            };
            let ln_xml = match borders {
                TableBorder::All => format!(
                    "<a:lnL w=\"6350\"><a:solidFill><a:srgbClr val=\"{border_clr}\"/></a:solidFill></a:lnL><a:lnR w=\"6350\"><a:solidFill><a:srgbClr val=\"{border_clr}\"/></a:solidFill></a:lnR><a:lnT w=\"6350\"><a:solidFill><a:srgbClr val=\"{border_clr}\"/></a:solidFill></a:lnT><a:lnB w=\"6350\"><a:solidFill><a:srgbClr val=\"{border_clr}\"/></a:solidFill></a:lnB>"
                ),
                TableBorder::Horizontal => format!(
                    "<a:lnB w=\"6350\"><a:solidFill><a:srgbClr val=\"{border_clr}\"/></a:solidFill></a:lnB>"
                ),
                TableBorder::None => String::new(),
            };
            rows_xml.push_str(&format!(
                "              <a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{algn}\"/>{runs}</a:p></a:txBody><a:tcPr marL=\"76200\" marR=\"76200\" marT=\"38100\" marB=\"38100\" anchor=\"ctr\">{ln_xml}{fill}</a:tcPr></a:tc>\n"
            ));
        }
        rows_xml.push_str("            </a:tr>\n");
    }

    out.push_str(&format!(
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
