//! Parsers for compound CSS values (alignment keywords, gradients, shadows) and `var()` expansion.

use std::collections::HashMap;

use presentlib_ir::units::parse_pt;
use presentlib_ir::{Align, Color, Gradient, GradientKind, GradientStop, Justify, Shadow, Theme};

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

pub(crate) fn parse_gradient(v: &str, theme: &Theme) -> Option<Gradient> {
    let trimmed = v.trim();
    if let Some(g) = parse_linear_gradient(trimmed, theme) {
        return Some(g);
    }
    parse_radial_gradient(trimmed, theme)
}

pub(crate) fn parse_linear_gradient(v: &str, theme: &Theme) -> Option<Gradient> {
    let lower = v.trim();
    let inner = lower
        .strip_prefix("linear-gradient(")
        .and_then(|s| s.strip_suffix(')'))?;
    let parts = split_top_level_commas(inner);
    if parts.len() < 2 {
        return None;
    }
    let mut angle = 180.0f32;
    let mut start_idx = 0;
    let p0 = parts[0].to_ascii_lowercase();
    if let Some(deg_str) = p0.strip_suffix("deg")
        && let Ok(deg) = deg_str.trim().parse::<f32>()
    {
        angle = deg;
        start_idx = 1;
    } else if p0 == "to right" {
        angle = 90.0;
        start_idx = 1;
    } else if p0 == "to left" {
        angle = 270.0;
        start_idx = 1;
    } else if p0 == "to bottom" {
        angle = 180.0;
        start_idx = 1;
    } else if p0 == "to top" {
        angle = 0.0;
        start_idx = 1;
    }

    let stops = parse_gradient_stops(&parts[start_idx..], theme)?;
    Some(Gradient {
        kind: GradientKind::Linear,
        angle,
        stops,
    })
}

pub(crate) fn parse_radial_gradient(v: &str, theme: &Theme) -> Option<Gradient> {
    let trimmed = v.trim();
    let inner = trimmed
        .strip_prefix("radial-gradient(")
        .and_then(|s| s.strip_suffix(')'))?;
    let parts = split_top_level_commas(inner);
    if parts.len() < 2 {
        return None;
    }
    let mut start_idx = 0;
    let mut cx = 0.5f32;
    let mut cy = 0.5f32;

    // First arg may be shape / position descriptor (e.g. "circle", "circle at 30% 40%", "at center")
    let p0_lower = parts[0].to_ascii_lowercase();
    if p0_lower.starts_with("circle")
        || p0_lower.starts_with("ellipse")
        || p0_lower.starts_with("at ")
        || p0_lower.contains(" at ")
    {
        if let Some((_, pos_str)) = p0_lower.split_once("at ") {
            let coords: Vec<&str> = pos_str.split_whitespace().collect();
            if let Some(x) = coords.first().and_then(|s| parse_pos_coord(s, true)) {
                cx = x;
            }
            if let Some(y) = coords.get(1).and_then(|s| parse_pos_coord(s, false)) {
                cy = y;
            }
        }
        start_idx = 1;
    }

    let stops = parse_gradient_stops(&parts[start_idx..], theme)?;
    Some(Gradient {
        kind: GradientKind::Radial { cx, cy },
        angle: 0.0,
        stops,
    })
}

fn parse_pos_coord(tok: &str, horizontal: bool) -> Option<f32> {
    match tok {
        "center" => Some(0.5),
        "left" if horizontal => Some(0.0),
        "right" if horizontal => Some(1.0),
        "top" if !horizontal => Some(0.0),
        "bottom" if !horizontal => Some(1.0),
        other => other
            .strip_suffix('%')
            .and_then(|n| n.parse::<f32>().ok())
            .map(|p| (p / 100.0).clamp(0.0, 1.0)),
    }
}

fn parse_gradient_stops(color_parts: &[&str], theme: &Theme) -> Option<Vec<GradientStop>> {
    if color_parts.len() < 2 {
        return None;
    }
    let mut stops = Vec::with_capacity(color_parts.len());
    let last = (color_parts.len() - 1) as f32;
    for (idx, part) in color_parts.iter().enumerate() {
        let mut toks = split_top_level_ws(part);
        if toks.is_empty() {
            return None;
        }
        let color = theme.resolve_color(toks.remove(0))?;
        let pos = toks
            .first()
            .and_then(|p| p.strip_suffix('%'))
            .and_then(|n| n.parse::<f32>().ok())
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
            .unwrap_or_else(|| idx as f32 / last);
        stops.push(GradientStop { color, pos });
    }
    Some(stops)
}

pub(crate) fn parse_css_url(v: &str) -> Option<String> {
    let trimmed = v.trim();
    let lower = trimmed.to_ascii_lowercase();
    let idx = lower.find("url(")?;
    let rest = &trimmed[idx + 4..];
    let end = rest.find(')')?;
    let inner = rest[..end]
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

fn split_top_level_commas(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                out.push(input[start..idx].trim());
                start = idx + 1;
            }
            _ => {}
        }
    }
    out.push(input[start..].trim());
    out
}

fn split_top_level_ws(input: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start: Option<usize> = None;
    let mut depth = 0usize;
    for (idx, ch) in input.char_indices() {
        match ch {
            '(' => {
                if start.is_none() {
                    start = Some(idx);
                }
                depth += 1;
            }
            ')' => depth = depth.saturating_sub(1),
            c if c.is_whitespace() && depth == 0 => {
                if let Some(s) = start.take() {
                    out.push(&input[s..idx]);
                }
            }
            _ => {
                if start.is_none() {
                    start = Some(idx);
                }
            }
        }
    }
    if let Some(s) = start {
        out.push(&input[s..]);
    }
    out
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
