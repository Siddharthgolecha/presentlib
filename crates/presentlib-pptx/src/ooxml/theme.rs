//! `theme1.xml`: colour, font and (placeholder) format schemes.

use presentlib_ir::{Color, Theme};
use presentlib_xml::El;

use super::NS_A;

fn scheme_color(tag: &'static str, hex: String) -> El {
    El::new(tag).child(El::new("a:srgbClr").attr("val", hex))
}

fn font_group(tag: &'static str, typeface: &str) -> El {
    El::new(tag)
        .child(El::new("a:latin").attr("typeface", typeface))
        .child(El::new("a:ea").attr("typeface", ""))
        .child(El::new("a:cs").attr("typeface", ""))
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

const FALLBACK_SURFACE: Color = Color::rgb(244, 244, 244);
const FALLBACK_PURPLE: Color = Color::rgb(165, 110, 255);
const FALLBACK_TEAL: Color = Color::rgb(0, 157, 154);
const FALLBACK_NAVY: Color = Color::rgb(0, 45, 92);
const FALLBACK_RED: Color = Color::rgb(250, 77, 86);
const FALLBACK_NEUTRAL: Color = Color::rgb(220, 220, 220);

/// OOXML theme colour scheme slot mappings: (element tag, theme token key, fallback colour).
/// `a:hlink` and `a:folHlink` reuse the `primary` (accent1) and `purple` (accent2) slots.
const COLOR_SCHEME_SLOTS: [(&str, &str, Color); 12] = [
    ("a:dk1", "text", Color::DEFAULT_TEXT),
    ("a:lt1", "background", Color::WHITE),
    ("a:dk2", "muted", Color::DEFAULT_MUTED),
    ("a:lt2", "surface", FALLBACK_SURFACE),
    ("a:accent1", "primary", Color::DEFAULT_PRIMARY),
    ("a:accent2", "purple", FALLBACK_PURPLE),
    ("a:accent3", "teal", FALLBACK_TEAL),
    ("a:accent4", "navy", FALLBACK_NAVY),
    ("a:accent5", "red", FALLBACK_RED),
    ("a:accent6", "neutral", FALLBACK_NEUTRAL),
    ("a:hlink", "primary", Color::DEFAULT_PRIMARY),
    ("a:folHlink", "purple", FALLBACK_PURPLE),
];

pub fn theme_xml(theme: &Theme) -> String {
    let clr_scheme =
        El::new("a:clrScheme")
            .attr("name", "presentlib")
            .children(COLOR_SCHEME_SLOTS.iter().map(|&(tag, key, fallback)| {
                let hex = theme.resolve_color(key).unwrap_or(fallback).to_ooxml_hex();
                scheme_color(tag, hex)
            }));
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
