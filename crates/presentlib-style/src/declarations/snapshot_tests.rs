//! Snapshot test for `apply_declaration`: every known property against a spread of values,
//! plus order-dependent sequences. The full `ComputedStyle` is stored via `Debug`.
//!
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-style`.

#[path = "../../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;

use presentlib_ir::Theme;

use super::apply_declaration;
use crate::ComputedStyle;

const PROPERTIES: &[&str] = &[
    "align",
    "align-items",
    "align-self",
    "background",
    "background-color",
    "background-image",
    "background-size",
    "bg",
    "border",
    "border-top",
    "border-right",
    "border-bottom",
    "border-left",
    "border-color",
    "border-style",
    "border-width",
    "border-top-width",
    "border-left-color",
    "border-bottom-style",
    "border-radius",
    "bottom",
    "box-shadow",
    "color",
    "column-gap",
    "display",
    "fill",
    "flex",
    "flex-direction",
    "flex-grow",
    "flex-shrink",
    "flex-wrap",
    "font",
    "font-family",
    "font-size",
    "font-style",
    "font-weight",
    "gap",
    "grid-column",
    "grid-template-columns",
    "height",
    "justify",
    "justify-content",
    "left",
    "letter-spacing",
    "line",
    "line-clamp",
    "line-height",
    "line-width",
    "margin",
    "margin-bottom",
    "margin-left",
    "margin-right",
    "margin-top",
    "max-height",
    "max-width",
    "min-height",
    "min-width",
    "opacity",
    "padding",
    "padding-bottom",
    "padding-left",
    "padding-right",
    "padding-top",
    "position",
    "radius",
    "right",
    "row-gap",
    "size",
    "smartart",
    "smartart-color-scheme",
    "smartart-colors",
    "smartart-layout",
    "smartart-quick-style",
    "smartart-style",
    "text-align",
    "text-decoration",
    "text-overflow",
    "text-transform",
    "top",
    "transform",
    "valign",
    "vertical-align",
    "weight",
    "width",
    "wrap",
    "z-index",
    "not-a-property",
];

const VALUES: &[&str] = &[
    "",
    "none",
    "auto",
    "0",
    "8pt",
    "12px",
    "1.5",
    "50%",
    "-4pt",
    "1pt dashed #333333",
    "4pt solid #0F62FE",
    "2pt dotted red",
    "solid",
    "dashed",
    "#0F62FE",
    "#fff",
    "primary",
    "var(--brand)",
    "rgb(1, 2, 3)",
    "transparent",
    "bold",
    "700",
    "italic",
    "underline",
    "line-through",
    "ellipsis",
    "clip",
    "uppercase",
    "capitalize",
    "center",
    "right",
    "start",
    "end",
    "middle",
    "stretch",
    "row",
    "column",
    "flex",
    "grid",
    "block",
    "wrap",
    "1",
    "2 1 0",
    "repeat(3, 1fr)",
    "1fr 2fr",
    "span 2",
    "linear-gradient(90deg, #112233, #445566)",
    "url(a.png)",
    "2pt 2pt 4pt #000000",
    "8pt 12pt",
    "1pt 2pt 3pt 4pt",
    "\"IBM Plex Sans\", sans-serif",
    "rotate(15deg)",
    "relative",
    "absolute",
    "arrow-process",
    "subtle",
    "navy, primary, purple",
    "999pt",
    "garbage value !!",
];

const SEQUENCES: &[&[(&str, &str)]] = &[
    &[
        ("border", "1pt solid red"),
        ("border-left", "4pt dashed blue"),
    ],
    &[
        ("border-left", "4pt dashed blue"),
        ("border", "1pt solid red"),
    ],
    &[("margin", "8pt"), ("margin-left", "0")],
    &[("margin-left", "0"), ("margin", "8pt")],
    &[("padding", "4pt 8pt"), ("padding-top", "1pt")],
    &[
        ("font", "bold 14pt Georgia"),
        ("font-size", "20pt"),
        ("font-weight", "normal"),
    ],
    &[
        ("background", "#112233"),
        ("background-image", "url(a.png)"),
        ("background", "none"),
    ],
    &[("flex", "1 1 auto"), ("flex-grow", "3")],
    &[
        ("display", "grid"),
        ("grid-template-columns", "repeat(2, 1fr)"),
        ("display", "flex"),
    ],
    &[("border-radius", "999pt"), ("border-radius", "0")],
];

fn fresh() -> (ComputedStyle, Theme) {
    let theme = Theme::default_theme();
    (ComputedStyle::root_default(&theme), theme)
}

/// FNV-1a 64-bit, so the stored snapshot stays small.
fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in text.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn stable_style_dump(style: &ComputedStyle) -> String {
    format!("{style:?}")
        .replace(", background_position: [Percent(50.0), Percent(50.0)]", "")
        .replace("grid_template_rows_subgrid: false, ", "")
        .replace("text_indent: None, ", "")
        .replace("text_wrap_balance: false, ", "")
        .replace("picture_drop_shadow: None, ", "")
}

#[test]
fn declarations_produce_the_same_computed_style() {
    let (default_style, _) = fresh();
    let default_dump = stable_style_dump(&default_style);
    let mut log = String::new();
    for name in PROPERTIES {
        let mut all = String::new();
        let mut changed = 0usize;
        for value in VALUES {
            let (mut style, theme) = fresh();
            apply_declaration(name, value, &mut style, &theme);
            let dump = stable_style_dump(&style);
            changed += usize::from(dump != default_dump);
            writeln!(all, "{value:?} => {dump}").unwrap();
        }
        writeln!(
            log,
            "{name}: {} values, {changed} change the style, hash {:016x}",
            VALUES.len(),
            fnv1a(&all)
        )
        .unwrap();
    }
    for (i, seq) in SEQUENCES.iter().enumerate() {
        let (mut style, theme) = fresh();
        for (name, value) in *seq {
            apply_declaration(name, value, &mut style, &theme);
        }
        writeln!(
            log,
            "sequence {i} {seq:?} hash {:016x}",
            fnv1a(&stable_style_dump(&style))
        )
        .unwrap();
    }
    snapshot::assert_snapshot("apply_declaration", &log);
}

#[test]
fn row_subgrid_declaration_resets_like_a_template_value() {
    let (mut style, theme) = fresh();
    apply_declaration("grid-template-rows", "subgrid", &mut style, &theme);
    assert!(style.grid_template_rows_subgrid);
    assert_eq!(style.grid_template_rows, Some(Vec::new()));

    apply_declaration("grid-template-rows", "auto 24pt", &mut style, &theme);
    assert!(!style.grid_template_rows_subgrid);

    apply_declaration("grid-template-rows", "subgrid", &mut style, &theme);
    apply_declaration("grid-template-rows", "unset", &mut style, &theme);
    assert!(!style.grid_template_rows_subgrid);
}
