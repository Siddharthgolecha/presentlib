//! Parsers for compound CSS values (alignment keywords, gradients, shadows) and `var()` expansion.

use std::collections::{HashMap, HashSet};

use presentlib_ir::units::parse_pt;
use presentlib_ir::{
    Align, Color, Gradient, GradientCorner, GradientKind, GradientStop, Justify, Shadow, Theme,
};

/// Default blur radius (pt) when a `box-shadow` omits it.
const DEFAULT_SHADOW_BLUR_PT: f32 = 8.0;
/// Maximum nested `var()` substitutions expanded per value.
const MAX_VAR_EXPANSIONS: usize = 32;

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
        "stretch" | "normal" => Some(Justify::Stretch),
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
    let mut corner = None;
    let mut start_idx = 0;
    let p0 = parts[0].to_ascii_lowercase();
    if let Some(deg_str) = p0.strip_suffix("deg")
        && let Ok(deg) = deg_str.trim().parse::<f32>()
    {
        angle = deg;
        start_idx = 1;
    } else if let Some(direction) = parse_corner_direction(&p0) {
        corner = Some(direction);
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
        corner,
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
        corner: None,
        stops,
    })
}

fn parse_corner_direction(direction: &str) -> Option<GradientCorner> {
    let words: Vec<_> = direction.split_whitespace().collect();
    if words.len() != 3 || words[0] != "to" {
        return None;
    }
    let (vertical, horizontal) = match (words[1], words[2]) {
        ("top", "left") | ("left", "top") => (true, false),
        ("top", "right") | ("right", "top") => (true, true),
        ("bottom", "left") | ("left", "bottom") => (false, false),
        ("bottom", "right") | ("right", "bottom") => (false, true),
        _ => return None,
    };
    Some(match (vertical, horizontal) {
        (true, false) => GradientCorner::TopLeft,
        (true, true) => GradientCorner::TopRight,
        (false, false) => GradientCorner::BottomLeft,
        (false, true) => GradientCorner::BottomRight,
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
    let mut anchor = (0, 0.0_f32);
    for (index, part) in color_parts.iter().enumerate() {
        let tokens = split_top_level_ws(part);
        let color = theme.resolve_color(tokens.first()?)?;
        let position = tokens
            .get(1)
            .and_then(|p| p.strip_suffix('%'))
            .and_then(|n| n.parse::<f32>().ok())
            .filter(|n| n.is_finite())
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
            .or_else(|| (index + 1 == color_parts.len()).then_some(1.0));
        stops.push(GradientStop { color, pos: 0.0 });
        if let Some(position) = position {
            let (previous_index, previous_position) = anchor;
            let position = position.max(previous_position);
            if index > previous_index + 1 {
                let distance = (index - previous_index) as f32;
                for (offset, stop) in stops[previous_index + 1..index].iter_mut().enumerate() {
                    let fraction = (offset + 1) as f32 / distance;
                    stop.pos = previous_position + (position - previous_position) * fraction;
                }
            }
            stops[index].pos = position;
            anchor = (index, position);
        }
    }
    Some(stops)
}

pub(crate) fn parse_css_url(value: &str) -> Option<String> {
    let value = value.trim();
    let start = value.get(..4)?;
    if !start.eq_ignore_ascii_case("url(") {
        return None;
    }
    let rest = &value[4..];
    let end = function_end(rest)?;
    if !rest[end + 1..].trim().is_empty() {
        return None;
    }
    let path = rest[..end].trim();
    let path = if let Some(quote @ ('\'' | '"')) = path.chars().next() {
        path.strip_prefix(quote)?.strip_suffix(quote)?
    } else {
        path
    };
    (!path.is_empty()).then(|| path.to_owned())
}

pub(crate) fn split_top_level_commas(input: &str) -> Vec<&str> {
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

pub(crate) fn split_top_level_ws(input: &str) -> Vec<&str> {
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

pub(crate) fn parse_shadow(value: &str, theme: &Theme) -> Option<(bool, Shadow)> {
    let mut lengths = Vec::new();
    let mut color = None;
    let mut inset = false;
    for token in split_top_level_ws(value) {
        if token.eq_ignore_ascii_case("inset") && !inset {
            inset = true;
        } else if let Ok(points) = parse_pt(token)
            && points.is_finite()
        {
            lengths.push(points);
        } else if color.is_none() {
            color = Some(theme.resolve_color(token)?);
        } else {
            return None;
        }
    }
    let (x, y, blur) = match lengths.as_slice() {
        [x, y] => (*x, *y, DEFAULT_SHADOW_BLUR_PT),
        [x, y, blur] if *blur >= 0.0 => (*x, *y, *blur),
        [x, y, blur, spread] if *blur >= 0.0 && *spread == 0.0 => (*x, *y, *blur),
        _ => return None,
    };
    Some((
        inset,
        Shadow {
            x: x.clamp(-512.0, 512.0),
            y: y.clamp(-512.0, 512.0),
            blur: blur.clamp(0.0, 256.0),
            color: color.unwrap_or(Color::rgba(0, 0, 0, 0.15)),
        },
    ))
}

const MAX_CUSTOM_PROP_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub(crate) struct VarScope<'a> {
    parent: Option<&'a VarScope<'a>>,
    local: HashMap<String, Option<String>>,
    total_bytes: usize,
}

impl<'a> VarScope<'a> {
    pub(crate) fn empty() -> Self {
        Self {
            parent: None,
            local: HashMap::new(),
            total_bytes: 0,
        }
    }

    pub(crate) fn get(&self, name: &str) -> Option<&str> {
        if let Some(entry) = self.local.get(name) {
            return entry.as_deref();
        }
        self.parent.and_then(|parent| parent.get(name))
    }

    pub(crate) fn into_present_map(self) -> HashMap<String, String> {
        self.local
            .into_iter()
            .filter_map(|(k, v)| v.map(|val| (k, val)))
            .collect()
    }
}

pub(crate) fn expand_vars(input: &str, vars: &VarScope<'_>) -> Option<String> {
    substitute_vars(input, 0, &mut |name| vars.get(name).map(str::to_owned))
}

pub(crate) fn contains_var(input: &str) -> bool {
    variable_start(input).is_some()
}

pub(crate) fn resolve_custom_properties<'a>(
    inherited: &'a VarScope<'a>,
    local: HashMap<String, String>,
) -> VarScope<'a> {
    let mut resolver = VariableResolver {
        inherited,
        local: &local,
        cache: HashMap::new(),
        depth: 0,
        cyclic: cyclic_variables(&local),
    };
    let mut resolved = HashMap::with_capacity(local.len());
    let mut total_bytes = inherited.total_bytes;
    for name in local.keys() {
        let value = resolver.resolve(name).and_then(|v| {
            let added = name.len().saturating_add(v.len());
            if total_bytes.saturating_add(added) > MAX_CUSTOM_PROP_BYTES {
                None
            } else {
                total_bytes += added;
                Some(v)
            }
        });
        resolved.insert(name.clone(), value);
    }
    VarScope {
        parent: Some(inherited),
        local: resolved,
        total_bytes,
    }
}

struct VariableResolver<'a> {
    inherited: &'a VarScope<'a>,
    local: &'a HashMap<String, String>,
    cache: HashMap<String, Option<String>>,
    depth: usize,
    cyclic: HashSet<&'a str>,
}

