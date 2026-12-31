//! OOXML `<a:tbl>` native table parser.

use std::collections::HashMap;

use presentlib_ir::{Color, TableBorder, TableCell, VAlign};

use crate::package::Relationship;
use crate::text::parse_text_body;
use crate::theme::{ColorScope, PptxTheme};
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

/// Table-wide findings accumulated while walking the cells.
#[derive(Default)]
struct TableScan {
    header_fill: Option<String>,
    has_vertical_borders: bool,
    has_horizontal_borders: bool,
    font_size_pt: Option<f32>,
}

impl TableScan {
    /// Record fill and border findings from a cell's `tcPr`, setting `row_fill` if still unset.
    fn scan_cell_props(
        &mut self,
        tc_pr: &XmlNode,
        r_idx: usize,
        colors: ColorScope<'_>,
        row_fill: &mut Option<Color>,
    ) {
        if let Some(solid) = tc_pr.child("solidFill")
            && let Some(c) = colors
                .theme
                .resolve_color_with_map(solid, colors.clr_map_ovr)
        {
            if r_idx == 0 && self.header_fill.is_none() {
                self.header_fill = Some(c.to_css());
            }
            if row_fill.is_none() {
                *row_fill = Some(c);
            }
        }
        if has_visible_line(tc_pr, "lnL") || has_visible_line(tc_pr, "lnR") {
            self.has_vertical_borders = true;
        }
        if has_visible_line(tc_pr, "lnT") || has_visible_line(tc_pr, "lnB") {
            self.has_horizontal_borders = true;
        }
    }

    fn borders(&self) -> TableBorder {
        if self.has_vertical_borders && self.has_horizontal_borders {
            TableBorder::All
        } else if self.has_horizontal_borders {
            TableBorder::Horizontal
        } else {
            TableBorder::None
        }
    }
}

/// True when `tc_pr` has a border line `name` that is solid rather than `noFill`.
fn has_visible_line(tc_pr: &XmlNode, name: &str) -> bool {
    tc_pr
        .child(name)
        .is_some_and(|l| l.child("noFill").is_none() && l.child("solidFill").is_some())
}

/// Join a cell's paragraphs into one span list separated by newline spans.
fn flatten_paragraphs(paragraphs: &[Vec<presentlib_ir::RichSpan>]) -> Vec<presentlib_ir::RichSpan> {
    let mut flat = Vec::new();
    for (pi, p) in paragraphs.iter().enumerate() {
        if pi > 0 && !flat.is_empty() {
            flat.push(presentlib_ir::RichSpan::plain("\n"));
        }
        flat.extend(p.iter().cloned());
    }
    flat
}

fn parse_col_widths(tbl: &XmlNode) -> Vec<f32> {
    tbl.child("tblGrid")
        .map(|grid| {
            grid.children_named("gridCol")
                .filter_map(|c| c.attr_i64("w").map(|w| (w as f32 / EMU_PER_PT).max(1.0)))
                .collect()
        })
        .unwrap_or_default()
}

/// Zebra striping: the first two body rows carry different fills.
fn detect_zebra(row_fills: &[Option<Color>]) -> bool {
    row_fills.len() >= 3
        && row_fills[1].is_some()
        && row_fills[2].is_some()
        && row_fills[1] != row_fills[2]
}

pub fn parse_table(
    tbl: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
    rels: &HashMap<String, Relationship>,
    custom_show_names: &HashMap<usize, String>,
) -> ParsedTable {
    let first_row_header = tbl
        .child("tblPr")
        .and_then(|pr| pr.attr("firstRow"))
        .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));

    let mut rows: Vec<Vec<TableCell>> = Vec::new();
    let mut row_fills: Vec<Option<Color>> = Vec::new();
    let mut scan = TableScan::default();
    let colors = ColorScope { theme, clr_map_ovr };

    for (r_idx, tr) in tbl.children_named("tr").enumerate() {
        let mut cells = Vec::new();
        let mut row_fill: Option<Color> = None;
        for tc in tr.children_named("tc") {
            let parsed_tx = tc
                .child("txBody")
                .map(|tb| parse_text_body(tb, theme, clr_map_ovr, rels, custom_show_names));

            let spans = parsed_tx
                .as_ref()
                .map(|tx| flatten_paragraphs(&tx.paragraphs))
                .unwrap_or_default();

            if scan.font_size_pt.is_none() {
                scan.font_size_pt = parsed_tx.as_ref().and_then(|tx| tx.font_size_pt);
            }

            if let Some(tc_pr) = tc.child("tcPr") {
                scan.scan_cell_props(tc_pr, r_idx, colors, &mut row_fill);
            }

            let mut cell = TableCell {
                spans,
                align: parsed_tx.as_ref().and_then(|tx| tx.text_align),
                header: r_idx == 0 && (first_row_header || scan.header_fill.is_some()),
                colspan: tc
                    .attr_i64("gridSpan")
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(1)
                    .max(1),
                rowspan: tc
                    .attr_i64("rowSpan")
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(1)
                    .max(1),
                merged_h: matches!(tc.attr("hMerge"), Some("1" | "true")),
                merged_v: matches!(tc.attr("vMerge"), Some("1" | "true")),
                ..Default::default()
            };
            if let Some(tx) = parsed_tx
                && tx.paragraphs.len() > 1
            {
                cell.paragraphs = tx.paragraphs;
            }
            if let Some(tc_pr) = tc.child("tcPr") {
                read_cell_style(&mut cell, tc_pr, theme, clr_map_ovr);
            }
            cells.push(cell);
        }
        row_fills.push(row_fill);
        rows.push(cells);
    }

    ParsedTable {
        rows,
        col_widths: parse_col_widths(tbl),
        borders: scan.borders(),
        zebra: detect_zebra(&row_fills),
        header_fill: scan.header_fill,
        font_size_pt: scan.font_size_pt,
    }
}

fn read_cell_style(
    cell: &mut TableCell,
    props: &XmlNode,
    theme: &PptxTheme,
    map: Option<&HashMap<String, String>>,
) {
    let color = |el: &XmlNode| {
        el.child("solidFill")
            .and_then(|fill| theme.resolve_color_with_map(fill, map))
            .map(|color| color.to_css())
    };
    let border = |side| props.child(side).and_then(color);
    cell.fill = color(props);
    cell.border_top = border("lnT");
    cell.border_right = border("lnR");
    cell.border_bottom = border("lnB");
    cell.border_left = border("lnL");
    cell.valign = match props.attr("anchor") {
        Some("t") => Some(VAlign::Top),
        Some("b") => Some(VAlign::Bottom),
        _ => None,
    };
    let pad = |key, fallback| {
        props
            .attr_i64(key)
            .map_or(fallback, |emu| emu as f32 / EMU_PER_PT)
    };
    let padding = [
        pad("marT", 3.0),
        pad("marR", 6.0),
        pad("marB", 3.0),
        pad("marL", 6.0),
    ];
    if padding != [3.0, 6.0, 3.0, 6.0] {
        cell.padding = Some(padding);
    }
}
