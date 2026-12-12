//! Small `El` constructors and axis ids shared by every chart XML builder.

use presentlib_ir::{ChartSeries, Color};
use presentlib_xml::El;

/// Axis ids shared by every plot and the axes that reference them.
pub(super) const CAT_AXIS_ID: u32 = 1001;
pub(super) const VAL_AXIS_ID: u32 = 1002;
pub(super) const VAL_AXIS_2_ID: u32 = 1003;
pub(super) const CAT_AXIS_2_ID: u32 = 1004;
/// Maximum bar gap width PowerPoint accepts.
pub(super) const MAX_GAP_WIDTH: u32 = 500;

/// `<tag val="…"/>`
pub(super) fn val_el(tag: &'static str, val: impl std::fmt::Display) -> El {
    El::new(tag).attr("val", val)
}

pub(super) fn srgb(color: Color) -> El {
    El::new("a:srgbClr").attr("val", color.to_ooxml_hex())
}

pub(super) fn solid_fill(color: Color) -> El {
    El::new("a:solidFill").child(srgb(color))
}

pub(super) fn no_fill_line() -> El {
    El::new("a:ln").child(El::new("a:noFill"))
}

pub(super) fn flag(on: bool) -> u8 {
    u8::from(on)
}

/// `<c:pt idx="i"><c:v>text</c:v></c:pt>`
pub(super) fn point(idx: usize, text: impl Into<String>) -> El {
    El::new("c:pt")
        .attr("idx", idx)
        .child(El::new("c:v").text(text))
}

pub(super) fn series_name(s: &ChartSeries, idx: usize) -> String {
    if s.name.is_empty() {
        format!("Series {}", idx + 1)
    } else {
        s.name.clone()
    }
}

/// Series header shared by every `<c:ser>`: `<c:idx/>` and `<c:order/>`.
pub(super) fn series_header(idx: usize) -> El {
    El::new("c:ser")
        .child(val_el("c:idx", idx))
        .child(val_el("c:order", idx))
}

/// `<c:tx><c:rich>…</c:rich></c:tx>` around one paragraph.
pub(super) fn rich_text_tx(paragraph: El) -> El {
    El::new("c:tx").child(
        El::new("c:rich")
            .child(El::new("a:bodyPr"))
            .child(El::new("a:lstStyle"))
            .child(paragraph),
    )
}
