//! `theme1.xml`: colour, font and (placeholder) format schemes.

use presentlib_ir::{Color, Theme, theme::DRAWINGML_THEME_TOKENS};
use presentlib_xml::El;

use super::NS_A;

fn scheme_color(tag: String, hex: String) -> El {
    El::new(tag).child(El::new("a:srgbClr").attr("val", hex))
}

fn font_group(tag: &'static str, typeface: &str) -> El {
    El::new(tag)
        .child(El::new("a:latin").attr("typeface", typeface))
        .child(El::new("a:ea").attr("typeface", ""))
        .child(El::new("a:cs").attr("typeface", typeface))
}

fn placeholder_solid_fill() -> El {
    El::new("a:solidFill").child(El::new("a:schemeClr").attr("val", "phClr"))
}

fn placeholder_line(width_emu: u32) -> El {
    El::new("a:ln")
        .attr("w", width_emu)
        .child(placeholder_solid_fill())
}

/// Widths (EMU) of the three format-scheme lines: 0.75pt, 1.5pt and 2pt.
const PLACEHOLDER_LINE_WIDTHS_EMU: [u32; 3] = [9_525, 19_050, 25_400];

/// Three identical children, as required by the format-scheme lists.
fn triple(make: impl Fn() -> El) -> Vec<El> {
    vec![make(), make(), make()]
}

pub fn theme_xml(theme: &Theme) -> String {
    let defaults = Theme::default_theme();
    let clr_scheme = El::new("a:clrScheme").attr("name", "presentlib").children(
        DRAWINGML_THEME_TOKENS
            .into_iter()
            .chain([("hlink", "primary"), ("folHlink", "purple")])
            .map(|(slot, token)| {
                let color = theme
                    .resolve_color(token)
                    .or_else(|| defaults.resolve_color(token))
                    .unwrap_or(Color::DEFAULT_TEXT);
                scheme_color(format!("a:{slot}"), color.to_ooxml_hex())
            }),
    );
    let font_scheme = El::new("a:fontScheme")
        .attr("name", "presentlib")
        .child(font_group("a:majorFont", &theme.heading_font))
        .child(font_group("a:minorFont", &theme.body_font));
    let fmt_scheme = El::new("a:fmtScheme")
        .attr("name", "presentlib")
        .child(El::new("a:fillStyleLst").children(triple(placeholder_solid_fill)))
        .child(El::new("a:lnStyleLst").children(PLACEHOLDER_LINE_WIDTHS_EMU.map(placeholder_line)))
        .child(El::new("a:effectStyleLst").children(triple(|| {
            El::new("a:effectStyle").child(El::new("a:effectLst"))
        })))
        .child(El::new("a:bgFillStyleLst").children(triple(placeholder_solid_fill)));
    El::new("a:theme")
        .attr("xmlns:a", NS_A)
        .attr("name", "presentlib")
        .child(
            El::new("a:themeElements")
                .child(clr_scheme)
                .child(font_scheme)
                .child(fmt_scheme),
        )
        .to_document()
}
