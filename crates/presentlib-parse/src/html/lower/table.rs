use presentlib_ir::{Node, NodeKind, RawElement as Element, TableBorder};

use super::super::table::parse_and_flatten_table;
use super::{attr_flag, attr_lowercase, build_ir_node};

pub(super) fn lower_table(el: &Element) -> Node {
    let borders = table_borders(el);
    let header_fill = table_header_fill(el);
    let zebra = attr_flag(el, "zebra");
    let parsed = parse_and_flatten_table(el);
    build_ir_node(
        el,
        "table",
        NodeKind::Table {
            rows: parsed.rows,
            col_widths: parsed.col_widths,
            borders,
            header_fill,
            zebra,
            caption: parsed.caption,
            footer_row_count: parsed.footer_row_count,
        },
    )
}

fn table_borders(el: &Element) -> TableBorder {
    match attr_lowercase(el, "borders").as_deref() {
        Some("all") => TableBorder::All,
        Some("none") => TableBorder::None,
        _ => TableBorder::Horizontal,
    }
}

fn table_header_fill(el: &Element) -> Option<String> {
    el.attrs
        .get("header-fill")
        .or_else(|| el.attrs.get("header_fill"))
        .cloned()
}
