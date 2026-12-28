use presentlib_ir::Length;
use presentlib_ir::units::parse_length;

use crate::{GridArea, GridAreas, GridAutoRepeat, GridBreadth, GridLine, GridTrack};

const MAX_TRACKS: usize = 1024;

pub(super) fn parse_grid_tracks(raw: &str) -> Option<(Vec<GridTrack>, Option<GridAutoRepeat>)> {
    if raw.eq_ignore_ascii_case("none") {
        return Some((Vec::new(), None));
    }
    let (tracks, auto_repeat) = parse_track_list(raw, 0)?;
    if let Some(repeat) = &auto_repeat {
        if !tracks
            .iter()
            .chain(&repeat.tracks)
            .all(has_definite_breadth)
        {
            return None;
        }
    } else if tracks.is_empty() {
        return None;
    }
    Some((tracks, auto_repeat))
}

fn has_definite_breadth(track: &GridTrack) -> bool {
    match track {
        GridTrack::Pt(_) | GridTrack::Percent(_) => true,
        GridTrack::MinMax(min, max) => {
            matches!(min, GridBreadth::Pt(_) | GridBreadth::Percent(_))
                || matches!(max, GridBreadth::Pt(_) | GridBreadth::Percent(_))
        }
        _ => false,
    }
}

fn parse_track_list(raw: &str, depth: usize) -> Option<(Vec<GridTrack>, Option<GridAutoRepeat>)> {
    if depth >= 12 {
        return None;
    }
    let mut tracks = Vec::new();
    let mut auto_repeat: Option<GridAutoRepeat> = None;
    for token in split_top_level_whitespace(raw) {
        let used = tracks.len() + auto_repeat.as_ref().map_or(0, |repeat| repeat.tracks.len());
        if let Some(inner) = function(token, "repeat") {
            let (count, list) = inner.split_once(',')?;
            let count = count.trim();
            let (repeated, _) = parse_track_list(list, depth + 1)?;
            if repeated.is_empty() {
                return None;
            }
            if let Ok(count) = count.parse::<usize>() {
                let entries = count.checked_mul(repeated.len())?;
                if count == 0 || entries > MAX_TRACKS - used {
                    return None;
                }
                for _ in 0..count {
                    tracks.extend_from_slice(&repeated);
                }
            } else if depth == 0 && auto_repeat.is_none() && repeated.len() <= MAX_TRACKS - used {
                let collapse_empty = match count.to_ascii_lowercase().as_str() {
                    "auto-fill" => false,
                    "auto-fit" => true,
                    _ => return None,
                };
                auto_repeat = Some(GridAutoRepeat {
                    index: tracks.len(),
                    collapse_empty,
                    tracks: repeated,
                });
            } else {
                return None;
            }
        } else {
            if used == MAX_TRACKS {
                return None;
            }
            tracks.push(parse_track(token)?);
        }
    }
    Some((tracks, auto_repeat))
}

fn function<'a>(token: &'a str, name: &str) -> Option<&'a str> {
    let prefix = token.get(..name.len())?;
    if !prefix.eq_ignore_ascii_case(name) {
        return None;
    }
    token
        .get(name.len()..)?
        .strip_prefix('(')?
        .strip_suffix(')')
}

fn parse_track(token: &str) -> Option<GridTrack> {
    if let Some(inner) = function(token, "minmax") {
        let (min, max) = inner.split_once(',')?;
        let min = parse_breadth(min.trim())?;
        let max = parse_breadth(max.trim())?;
        if matches!(min, GridBreadth::Fr(_)) {
            return None;
        }
        return Some(GridTrack::MinMax(min, max));
    }
    if let Ok(weight) = token.parse::<f32>() {
        return nonnegative(weight).map(GridTrack::Fr);
    }
    Some(match parse_breadth(token)? {
        GridBreadth::Auto => GridTrack::Fr(1.0), // PresentLib's legacy explicit auto track.
        GridBreadth::MinContent => GridTrack::MinContent,
        GridBreadth::MaxContent => GridTrack::MaxContent,
        GridBreadth::Pt(v) => GridTrack::Pt(v),
        GridBreadth::Percent(v) => GridTrack::Percent(v),
        GridBreadth::Fr(v) => GridTrack::Fr(v),
    })
}

fn nonnegative(num: f32) -> Option<f32> {
    (num.is_finite() && num >= 0.0).then(|| num.min(10_000.0))
}

fn parse_breadth(token: &str) -> Option<GridBreadth> {
    let lower = token.to_ascii_lowercase();
    match lower.as_str() {
        "auto" => return Some(GridBreadth::Auto),
        "min-content" => return Some(GridBreadth::MinContent),
        "max-content" => return Some(GridBreadth::MaxContent),
        _ => {}
    }
    if let Some(weight) = lower.strip_suffix("fr") {
        return nonnegative(weight.parse().ok()?).map(GridBreadth::Fr);
    }
    match parse_length(&lower).ok()? {
        Length::Pt(v) => (v.is_finite() && v >= 0.0).then(|| GridBreadth::Pt(v.min(1_000_000.0))),
        Length::Percent(v) => {
            (v.is_finite() && v >= 0.0).then(|| GridBreadth::Percent(v.min(1_000_000.0)))
        }
        Length::Auto => None,
    }
}

