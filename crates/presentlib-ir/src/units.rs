use serde::{Deserialize, Serialize};
use thiserror::Error;

/// A CSS/layout length value. Internal canonical unit is points (`1 pt = 1/72 in`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Length {
    Pt(f32),
    Percent(f32),
    Auto,
}

impl Length {
    pub fn pt(v: f32) -> Self {
        Self::Pt(v)
    }

    pub fn percent(v: f32) -> Self {
        Self::Percent(v)
    }

    /// Resolve to points given an optional parent dimension (needed for `%`).
    pub fn resolve_pt(self, parent_pt: Option<f32>) -> Option<f32> {
        match self {
            Self::Pt(v) => Some(v),
            Self::Percent(p) => parent_pt.map(|base| base * (p / 100.0)),
            Self::Auto => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct Spacing {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl Spacing {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };

    pub fn all(v: f32) -> Self {
        Self {
            top: v,
            right: v,
            bottom: v,
            left: v,
        }
    }

    pub fn xy(v: f32, h: f32) -> Self {
        Self {
            top: v,
            right: h,
            bottom: v,
            left: h,
        }
    }

    pub fn horizontal(&self) -> f32 {
        self.left + self.right
    }

    pub fn vertical(&self) -> f32 {
        self.top + self.bottom
    }
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum UnitError {
    #[error("invalid length value: '{0}'")]
    InvalidLength(String),
    #[error("invalid spacing value: '{0}'")]
    InvalidSpacing(String),
}

/// Parse a length string (`"12pt"`, `"1.5in"`, `"2cm"`, `"16px"`, `"50%"`, `"auto"`, or bare `"14"` as pt).
pub fn parse_length(raw: &str) -> Result<Length, UnitError> {
    let s = raw.trim();
    if s.eq_ignore_ascii_case("auto") {
        return Ok(Length::Auto);
    }
    if let Some(num) = s.strip_suffix('%') {
        let v: f32 = num
            .trim()
            .parse()
            .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
        return Ok(Length::Percent(v));
    }
    if let Some(num) = s.strip_suffix("pt") {
        let v: f32 = num
            .trim()
            .parse()
            .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
        return Ok(Length::Pt(v));
    }
    if let Some(num) = s.strip_suffix("in") {
        let v: f32 = num
            .trim()
            .parse()
            .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
        return Ok(Length::Pt(v * 72.0));
    }
    if let Some(num) = s.strip_suffix("cm") {
        let v: f32 = num
            .trim()
            .parse()
            .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
        return Ok(Length::Pt(v * (72.0 / 2.54)));
    }
    if let Some(num) = s.strip_suffix("mm") {
        let v: f32 = num
            .trim()
            .parse()
            .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
        return Ok(Length::Pt(v * (72.0 / 25.4)));
    }
    if let Some(num) = s.strip_suffix("px") {
        let v: f32 = num
            .trim()
            .parse()
            .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
        // CSS reference pixel: 96px = 1in = 72pt => 1px = 0.75pt
        return Ok(Length::Pt(v * 0.75));
    }
    let v: f32 = s
        .parse()
        .map_err(|_| UnitError::InvalidLength(raw.to_string()))?;
    Ok(Length::Pt(v))
}

/// Parse a length strictly into points (rejects `%` and `auto`).
pub fn parse_pt(raw: &str) -> Result<f32, UnitError> {
    match parse_length(raw)? {
        Length::Pt(v) => Ok(v),
        _ => Err(UnitError::InvalidLength(raw.to_string())),
    }
}

/// Parse CSS-style 1/2/3/4-value spacing shorthand (e.g. `"14pt 22pt"`).
pub fn parse_spacing(raw: &str) -> Result<Spacing, UnitError> {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    if parts.is_empty() || parts.len() > 4 {
        return Err(UnitError::InvalidSpacing(raw.to_string()));
    }
    let vals: Result<Vec<f32>, _> = parts.iter().map(|p| parse_pt(p)).collect();
    let vals = vals.map_err(|_| UnitError::InvalidSpacing(raw.to_string()))?;
    Ok(match vals.as_slice() {
        [a] => Spacing::all(*a),
        [v, h] => Spacing::xy(*v, *h),
        [t, h, b] => Spacing {
            top: *t,
            right: *h,
            bottom: *b,
            left: *h,
        },
        [t, r, b, l] => Spacing {
            top: *t,
            right: *r,
            bottom: *b,
            left: *l,
        },
        _ => return Err(UnitError::InvalidSpacing(raw.to_string())),
    })
}

/// OOXML English Metric Units per point.
pub const EMU_PER_PT: f32 = 12_700.0;

/// Convert points to OOXML EMUs (`1 pt = 12700 EMU`).
pub fn pt_to_emu(pt: f32) -> i64 {
    (pt as f64 * EMU_PER_PT as f64).round() as i64
}

/// Convert points to OOXML hundredths of a point (`1 pt = 100`).
pub fn pt_to_hundredths(pt: f32) -> i32 {
    (pt * 100.0).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_units_correctly() {
        assert_eq!(parse_length("16pt").unwrap(), Length::Pt(16.0));
        assert_eq!(parse_length("1in").unwrap(), Length::Pt(72.0));
        assert_eq!(parse_length("16px").unwrap(), Length::Pt(12.0));
        assert_eq!(parse_length("50%").unwrap(), Length::Percent(50.0));
        assert_eq!(parse_length("auto").unwrap(), Length::Auto);
        assert_eq!(parse_length("24").unwrap(), Length::Pt(24.0));
    }

    #[test]
    fn parses_spacing_shorthands() {
        assert_eq!(parse_spacing("10pt").unwrap(), Spacing::all(10.0));
        assert_eq!(parse_spacing("14pt 22pt").unwrap(), Spacing::xy(14.0, 22.0));
        assert_eq!(
            parse_spacing("1 2 3 4").unwrap(),
            Spacing {
                top: 1.0,
                right: 2.0,
                bottom: 3.0,
                left: 4.0
            }
        );
    }
}
