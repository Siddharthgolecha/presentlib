//! Parsers for compound CSS values (alignment keywords, gradients, shadows) and `var()` expansion.

use std::collections::HashMap;

use presentlib_ir::units::parse_pt;
use presentlib_ir::{Align, Color, Gradient, GradientStop, Justify, Shadow, Theme};

/// Default blur radius (pt) when a `box-shadow` omits it.
const DEFAULT_SHADOW_BLUR_PT: f32 = 8.0;
/// Maximum nested `var()` substitutions expanded per value.
const MAX_VAR_EXPANSIONS: usize = 5;

pub(crate) fn parse_align(v: &str) -> Option<Align> {
    match v.trim().to_ascii_lowercase().as_str() {
        "start" | "flex-start" => Some(Align::Start),
        "center" => Some(Align::Center),
        "end" | "flex-end" => Some(Align::End),
        "stretch" => Some(Align::Stretch),
        "baseline" => Some(Align::Baseline),
        _ => None,
    }
}

pub(crate) fn parse_justify(v: &str) -> Option<Justify> {
    match v.trim().to_ascii_lowercase().as_str() {
        "start" | "flex-start" => Some(Justify::Start),
        "center" => Some(Justify::Center),
        "end" | "flex-end" => Some(Justify::End),
        "space-between" => Some(Justify::SpaceBetween),
        "space-around" => Some(Justify::SpaceAround),
        "space-evenly" => Some(Justify::SpaceEvenly),
        _ => None,
    }
}

pub(crate) fn parse_linear_gradient(v: &str, theme: &Theme) -> Option<Gradient> {
    let lower = v.trim();
    let inner = lower
        .strip_prefix("linear-gradient(")
        .and_then(|s| s.strip_suffix(')'))?;
    let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
    if parts.len() < 2 {
        return None;
    }
    let mut angle = 180.0f32;
    let mut start_idx = 0;
    if let Some(deg_str) = parts[0].strip_suffix("deg")
        && let Ok(deg) = deg_str.trim().parse::<f32>()
    {
        angle = deg;
        start_idx = 1;
    } else if parts[0].eq_ignore_ascii_case("to right") {
        angle = 90.0;
        start_idx = 1;
    } else if parts[0].eq_ignore_ascii_case("to bottom") {
        angle = 180.0;
        start_idx = 1;
    } else if parts[0].eq_ignore_ascii_case("to top") {
        angle = 0.0;
        start_idx = 1;
    }

    let color_parts = &parts[start_idx..];
    if color_parts.len() < 2 {
        return None;
    }
    let mut stops = Vec::new();
    let last = (color_parts.len() - 1) as f32;
    for (idx, part) in color_parts.iter().enumerate() {
        let mut toks = part.split_whitespace();
        let color_tok = toks.next()?;
        let color = theme.resolve_color(color_tok)?;
        let pos = toks
            .next()
            .and_then(|p| p.strip_suffix('%'))
            .and_then(|n| n.parse::<f32>().ok())
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
            .unwrap_or_else(|| idx as f32 / last);
        stops.push(GradientStop { color, pos });
    }
    Some(Gradient { angle, stops })
}

pub(crate) fn parse_shadow(v: &str, theme: &Theme) -> Option<Shadow> {
    let mut nums = Vec::new();
    let mut color = Color::rgba(0, 0, 0, 0.15);
    let mut i = 0;
    let chars: Vec<char> = v.chars().collect();
    let mut tokens = Vec::new();
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let start = i;
        let mut paren = 0usize;
        while i < chars.len() && (!chars[i].is_whitespace() || paren > 0) {
            if chars[i] == '(' {
                paren += 1;
            } else if chars[i] == ')' {
                paren = paren.saturating_sub(1);
            }
            i += 1;
        }
        tokens.push(chars[start..i].iter().collect::<String>());
    }
    for tok in tokens {
        if let Ok(pt) = parse_pt(&tok) {
            nums.push(pt);
        } else if let Some(c) = theme.resolve_color(&tok) {
            color = c;
        }
    }
    if nums.len() >= 2 {
        Some(Shadow {
            x: nums[0],
            y: nums[1],
            blur: nums.get(2).copied().unwrap_or(DEFAULT_SHADOW_BLUR_PT),
            color,
        })
    } else {
        None
    }
}

pub(crate) fn expand_vars(input: &str, vars: &HashMap<String, String>) -> String {
    let mut out = input.to_string();
    for _ in 0..MAX_VAR_EXPANSIONS {
        let Some(start) = out.find("var(") else {
            break;
        };
        let rest = &out[start + 4..];
        let Some(end_rel) = rest.find(')') else {
            break;
        };
        let inner = &rest[..end_rel];
        let (var_name, fallback) = match inner.split_once(',') {
            Some((n, fb)) => (n.trim(), Some(fb.trim())),
            None => (inner.trim(), None),
        };
        let replacement = vars
            .get(var_name)
            .map(|s| s.as_str())
            .or(fallback)
            .unwrap_or("")
            .to_string();
        out.replace_range(start..start + 4 + end_rel + 1, &replacement);
    }
    out
}
