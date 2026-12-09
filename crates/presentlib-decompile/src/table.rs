//! OOXML `<a:tbl>` native table parser.

use std::collections::HashMap;

use presentlib_ir::{Color, TableBorder, TableCell};

use crate::package::Relationship;
use crate::text::parse_text_body;
use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;
use presentlib_ir::units::EMU_PER_PT;

#[derive(Debug, Clone)]
pub struct ParsedTable {
    pub rows: Vec<Vec<TableCell>>,
    pub col_widths: Vec<f32>,
    pub borders: TableBorder,
    pub header_fill: Option<String>,
    pub zebra: bool,
    pub font_size_pt: Option<f32>,
}

pub fn parse_table(
    tbl: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
    rels: &HashMap<String, Relationship>,
) -> ParsedTable {
    let first_row_header = tbl
        .child("tblPr")
        .and_then(|pr| pr.attr("firstRow"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    let col_widths: Vec<f32> = tbl
        .child("tblGrid")
        .map(|grid| {
            grid.children_named("gridCol")
                .filter_map(|c| c.attr_i64("w").map(|w| (w as f32 / EMU_PER_PT).max(1.0)))
                .collect()
        })
        .unwrap_or_default();

    let mut rows: Vec<Vec<TableCell>> = Vec::new();
    let mut header_fill: Option<String> = None;
    let mut row_fills: Vec<Option<Color>> = Vec::new();
    let mut has_vertical_borders = false;
    let mut has_horizontal_borders = false;
    let mut font_size_pt: Option<f32> = None;

    for (r_idx, tr) in tbl.children_named("tr").enumerate() {
        let mut cells = Vec::new();
        let mut row_fill: Option<Color> = None;
        for tc in tr.children_named("tc") {
            let parsed_tx = tc
                .child("txBody")
                .map(|tb| parse_text_body(tb, theme, clr_map_ovr, rels));

            let spans = parsed_tx
                .as_ref()
                .map(|tx| {
                    let mut flat = Vec::new();
                    for (pi, p) in tx.paragraphs.iter().enumerate() {
                        if pi > 0 && !flat.is_empty() {
                            flat.push(presentlib_ir::RichSpan::plain("\n"));
                        }
                        flat.extend(p.iter().cloned());
                    }
                    flat
                })
                .unwrap_or_default();

            if font_size_pt.is_none()
                && let Some(sz) = parsed_tx.as_ref().and_then(|tx| tx.font_size_pt)
            {
                font_size_pt = Some(sz);
            }

            if let Some(tc_pr) = tc.child("tcPr") {
                if let Some(solid) = tc_pr.child("solidFill")
                    && let Some(c) = theme.resolve_color_with_map(solid, clr_map_ovr)
                {
                    if r_idx == 0 && header_fill.is_none() {
                        header_fill = Some(c.to_css());
                    }
                    if row_fill.is_none() {
                        row_fill = Some(c);
                    }
                }
                if tc_pr
                    .child("lnL")
                    .is_some_and(|l| l.child("noFill").is_none() && l.child("solidFill").is_some())
                    || tc_pr.child("lnR").is_some_and(|l| {
                        l.child("noFill").is_none() && l.child("solidFill").is_some()
                    })
                {
                    has_vertical_borders = true;
                }
                if tc_pr
                    .child("lnT")
                    .is_some_and(|l| l.child("noFill").is_none() && l.child("solidFill").is_some())
                    || tc_pr.child("lnB").is_some_and(|l| {
                        l.child("noFill").is_none() && l.child("solidFill").is_some()
                    })
                {
                    has_horizontal_borders = true;
                }
            }

            cells.push(TableCell {
                spans,
                header: r_idx == 0 && (first_row_header || header_fill.is_some()),
                align: parsed_tx.and_then(|tx| tx.text_align),
                ..Default::default()
            });
        }
        row_fills.push(row_fill);
        rows.push(cells);
    }

    // Detect zebra striping on body rows
    let zebra = row_fills.len() >= 3
        && row_fills[1].is_some()
        && row_fills[2].is_some()
        && row_fills[1] != row_fills[2];

    let borders = if has_vertical_borders && has_horizontal_borders {
        TableBorder::All
    } else if has_horizontal_borders {
        TableBorder::Horizontal
    } else {
        TableBorder::None
    };

    ParsedTable {
        rows,
        col_widths,
        borders,
        header_fill,
        zebra,
        font_size_pt,
    }
}
