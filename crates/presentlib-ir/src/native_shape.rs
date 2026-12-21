//! Shared values for native and static shape rendering.

use std::collections::HashMap;

/// Minimum CSS radius (pt) used for the rounded rectangle preset without a guide adjustment.
pub const MIN_ROUNDED_RADIUS_PT: f32 = 6.0;

pub fn preset_adjustment(attrs: &HashMap<String, String>, name: &str, limit: f32) -> Option<f32> {
    let value = attrs
        .get(name)?
        .trim()
        .strip_suffix('%')?
        .parse::<f32>()
        .ok()?;
    (0.0..=limit).contains(&value).then_some(value / 100.0)
}

#[derive(Clone, Copy)]
pub struct LineEnd<'a> {
    pub kind: &'a str,
    pub width: &'a str,
    pub length: &'a str,
}

impl LineEnd<'_> {
    pub fn from_attrs(attrs: &HashMap<String, String>, side: &str, visible: bool) -> Self {
        let attr = |name: &str| {
            attrs
                .get(&format!("arrow-{side}{name}"))
                .map(String::as_str)
        };
        let size = |name: &str| match attr(name) {
            Some("small") => "sm",
            Some("large") => "lg",
            _ => "med",
        };
        Self {
            kind: match attr("") {
                Some("triangle") => "triangle",
                Some("stealth") => "stealth",
                Some("diamond") => "diamond",
                Some("oval") => "oval",
                Some("open") => "arrow",
                Some("none") => "none",
                _ if visible => "triangle",
                _ => "none",
            },
            width: size("-width"),
            length: size("-length"),
        }
    }
}

use crate::OrderedListType;

/// Use the same compact triangle glyph in native lists and static previews.
pub fn bullet_font_family(mark: &str) -> Option<&'static str> {
    (mark == "▸").then_some("Arial Unicode MS")
}

pub fn format_ordered_marker(n: i32, list_type: OrderedListType) -> String {
    match list_type {
        OrderedListType::Decimal => format!("{n}."),
        OrderedListType::LowerAlpha => format!("{}.", to_alpha(n, false)),
        OrderedListType::UpperAlpha => format!("{}.", to_alpha(n, true)),
        OrderedListType::LowerRoman => format!("{}.", to_roman(n, false)),
        OrderedListType::UpperRoman => format!("{}.", to_roman(n, true)),
    }
}

fn to_alpha(n: i32, upper: bool) -> String {
    if n <= 0 {
        return n.to_string();
    }
    let mut v = n as u32;
    let mut chars = Vec::new();
    while v > 0 {
        v -= 1;
        let base = if upper { b'A' } else { b'a' };
        chars.push((base + (v % 26) as u8) as char);
        v /= 26;
    }
    chars.into_iter().rev().collect()
}

fn to_roman(n: i32, upper: bool) -> String {
    const TABLE: &[(i32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    if !(1..=3999).contains(&n) {
        return n.to_string();
    }
    let mut rem = n;
    let mut out = String::new();
    for &(val, sym) in TABLE {
        while rem >= val {
            out.push_str(sym);
            rem -= val;
        }
    }
    if upper { out } else { out.to_ascii_lowercase() }
}
