//! `<table>` emission.

use std::fmt::Write;

use presentlib_ir::{TableBorder, TableCell};

use super::EmitCtx;
use super::format::{fmt_f, halign_name, html_attr_escape, join_floats, valign_name};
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
        for cell in row.iter().filter(|cell| !cell.merged_h && !cell.merged_v) {
            emit_cell(cell, &pad, out);
        }
        putln!(out, "{pad}  </tr>");
    }
    putln!(out, "{pad}</table>");
}

fn emit_cell(cell: &TableCell, pad: &str, out: &mut String) {
    let tag = if cell.header { "th" } else { "td" };
    put!(out, "{pad}    <{tag}");
    if let Some(align) = cell.align {
        put!(out, r#" align="{}""#, halign_name(align));
    }
    if let Some(align) = cell.valign {
        put!(out, r#" valign="{}""#, valign_name(align));
    }
    if cell.colspan > 1 {
        put!(out, r#" colspan="{}""#, cell.colspan);
    }
    if cell.rowspan > 1 {
        put!(out, r#" rowspan="{}""#, cell.rowspan);
    }
    if let Some([t, r, b, l]) = cell.padding {
        put!(
            out,
            r#" padding="{}pt {}pt {}pt {}pt""#,
            fmt_f(t),
            fmt_f(r),
            fmt_f(b),
            fmt_f(l)
        );
    }
    for (attribute, value) in [
        ("bg", &cell.fill),
        ("border-top-color", &cell.border_top),
        ("border-right-color", &cell.border_right),
        ("border-bottom-color", &cell.border_bottom),
        ("border-left-color", &cell.border_left),
    ] {
        if let Some(value) = value {
            put!(out, r#" {attribute}="{}""#, html_attr_escape(value));
        }
    }
    put!(out, ">");
    if cell.paragraphs.is_empty() {
        put!(out, "{}", format_rich_spans(&cell.spans));
    } else {
        for paragraph in &cell.paragraphs {
            put!(out, "<p>{}</p>", format_rich_spans(paragraph));
        }
    }
    putln!(out, "</{tag}>");
}
