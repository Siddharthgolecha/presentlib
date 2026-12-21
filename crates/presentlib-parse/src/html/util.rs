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
        .filter_map(|s| {
            if let Some(pct) = s.strip_suffix('%') {
                pct.trim()
                    .parse::<f32>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .map(|v| (v / 100.0).clamp(0.0, 0.95))
            } else {
                s.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| {
                    if v > 1.0 {
                        (v / 100.0).clamp(0.0, 0.95)
                    } else {
                        v.clamp(0.0, 0.95)
                    }
                })
            }
        })
        .collect();
    match vals.len() {
        1 => Some([vals[0], vals[0], vals[0], vals[0]]),
        2 => Some([vals[0], vals[1], vals[0], vals[1]]),
        3 => Some([vals[0], vals[1], vals[2], vals[1]]),
        4 => Some([vals[0], vals[1], vals[2], vals[3]]),
        _ => None,
    }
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
