use presentlib_ir::Length;
use presentlib_ir::units::parse_length;

use crate::GridTrack;

/// Parse a `grid-template-columns` value into tracks.
///
/// Accepts `fr` weights, bare numbers (weights), `auto` (one `fr`), lengths (`200pt`, `2in`,
/// `10%`), `minmax(<min>, <max>)` (the max decides the track) and `repeat(N, <tracks>)`.
/// Returns `None` when any track is not understood, so the declaration is ignored as a whole
/// instead of silently producing the wrong number of columns.
pub(super) fn parse_grid_template_columns(raw: &str) -> Option<Vec<GridTrack>> {
    let tracks = parse_track_list(raw)?;
    if tracks.is_empty() {
        None
    } else {
        Some(tracks)
    }
}

fn parse_track_list(raw: &str) -> Option<Vec<GridTrack>> {
    let mut tracks = Vec::new();
    for token in split_top_level_whitespace(raw) {
        if let Some(inner) = token
            .strip_prefix("repeat(")
            .and_then(|r| r.strip_suffix(')'))
        {
            let (count, list) = inner.split_once(',')?;
            let count: usize = count.trim().parse().ok()?;
            let repeated = parse_track_list(list)?;
            for _ in 0..count.max(1) {
                tracks.extend(repeated.iter().copied());
            }
        } else if let Some(inner) = token
            .strip_prefix("minmax(")
            .and_then(|r| r.strip_suffix(')'))
        {
            let (_min, max) = inner.split_once(',')?;
            tracks.push(parse_track(max.trim())?);
        } else {
            tracks.push(parse_track(token)?);
        }
    }
    Some(tracks)
}

fn parse_track(token: &str) -> Option<GridTrack> {
    let lower = token.to_ascii_lowercase();
    if lower == "auto" {
        return Some(GridTrack::Fr(1.0));
    }
    if let Some(weight) = lower.strip_suffix("fr") {
        return weight.trim().parse().ok().map(GridTrack::Fr);
    }
    if let Ok(weight) = lower.parse::<f32>() {
        return Some(GridTrack::Fr(weight));
    }
    match parse_length(&lower).ok()? {
        Length::Pt(v) => Some(GridTrack::Pt(v)),
        Length::Percent(p) => Some(GridTrack::Percent(p)),
        Length::Auto => Some(GridTrack::Fr(1.0)),
    }
}

/// Split on whitespace that is not inside parentheses.
fn split_top_level_whitespace(raw: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = None;
    for (i, ch) in raw.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let is_space = ch.is_whitespace() && depth == 0;
        match (start, is_space) {
            (None, false) => start = Some(i),
            (Some(s), true) => {
                parts.push(&raw[s..i]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        parts.push(&raw[s..]);
    }
    parts
}

pub(super) fn parse_grid_column_span(raw: &str) -> Option<usize> {
    let lower = raw.trim().to_ascii_lowercase();
    if let Some(idx) = lower.find("span") {
        let rest = lower[idx + 4..].trim();
        if let Some(num) = rest.split_whitespace().next()
            && let Ok(n) = num.parse::<usize>()
        {
            return Some(n.max(1));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fr_numbers_lengths_and_repeat() {
        use GridTrack::{Fr, Percent, Pt};
        assert_eq!(
            parse_grid_template_columns("2fr 1fr"),
            Some(vec![Fr(2.0), Fr(1.0)])
        );
        assert_eq!(
            parse_grid_template_columns("2 1 1"),
            Some(vec![Fr(2.0), Fr(1.0), Fr(1.0)])
        );
        assert_eq!(
            parse_grid_template_columns("200pt 1fr 10%"),
            Some(vec![Pt(200.0), Fr(1.0), Percent(10.0)])
        );
        assert_eq!(
            parse_grid_template_columns("repeat(2, 100pt)"),
            Some(vec![Pt(100.0); 2])
        );
        assert_eq!(
            parse_grid_template_columns("repeat(2, 1fr 2fr)"),
            Some(vec![Fr(1.0), Fr(2.0), Fr(1.0), Fr(2.0)])
        );
        assert_eq!(parse_grid_template_columns("auto"), Some(vec![Fr(1.0)]));
        assert_eq!(
            parse_grid_template_columns("minmax(0, 2fr) 1fr"),
            Some(vec![Fr(2.0), Fr(1.0)])
        );
    }

    #[test]
    fn unknown_tracks_reject_the_whole_declaration() {
        assert_eq!(parse_grid_template_columns("1fr max-content"), None);
        assert_eq!(
            parse_grid_template_columns("repeat(auto-fill, 100pt)"),
            None
        );
        assert_eq!(parse_grid_template_columns(""), None);
    }

    #[test]
    fn parses_grid_column_span() {
        assert_eq!(parse_grid_column_span("span 3"), Some(3));
        assert_eq!(parse_grid_column_span("span 0"), Some(1));
        assert_eq!(parse_grid_column_span("1 / 3"), None);
    }
}