impl VariableResolver<'_> {
    fn resolve(&mut self, name: &str) -> Option<String> {
        if let Some(cached) = self.cache.get(name) {
            return cached.clone();
        }
        let Some(value) = self.local.get(name) else {
            return self.inherited.get(name).map(str::to_owned);
        };
        if self.cyclic.contains(name) || self.depth >= MAX_VAR_EXPANSIONS {
            return self.inherited.get(name).map(str::to_owned);
        }
        self.depth += 1;
        let result = match value.as_str() {
            "inherit" | "unset" => self.inherited.get(name).map(str::to_owned),
            "initial" => None,
            _ => substitute_vars(value, 0, &mut |dependency| self.resolve(dependency))
                .or_else(|| self.inherited.get(name).map(str::to_owned)),
        };
        self.depth -= 1;
        self.cache.insert(name.to_owned(), result.clone());
        result
    }
}

/// A custom property is invalid if it belongs to a cycle anywhere in the references,
/// including references in fallbacks that substitution would never use.
fn cyclic_variables(local: &HashMap<String, String>) -> HashSet<&str> {
    let dependencies: HashMap<&str, Vec<&str>> = local
        .iter()
        .map(|(name, value)| {
            let targets = std::iter::successors(Some(value.as_str()), |rest| {
                variable_start(rest).map(|start| &rest[start + 4..])
            })
            .skip(1)
            .filter_map(|arguments| {
                let name = arguments[..arguments.find([',', ')'])?].trim();
                local.contains_key(name).then_some(name)
            })
            .collect();
            (name.as_str(), targets)
        })
        .collect();
    let mut incoming: HashMap<&str, Vec<&str>> = HashMap::new();
    for (&name, targets) in &dependencies {
        for &target in targets {
            incoming.entry(target).or_default().push(name);
        }
    }

    let mut ordered = Vec::with_capacity(local.len());
    let mut visited = HashSet::new();
    for &root in dependencies.keys() {
        let mut work = vec![(root, false)];
        while let Some((name, exiting)) = work.pop() {
            if exiting {
                ordered.push(name);
            } else if visited.insert(name) {
                work.push((name, true));
                work.extend(dependencies[name].iter().map(|&next| (next, false)));
            }
        }
    }

    // A reverse traversal in decreasing finish order visits one strongly connected
    // component at a time. Components with multiple vertices, or a self-edge, are cycles.
    visited.clear();
    let mut cyclic = HashSet::new();
    for root in ordered.into_iter().rev() {
        let mut component = Vec::new();
        let mut work = vec![root];
        while let Some(name) = work.pop() {
            if visited.insert(name) {
                component.push(name);
                work.extend(incoming.get(name).into_iter().flatten().copied());
            }
        }
        if component.len() > 1 || dependencies[root].contains(&root) {
            cyclic.extend(component);
        }
    }
    cyclic
}

