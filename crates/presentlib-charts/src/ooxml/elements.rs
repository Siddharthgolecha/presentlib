//! Small `El` constructors and axis ids shared by every chart XML builder.

use presentlib_ir::{Color, Theme, ThemeFont};
use presentlib_xml::El;

/// Axis ids shared by every plot and the axes that reference them.
pub(super) const CAT_AXIS_ID: u32 = 1001;
pub(super) const VAL_AXIS_ID: u32 = 1002;
pub(super) const VAL_AXIS_2_ID: u32 = 1003;
pub(super) const CAT_AXIS_2_ID: u32 = 1004;

/// `<tag val="…"/>`
pub(super) fn val_el(tag: &'static str, val: impl std::fmt::Display) -> El {
    El::new(tag).attr("val", val)
}

/// `a:schemeClr` for a theme-linked colour, `a:srgbClr` otherwise.
pub(super) fn srgb(color: Color) -> El {
    let (tag, val) = color.ooxml_element();
    El::new(tag).attr("val", val)
}

pub(super) fn solid_fill(color: Color) -> El {
    El::new("a:solidFill").child(srgb(color))
}

/// The Latin, East Asian and complex-script typefaces of chart text: the deck's body font, or
/// `+mn-lt` / `+mn-ea` / `+mn-cs` while that is still the template theme's body font, so the
/// chart follows the theme.
pub(crate) fn body_typefaces(theme: &Theme) -> [&str; 3] {
    if let Some(font) = theme.font_link(ThemeFont::Minor, &theme.body_font) {
        return font.typefaces();
    }
    let family = theme
        .body_font
        .split(',')
        .next()
        .unwrap_or(&theme.body_font);
    [family.trim().trim_matches(['\'', '"']); 3]
}

pub(super) fn label_run(tag: &'static str, size: u32, color: Color, theme: &Theme) -> El {
    let [latin, ea, cs] = body_typefaces(theme);
    El::new(tag)
        .attr("sz", size)
        .child(solid_fill(color))
        .child(El::new("a:latin").attr("typeface", latin))
        .child(El::new("a:ea").attr("typeface", ea))
        .child(El::new("a:cs").attr("typeface", cs))
}

pub(crate) fn chart_text_properties(
    tag: &'static str,
    size: u32,
    color: Color,
    theme: &Theme,
) -> El {
    let properties = |tag| label_run(tag, size, color, theme);
    // PowerPoint reads the ChartEx tick colour from the complete text body.
    let extended = tag == "cx:txPr";
    chart_text_body(tag, El::new("a:bodyPr"), properties, extended)
}

pub(super) fn horizontal_category_text(size: u32, color: Color, theme: &Theme) -> El {
    chart_text_body(
        "c:txPr",
        El::new("a:bodyPr")
            .attr("rot", 0)
            .attr("vert", "horz")
            .attr("wrap", "none"),
        |tag| label_run(tag, size, color, theme),
        false,
    )
}

fn chart_text_body(
    tag: &'static str,
    body: El,
    properties: impl Fn(&'static str) -> El,
    extended: bool,
) -> El {
    El::new(tag)
        .child(body)
        .child(
            El::new("a:lstStyle")
                .child_opt(extended.then(|| El::new("a:lvl1pPr").child(properties("a:defRPr")))),
        )
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").child(properties("a:defRPr")))
                .child_opt(extended.then(|| properties("a:endParaRPr").attr("lang", "en-US"))),
        )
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
