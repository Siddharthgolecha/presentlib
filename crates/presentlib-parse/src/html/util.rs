use presentlib_ir::RawElement;

pub(super) fn first_attribute<'a>(
    el: &'a RawElement,
    names: &[&'static str],
) -> Option<(&'static str, &'a str)> {
    names
        .iter()
        .find_map(|&name| el.attrs.get(name).map(|value| (name, value.as_str())))
}

pub(super) fn parse_crop_rect(raw: &str) -> Option<[f32; 4]> {
    let vals: Vec<f32> = raw
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|token| {
            let value = token.trim_end_matches('%').parse::<f32>().ok()?;
            let fraction = if token.ends_with('%') || value.abs() > 1.0 {
                value / 100.0
            } else {
                value
            };
            (-1.0..1.0).contains(&fraction).then_some(fraction)
        })
        .collect::<Option<_>>()?;
    let crop = match vals.len() {
        1 => Some([vals[0], vals[0], vals[0], vals[0]]),
        2 => Some([vals[0], vals[1], vals[0], vals[1]]),
        3 => Some([vals[0], vals[1], vals[2], vals[1]]),
        4 => Some([vals[0], vals[1], vals[2], vals[3]]),
        _ => None,
    }?;
    (crop[0] + crop[2] < 1.0 && crop[1] + crop[3] < 1.0).then_some(crop)
}

pub(super) fn parse_f32_list(raw: &str) -> Vec<f32> {
    raw.split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<f32>().ok())
        .collect()
}

pub(super) fn parse_str_list(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}
