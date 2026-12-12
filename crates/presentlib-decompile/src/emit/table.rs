//! `<table>` emission.

use std::fmt::Write;

use presentlib_ir::TableBorder;

use super::EmitCtx;
use super::format::{fmt_f, halign_name, html_attr_escape, join_floats};
use super::leaf::LeafParts;
use super::rich_text::format_rich_spans;
use crate::table::ParsedTable;

pub(super) fn emit_table_leaf(
    tbl: &ParsedTable,
    parts: &mut LeafParts,
    cx: &mut EmitCtx<'_>,
    out: &mut String,
) {
    let pad = parts.pad();
    if let Some(sz) = tbl.font_size_pt {
        parts.prepend_interned(cx, "tbl", format!("  font-size: {}pt;", fmt_f(sz)));
    }
    let borders = match tbl.borders {
        TableBorder::All => "all",
        TableBorder::Horizontal => "horizontal",
        TableBorder::None => "none",
    };
    put!(
        out,
        "{pad}<table borders=\"{borders}\"{}{}",
        parts.class_attr(),
        parts.object_attrs
    );
    if let Some(hf) = &tbl.header_fill {
        put!(out, " header-fill=\"{}\"", html_attr_escape(hf));
    }
    if tbl.zebra {
        put!(out, " zebra=\"true\"");
    }
    if !tbl.col_widths.is_empty() {
        put!(out, " col-widths=\"{}\"", join_floats(&tbl.col_widths));
    }
    putln!(out, ">");
    for row in &tbl.rows {
        putln!(out, "{pad}  <tr>");
        for cell in row {
            let ctag = if cell.header { "th" } else { "td" };
            let align = cell
                .align
                .map(|a| format!(" align=\"{}\"", halign_name(a)))
                .unwrap_or_default();
            let content = format_rich_spans(&cell.spans);
            putln!(out, "{pad}    <{ctag}{align}>{content}</{ctag}>");
        }
        putln!(out, "{pad}  </tr>");
    }
    putln!(out, "{pad}</table>");
}