fn substitute_vars(
    mut input: &str,
    depth: usize,
    get: &mut impl FnMut(&str) -> Option<String>,
) -> Option<String> {
    if depth >= MAX_VAR_EXPANSIONS {
        return None;
    }
    let mut output = String::new();
    while let Some(start) = variable_start(input) {
        output.push_str(&input[..start]);
        let rest = &input[start + 4..];
        let end = function_end(rest)?;
        let (name, fallback) = rest[..end]
            .split_once(',')
            .map_or((&rest[..end], None), |(n, f)| (n, Some(f)));
        let name = name.trim();
        if !name.starts_with("--") || name.len() == 2 || name.chars().any(char::is_whitespace) {
            return None;
        }
        let replacement = if let Some(value) = get(name) {
            value
        } else {
            substitute_vars(fallback?.trim(), depth + 1, get)?
        };
        output.push_str(&replacement);
        if output.len() > 64 * 1024 {
            return None;
        }
        input = &rest[end + 1..];
    }
    output.push_str(input);
    Some(output)
}

fn variable_start(input: &str) -> Option<usize> {
    let mut chars = input.char_indices();
    let mut quote = None;
    let mut previous_ident = false;
    while let Some((i, ch)) = chars.next() {
        if let Some(end) = quote {
            if ch == '\\' {
                chars.next();
            } else if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if !previous_ident
            && input
                .get(i..i + 4)
                .is_some_and(|v| v.eq_ignore_ascii_case("var("))
        {
            return Some(i);
        }
        previous_ident = ch.is_alphanumeric() || ch == '-' || ch == '_';
    }
    None
}

/// End of a CSS function's argument list, starting immediately after its opening parenthesis.
pub(crate) fn function_end(input: &str) -> Option<usize> {
    let mut depth = 0;
    let mut quote = None;
    let mut chars = input.char_indices();
    while let Some((i, ch)) = chars.next() {
        if let Some(end) = quote {
            if ch == '\\' {
                chars.next();
            } else if ch == end {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' if depth == 0 => return Some(i),
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_linear_gradient_corner_directions_in_either_order() {
        let theme = Theme::default_theme();
        for (direction, expected) in [
            ("to top left", GradientCorner::TopLeft),
            ("to left top", GradientCorner::TopLeft),
            ("to top right", GradientCorner::TopRight),
            ("to right top", GradientCorner::TopRight),
            ("to bottom left", GradientCorner::BottomLeft),
            ("to left bottom", GradientCorner::BottomLeft),
            ("to bottom right", GradientCorner::BottomRight),
            ("to right bottom", GradientCorner::BottomRight),
        ] {
            let gradient = parse_gradient(
                &format!("linear-gradient({direction}, #ff0000, #0000ff)"),
                &theme,
            )
            .unwrap();
            assert_eq!(gradient.corner, Some(expected), "{direction}");
        }
        let numeric = parse_gradient("linear-gradient(135deg, #ff0000, #0000ff)", &theme).unwrap();
        assert_eq!(numeric.angle, 135.0);
        assert_eq!(numeric.corner, None);
        let cardinal = parse_gradient("linear-gradient(to top, #ff0000, #0000ff)", &theme).unwrap();
        assert_eq!(cardinal.angle, 0.0);
        assert_eq!(cardinal.corner, None);
    }

    #[test]
    fn gradient_stops_follow_surrounding_positions_and_never_decrease() {
        let theme = Theme::default_theme();
        for (stops, expected) in [
            ("#f00 20%, #0f0, #00f 90%", vec![0.2, 0.55, 0.9]),
            (
                "#f00, #0f0 75%, #00f, #fff 50%",
                vec![0.0, 0.75, 0.75, 0.75],
            ),
            ("#f00 20%, #0f0, #00f 80%", vec![0.2, 0.5, 0.8]),
            ("#f00 60%, #0f0, #00f", vec![0.6, 0.8, 1.0]),
        ] {
            for function in ["linear-gradient", "radial-gradient"] {
                let gradient = parse_gradient(&format!("{function}({stops})"), &theme).unwrap();
                let actual = gradient
                    .stops
                    .iter()
                    .map(|stop| stop.pos)
                    .collect::<Vec<_>>();
                assert_eq!(actual, expected, "{function}({stops})");
            }
        }
    }

    #[test]
    fn unused_fallbacks_still_contribute_variable_dependencies() {
        let local = [
            ("--base", "red"),
            ("--cyclic", "var(--base, var(--peer, var(--branch)))"),
            ("--peer", "var(--cyclic)"),
            ("--branch", "var(--peer, green)"),
            ("--usable", "var(--branch, blue)"),
        ]
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect();
        let empty = VarScope::empty();
        let resolved = resolve_custom_properties(&empty, local);
        assert_eq!(resolved.get("--base"), Some("red"));
        assert_eq!(resolved.get("--usable"), Some("blue"));
        assert_eq!(resolved.get("--cyclic"), None);
        assert_eq!(resolved.get("--peer"), None);
        assert_eq!(resolved.get("--branch"), None);
    }
}
