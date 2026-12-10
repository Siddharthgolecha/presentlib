pub(super) fn parse_grid_template_columns(raw: &str) -> Option<Vec<f32>> {
    let s = raw.trim();
    if let Some(inner) = s.strip_prefix("repeat(").and_then(|r| r.strip_suffix(')'))
        && let Some((count_str, _track)) = inner.split_once(',')
        && let Ok(count) = count_str.trim().parse::<usize>()
    {
        return Some(vec![1.0; count.max(1)]);
    }
    let cols: Vec<f32> = s
        .split_whitespace()
        .filter_map(|tok| {
            let trimmed = tok.trim_end_matches("fr");
            trimmed.parse::<f32>().ok().or_else(|| {
                if tok.eq_ignore_ascii_case("auto") {
                    Some(1.0)
                } else {
                    None
                }
            })
        })
        .collect();
    if cols.is_empty() { None } else { Some(cols) }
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
