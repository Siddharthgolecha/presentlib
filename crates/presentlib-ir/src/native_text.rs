//! Shared geometry for native text box controls and the static preview.

use std::collections::HashMap;

/// Built-in editable DrawingML text warp presets currently supported by presentlib.
pub fn warp_preset(value: &str) -> Option<&'static str> {
    match value {
        "arch-up" => Some("textArchUp"),
        "arch-down" => Some("textArchDown"),
        _ => None,
    }
}

/// An adjustment value in DrawingML's 100000ths convention.
pub fn warp_adjustment(value: &str) -> Option<i64> {
    let raw = value
        .trim()
        .strip_suffix('%')
        .unwrap_or(value.trim())
        .trim();
    let percentage: f64 = raw.parse().ok()?;
    (percentage.is_finite() && (0.0..=100.0).contains(&percentage))
        .then(|| (percentage * 1000.0).round() as i64)
}

pub fn warp_adjustment_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Parse a comma-separated list of uniquely named DrawingML warp guide adjustments.
pub fn warp_adjustments(value: &str) -> Option<Vec<(&str, i64)>> {
    let mut adjustments = Vec::new();
    for entry in value.split(',') {
        if adjustments.len() == 32 {
            return None;
        }
        let (name, value) = entry.trim().split_once('=')?;
        let name = name.trim();
        if !warp_adjustment_name(name) || adjustments.iter().any(|(seen, _)| *seen == name) {
            return None;
        }
        adjustments.push((name, warp_adjustment(value)?));
    }
    (!adjustments.is_empty()).then_some(adjustments)
}

pub fn warp_html_name(preset: &str) -> Option<&'static str> {
    match preset {
        "textArchUp" => Some("arch-up"),
        "textArchDown" => Some("arch-down"),
        _ => None,
    }
}

pub fn points(value: &str, min: f32, max: f32) -> Option<f32> {
    let value = value.trim();
    let pt = value.strip_suffix("pt").unwrap_or(value).parse().ok()?;
    (min..=max).contains(&pt).then_some(pt)
}

pub fn column_count(value: &str) -> Option<usize> {
    value.parse().ok().filter(|n| (1..=16).contains(n))
}

pub fn writing_mode(value: &str) -> Option<&'static str> {
    match value {
        "vertical" => Some("vert"),
        "vertical-270" => Some("vert270"),
        "stacked" => Some("wordArtVert"),
        _ => None,
    }
}

/// Parse a complete tab list. Reject a malformed setting instead of applying part of it.
pub fn tab_stops(value: &str) -> Option<Vec<(f32, &'static str)>> {
    let mut stops = Vec::new();
    for stop in value.split(',') {
        if stops.len() >= 32 {
            return None;
        }
        let (pos, align) = stop.trim().split_once(':').unwrap_or((stop, "left"));
        let align = match align.trim() {
            "left" => "l",
            "center" => "ctr",
            "right" => "r",
            "decimal" => "dec",
            _ => return None,
        };
        stops.push((points(pos, 0.0, 4000.0)?, align));
    }
    stops.sort_by(|a, b| a.0.total_cmp(&b.0));
    stops.dedup_by(|a, b| a.0 == b.0);
    Some(stops)
}

/// Default interval for native paragraph tabs, in points.
const DEFAULT_TAB_INTERVAL_PT: f32 = 72.0;

/// Advance between tab fields given the width of the following field.
pub fn tab_offset(
    stops: &[(f32, &str)],
    cursor: f32,
    width: f32,
    decimal_width: impl FnOnce() -> f32,
) -> f32 {
    let (position, align) = stops
        .iter()
        .copied()
        .find(|(p, _)| *p > cursor)
        .unwrap_or_else(|| {
            let stop = (cursor / DEFAULT_TAB_INTERVAL_PT).floor() + 1.0;
            (stop * DEFAULT_TAB_INTERVAL_PT, "l")
        });
    let aligned_width = match align {
        "ctr" => width / 2.0,
        "r" => width,
        "dec" => decimal_width(),
        _ => 0.0,
    };
    (position - aligned_width - cursor).max(0.0)
}

pub fn numbering_scheme(value: &str) -> Option<&'static str> {
    match value {
        "decimal" => Some("arabicPeriod"),
        "decimal-paren" => Some("arabicParenR"),
        "lower-alpha" => Some("alphaLcPeriod"),
        "upper-alpha" => Some("alphaUcPeriod"),
        "lower-roman" => Some("romanLcPeriod"),
        "upper-roman" => Some("romanUcPeriod"),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TextFlow {
    pub columns: usize,
    pub gap: f32,
    pub margin: f32,
    pub indent: f32,
    pub rotation: Option<i32>,
}

impl TextFlow {
    pub fn from_attrs(attrs: &HashMap<String, String>) -> Self {
        let length =
            |name: &str, min, max| attrs.get(name).and_then(|value| points(value, min, max));
        Self {
            columns: attrs
                .get("text-columns")
                .and_then(|v| column_count(v))
                .unwrap_or(1),
            gap: length("text-column-gap", 0.0, 1000.0).unwrap_or_default(),
            margin: length("paragraph-margin", 0.0, 1000.0).unwrap_or_default(),
            indent: length("first-line-indent", -1000.0, 1000.0)
                .or_else(|| length("hanging-indent", 0.0, 1000.0).map(|value| -value))
                .unwrap_or_default(),
            rotation: match attrs.get("text-writing").and_then(|v| writing_mode(v)) {
                Some("vert") => Some(90),
                Some("vert270") => Some(-90),
                _ => None,
            },
        }
    }

    /// Width of one column, after reserving paragraph margin and column gutters.
    pub fn column_width(self, body_width: f32) -> f32 {
        (body_width - self.margin - (self.columns - 1) as f32 * self.gap) / self.columns as f32
    }

    /// Capacity of a column in whole lines. Keep at least one line for overflow rendering.
    pub fn lines_per_column(self, height: f32, line_height: f32) -> usize {
        if self.columns == 1 {
            usize::MAX
        } else {
            (height / line_height).max(1.0) as usize
        }
    }
}