/// Split on whitespace that is not inside parentheses.
pub(super) fn split_top_level_whitespace(raw: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = None;
    for (i, ch) in raw.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        match (start, ch.is_whitespace() && depth == 0) {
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

pub(super) fn parse_grid_line(raw: &str) -> Option<GridLine> {
    let lower = raw.trim().to_ascii_lowercase();
    let mut tokens = lower.split_ascii_whitespace();
    let first = tokens.next()?;
    let result = match first {
        "auto" => GridLine::Auto,
        "span" => {
            let span = tokens.next()?.parse::<u16>().ok()?;
            if span == 0 || usize::from(span) > MAX_TRACKS {
                return None;
            }
            GridLine::Span(span)
        }
        _ => {
            let line = first.parse::<i16>().ok()?;
            if line == 0 || usize::from(line.unsigned_abs()) > MAX_TRACKS + 1 {
                return None;
            }
            GridLine::Line(line)
        }
    };
    tokens.next().is_none().then_some(result)
}

pub(super) fn parse_grid_placement(raw: &str) -> Option<[GridLine; 2]> {
    let (start, end) = raw.split_once('/').unwrap_or((raw, "auto"));
    Some([parse_grid_line(start)?, parse_grid_line(end)?])
}

pub(super) fn parse_grid_areas(mut raw: &str) -> Option<GridAreas> {
    let mut matrix = Vec::<Vec<&str>>::new();
    while !raw.trim_start().is_empty() {
        raw = raw.trim_start();
        let q = raw.chars().next()?;
        if !matches!(q, '"' | '\'') {
            return None;
        }
        let end = 1 + raw[1..].find(q)?;
        let row: Vec<_> = raw[1..end].split_ascii_whitespace().collect();
        if row.is_empty()
            || row.len() > MAX_TRACKS
            || matrix.len() == MAX_TRACKS
            || matrix.first().is_some_and(|first| row.len() != first.len())
        {
            return None;
        }
        matrix.push(row);
        raw = &raw[end + 1..];
    }
    let columns = matrix.first()?.len();
    let mut bounds = std::collections::BTreeMap::new();
    for (row_idx, row) in matrix.iter().enumerate() {
        for (col_idx, name) in row.iter().copied().enumerate() {
            if name.bytes().all(|b| b == b'.') {
                continue;
            }
            if !grid_area_name(name) {
                return None;
            }
            let (top, left, bottom, right, count) = bounds
                .entry(name)
                .or_insert((row_idx, col_idx, row_idx, col_idx, 0usize));
            *top = (*top).min(row_idx);
            *left = (*left).min(col_idx);
            *bottom = (*bottom).max(row_idx);
            *right = (*right).max(col_idx);
            *count += 1;
        }
    }
    let areas = bounds
        .into_iter()
        .map(|(name, (top, left, bottom, right, count))| {
            if count != (bottom - top + 1) * (right - left + 1) {
                return None;
            }
            let lines = |start, end| {
                [
                    GridLine::Line(start as i16 + 1),
                    GridLine::Line(end as i16 + 2),
                ]
            };
            Some(GridArea {
                name: name.to_owned(),
                row: lines(top, bottom),
                column: lines(left, right),
            })
        })
        .collect::<Option<_>>()?;
    Some(GridAreas {
        rows: matrix.len(),
        columns,
        areas,
    })
}

pub(super) fn grid_area_name(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|ch| ch.is_alphabetic() || ch == '_' || ch == '-')
        && name
            .chars()
            .all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_grid_template_columns(raw: &str) -> Option<Vec<GridTrack>> {
        let (tracks, repeat) = parse_grid_tracks(raw)?;
        repeat.is_none().then_some(tracks)
    }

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
            Some(vec![
                GridTrack::MinMax(GridBreadth::Pt(0.0), GridBreadth::Fr(2.0)),
                Fr(1.0)
            ])
        );
    }

    #[test]
    fn unknown_tracks_reject_the_whole_declaration() {
        assert_eq!(parse_grid_template_columns("1fr unknown"), None);
        for invalid in [
            "repeat(auto-fit, 1fr)",
            "repeat(auto-fill, 100pt) 1fr",
            "repeat(auto-fill, 100pt) repeat(auto-fit, 30pt)",
            "repeat(2, repeat(auto-fit, 30pt))",
        ] {
            assert_eq!(parse_grid_tracks(invalid), None, "{invalid}");
        }
        assert_eq!(parse_grid_template_columns(""), None);
    }

    #[test]
    fn parses_grid_lines_and_rectangular_areas() {
        assert_eq!(
            parse_grid_placement("2 / span 3"),
            Some([GridLine::Line(2), GridLine::Span(3)])
        );
        assert_eq!(parse_grid_placement("span 0"), None);
        assert!(parse_grid_areas(r#""a a" "a .""#).is_none());
        assert!(parse_grid_areas(r#""a a" "b b""#).is_some());
    }
}
