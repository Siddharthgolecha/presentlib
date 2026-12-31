use presentlib_ir::units::parse_length;

use super::grid::{
    grid_area_name, parse_grid_areas, parse_grid_line, parse_grid_placement, parse_grid_tracks,
    split_top_level_whitespace,
};
use crate::values::{parse_align, parse_justify};
use crate::{ComputedStyle, Display, FlexDirection, GridFlow, GridLine, IntrinsicSize};
use presentlib_ir::Length;

/// Display, flex, alignment, gap and sizing properties.
///
/// Each `apply_*_declaration` returns `true` when `name` belongs to its property group.
pub(super) fn apply_layout_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    apply_container_declaration(name, v, style)
        || apply_flex_declaration(name, v, style)
        || apply_alignment_declaration(name, v, style)
        || apply_gap_declaration(name, v, style)
        || apply_size_declaration(name, v, style)
        || apply_grid_declaration(name, v, style)
}

fn apply_container_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "container-type" => match v.trim().to_ascii_lowercase().as_str() {
            "normal" => {
                style.container_inline_size = false;
                style.container_block_size = false;
            }
            "inline-size" => {
                style.container_inline_size = true;
                style.container_block_size = false;
            }
            "size" => {
                style.container_inline_size = true;
                style.container_block_size = true;
            }
            _ => return false,
        },
        "container-name" => {
            let value = v.trim();
            if value.eq_ignore_ascii_case("none") {
                style.container_names.clear();
                return true;
            }
            let names: Vec<_> = value.split_whitespace().collect();
            if names.is_empty() || names.iter().any(|name| !valid_container_name(name)) {
                return false;
            }
            style.container_names = names.into_iter().map(str::to_owned).collect();
        }
        _ => return false,
    }
    true
}

fn valid_container_name(name: &str) -> bool {
    !name.eq_ignore_ascii_case("none")
        && !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
        && name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || matches!(ch, '_' | '-'))
}

/// `display` and the flex container/item properties.
fn apply_flex_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    if is_css_wide_keyword(v)
        && matches!(
            name,
            "display"
                | "flex-direction"
                | "flex-wrap"
                | "flex-flow"
                | "flex"
                | "flex-basis"
                | "flex-grow"
                | "flex-shrink"
                | "order"
                | "align-items"
                | "align-self"
                | "justify-items"
                | "justify-self"
                | "align-content"
                | "justify-content"
                | "gap"
                | "row-gap"
                | "column-gap"
                | "width"
                | "height"
                | "min-width"
                | "max-width"
                | "min-height"
                | "max-height"
                | "aspect-ratio"
                | "box-sizing"
                | "grid-template-columns"
                | "grid-template-rows"
                | "grid-auto-columns"
                | "grid-auto-rows"
                | "grid-auto-flow"
                | "grid-template-areas"
                | "grid-area"
                | "grid-row"
                | "grid-column"
                | "grid-column-start"
                | "grid-column-end"
                | "grid-row-start"
                | "grid-row-end"
                | "container-type"
                | "container-name"
        )
    {
        return true;
    }
    match name {
        "display" => {
            style.display = match v.to_ascii_lowercase().as_str() {
                "flex" => Display::Flex,
                "grid" => Display::Grid,
                "stack" => Display::Stack,
                "block" => Display::Block,
                "none" => Display::None,
                _ => return false,
            };
            style.explicit_block = style.display == Display::Block;
        }
        "flex-direction" => {
            let Some(direction) = flex_direction(v) else {
                return false;
            };
            style.flex_direction = direction;
        }
        "flex-wrap" => {
            let Some(wrap) = flex_wrap(v) else {
                return false;
            };
            wrap.apply(style);
        }
        "flex-flow" => return apply_flex_flow(v, style),
        "flex" => {
            return if v.eq_ignore_ascii_case("inherit")
                || v.eq_ignore_ascii_case("initial")
                || v.eq_ignore_ascii_case("unset")
                || v.eq_ignore_ascii_case("revert")
                || v.eq_ignore_ascii_case("revert-layer")
            {
                true
            } else {
                apply_flex_shorthand(v, style)
            };
        }
        "flex-basis" => {
            if v.trim().eq_ignore_ascii_case("content") {
                style.flex_basis_content = true;
                style.flex_basis = None;
            } else if let Some(basis) = parse_basis(v) {
                style.flex_basis_content = false;
                style.flex_basis = Some(basis);
            } else {
                return false;
            }
        }
        "flex-grow" => {
            let Some(n) = nonnegative_number(v) else {
                return false;
            };
            style.flex_grow = n;
        }
        "flex-shrink" => {
            let Some(n) = nonnegative_number(v) else {
                return false;
            };
            style.flex_shrink = n;
        }
        "order" => {
            let Ok(order) = v.parse() else {
                return false;
            };
            style.order = order;
        }
        _ => return false,
    }
    true
}

fn is_css_wide_keyword(value: &str) -> bool {
    ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| value.eq_ignore_ascii_case(keyword))
}

fn apply_flex_flow(v: &str, style: &mut ComputedStyle) -> bool {
    let mut direction = None;
    let mut wrap = None;
    for value in v.split_whitespace() {
        if let Some(item) = flex_direction(value)
            && direction.is_none()
        {
            direction = Some(item);
        } else if let Some(item) = flex_wrap(value)
            && wrap.is_none()
        {
            wrap = Some(item);
        } else {
            return false;
        }
    }
    style.flex_direction = direction.unwrap_or(FlexDirection::Row);
    wrap.unwrap_or_default().apply(style);
    true
}

/// `align-*` and `justify-*` properties.
fn apply_alignment_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "align-items" => {
            let Some(align) = parse_align(v) else {
                return false;
            };
            style.align_items = align;
        }
        "align-self" => {
            if !set_alignment(v, &mut style.align_self) {
                return false;
            }
        }
        "justify-items" => {
            if !set_alignment(v, &mut style.justify_items) {
                return false;
            }
        }
        "justify-self" => {
            if !set_alignment(v, &mut style.justify_self) {
                return false;
            }
        }
        "align-content" => {
            let Some(align) = parse_justify(v) else {
                return false;
            };
            style.align_content = Some(align);
        }
        "justify-content" => {
            let Some(justify) = parse_justify(v) else {
                return false;
            };
            style.justify_content = justify;
        }
        _ => return false,
    }
    true
}

fn flex_direction(value: &str) -> Option<FlexDirection> {
    Some(match value.to_ascii_lowercase().as_str() {
        "row" => FlexDirection::Row,
        "column" => FlexDirection::Column,
        "row-reverse" => FlexDirection::RowReverse,
        "column-reverse" => FlexDirection::ColumnReverse,
        _ => return None,
    })
}

#[derive(Default)]
enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    Reverse,
}

impl FlexWrap {
    fn apply(self, style: &mut ComputedStyle) {
        (style.flex_wrap, style.flex_wrap_reverse) = match self {
            Self::NoWrap => (false, false),
            Self::Wrap => (true, false),
            Self::Reverse => (true, true),
        };
    }
}

fn flex_wrap(value: &str) -> Option<FlexWrap> {
    Some(match value.to_ascii_lowercase().as_str() {
        "nowrap" => FlexWrap::NoWrap,
        "wrap" => FlexWrap::Wrap,
        "wrap-reverse" => FlexWrap::Reverse,
        _ => return None,
    })
}

fn set_alignment(value: &str, target: &mut Option<presentlib_ir::Align>) -> bool {
    if value.eq_ignore_ascii_case("auto") {
        *target = None;
    } else if let Some(align) = parse_align(value) {
        *target = Some(align);
    } else {
        return false;
    }
    true
}

fn nonnegative_number(value: &str) -> Option<f32> {
    let value: f32 = value.parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

const MAX_CSS_LENGTH: f32 = 1_000_000.0;

fn parse_basis(value: &str) -> Option<Length> {
    match parse_length(value).ok()? {
        Length::Auto => Some(Length::Auto),
        Length::Pt(n) if n.is_finite() && n >= 0.0 => Some(Length::Pt(n.min(MAX_CSS_LENGTH))),
        Length::Percent(n) if n.is_finite() && n >= 0.0 => {
            Some(Length::Percent(n.min(MAX_CSS_LENGTH)))
        }
        Length::Pt(_) | Length::Percent(_) => None,
    }
}

fn apply_flex_shorthand(value: &str, style: &mut ComputedStyle) -> bool {
    let parts = split_top_level_whitespace(value);
    let parsed = match parts.as_slice() {
        ["auto"] => Some((1.0, 1.0, Length::Auto, false)),
        ["none"] => Some((0.0, 0.0, Length::Auto, false)),
        ["initial"] => Some((0.0, 1.0, Length::Auto, false)),
        [one] => {
            if let Some(grow) = nonnegative_number(one) {
                // Retain PresentLib's legacy zero-point basis and independent shrink setting.
                style.flex_grow = grow;
                style.flex_basis = None;
                style.flex_basis_content = false;
                return true;
            }
            parse_flex_basis(one).map(|(basis, content)| (1.0, 1.0, basis, content))
        }
        [one, two] => nonnegative_number(one).and_then(|grow| {
            if let Some(shrink) = nonnegative_number(two) {
                Some((grow, shrink, Length::Percent(0.0), false))
            } else {
                parse_flex_basis(two).map(|(basis, content)| (grow, 1.0, basis, content))
            }
        }),
        [grow, shrink, basis] => nonnegative_number(grow)
            .zip(nonnegative_number(shrink))
            .zip(parse_flex_basis(basis))
            .map(|((grow, shrink), (basis, content))| (grow, shrink, basis, content)),
        _ => None,
    };
    if let Some((grow, shrink, basis, content)) = parsed {
        style.flex_grow = grow;
        style.flex_shrink = shrink;
        style.flex_basis_content = content;
        style.flex_basis = (!content).then_some(basis);
        true
    } else {
        false
    }
}

fn parse_flex_basis(value: &str) -> Option<(Length, bool)> {
    if value.trim().eq_ignore_ascii_case("content") {
        Some((Length::Auto, true))
    } else {
        parse_basis(value).map(|length| (length, false))
    }
}

fn gap(value: &str) -> Option<(f32, bool)> {
    if value.eq_ignore_ascii_case("normal") {
        return Some((0.0, false));
    }
    match parse_basis(value)? {
        Length::Pt(v) => Some((v, false)),
        Length::Percent(v) => Some((v, true)),
        Length::Auto => None,
    }
}

fn apply_gap_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "gap" => {
            let parts = split_top_level_whitespace(v);
            let parsed = match parts.as_slice() {
                [one] => gap(one).map(|g| (g, g)),
                [row, column] => gap(row).zip(gap(column)),
                _ => None,
            };
            let Some((row, column)) = parsed else {
                return false;
            };
            (style.row_gap, style.row_gap_percent) = row;
            (style.column_gap, style.column_gap_percent) = column;
        }
        "row-gap" => {
            let Some(row) = gap(v) else {
                return false;
            };
            (style.row_gap, style.row_gap_percent) = row;
        }
        "column-gap" => {
            let Some(column) = gap(v) else {
                return false;
            };
            (style.column_gap, style.column_gap_percent) = column;
        }
        _ => return false,
    }
    true
}

fn clamp_length(value: &str) -> Option<Length> {
    match parse_length(value).ok()? {
        Length::Auto => Some(Length::Auto),
        Length::Pt(n) if n.is_finite() => {
            Some(Length::Pt(n.clamp(-MAX_CSS_LENGTH, MAX_CSS_LENGTH)))
        }
        Length::Percent(n) if n.is_finite() => {
            Some(Length::Percent(n.clamp(-MAX_CSS_LENGTH, MAX_CSS_LENGTH)))
        }
        Length::Pt(_) | Length::Percent(_) => None,
    }
}

/// `width`, `height` and their min/max variants.
fn apply_size_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "width" => {
            let Some(length) = clamp_length(v) else {
                return false;
            };
            style.width = length;
        }
        "height" => {
            let Some(length) = clamp_length(v) else {
                return false;
            };
            style.height = length;
        }
        "min-width" => return set_size(v, &mut style.min_width, &mut style.min_width_intrinsic),
        "max-width" => return set_size(v, &mut style.max_width, &mut style.max_width_intrinsic),
        "min-height" => return set_size(v, &mut style.min_height, &mut style.min_height_intrinsic),
        "max-height" => return set_size(v, &mut style.max_height, &mut style.max_height_intrinsic),
        "aspect-ratio" => {
            let (w, h) = v.split_once('/').unwrap_or((v, "1"));
            if v.eq_ignore_ascii_case("auto") {
                style.aspect_ratio = None;
            } else if let Some((w, h)) =
                nonnegative_number(w.trim()).zip(nonnegative_number(h.trim()))
                && w > 0.0
                && h > 0.0
                && (w / h).is_finite()
            {
                style.aspect_ratio = Some(w / h);
            }
        }
        "box-sizing" => match v.to_ascii_lowercase().as_str() {
            "border-box" => style.content_box = false,
            "content-box" => style.content_box = true,
            _ => return false,
        },
        _ => return false,
    }
    true
}

fn set_size(
    value: &str,
    target: &mut Option<Length>,
    intrinsic: &mut Option<IntrinsicSize>,
) -> bool {
    let value = value.trim();
    let intrinsic_value = if value.eq_ignore_ascii_case("min-content") {
        Some(IntrinsicSize::MinContent)
    } else if value.eq_ignore_ascii_case("max-content") {
        Some(IntrinsicSize::MaxContent)
    } else if value
        .get(..12)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("fit-content("))
    {
        let Some(basis) = value[12..]
            .strip_suffix(')')
            .and_then(|argument| parse_basis(argument.trim()))
        else {
            return false;
        };
        if basis == Length::Auto {
            return false;
        }
        Some(IntrinsicSize::FitContent(basis))
    } else {
        None
    };
    if let Some(intrinsic_value) = intrinsic_value {
        *target = None;
        *intrinsic = Some(intrinsic_value);
        return true;
    }
    let Some(size) = parse_basis(value) else {
        return false;
    };
    *target = Some(size);
    *intrinsic = None;
    true
}

fn apply_grid_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    apply_grid_track_declaration(name, v, style) || apply_grid_placement_declaration(name, v, style)
}

/// Grid track sizing, auto-placement flow and named template areas.
fn apply_grid_track_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "grid-template-columns" | "grid-template-rows" | "grid-auto-columns" | "grid-auto-rows" => {
            if v.trim().eq_ignore_ascii_case("subgrid") {
                match name {
                    "grid-template-columns" => {
                        style.grid_template_columns = Some(Vec::new());
                        style.grid_template_columns_repeat = None;
                        style.grid_template_columns_subgrid = true;
                    }
                    "grid-template-rows" => {
                        style.grid_template_rows = Some(Vec::new());
                        style.grid_template_rows_repeat = None;
                        style.grid_template_rows_subgrid = true;
                    }
                    _ => return false,
                }
                return true;
            }
            let Some((tracks, auto_repeat)) = parse_grid_tracks(v) else {
                return false;
            };
            match name {
                "grid-template-columns" => {
                    style.grid_template_columns = Some(tracks);
                    style.grid_template_columns_repeat = auto_repeat;
                    style.grid_template_columns_subgrid = false;
                }
                "grid-template-rows" => {
                    style.grid_template_rows = Some(tracks);
                    style.grid_template_rows_repeat = auto_repeat;
                    style.grid_template_rows_subgrid = false;
                }
                "grid-auto-columns" if auto_repeat.is_none() => style.grid_auto_columns = tracks,
                "grid-auto-rows" if auto_repeat.is_none() => style.grid_auto_rows = tracks,
                _ => return false,
            }
        }
        "grid-auto-flow" => match v
            .to_ascii_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .as_slice()
        {
            ["row"] => style.grid_flow = GridFlow::Row,
            ["column"] => style.grid_flow = GridFlow::Column,
            ["dense"] | ["row", "dense"] | ["dense", "row"] => style.grid_flow = GridFlow::RowDense,
            ["column", "dense"] | ["dense", "column"] => style.grid_flow = GridFlow::ColumnDense,
            _ => return false,
        },
        "grid-template-areas" => {
            if v.eq_ignore_ascii_case("none") {
                style.grid_areas = Default::default();
            } else if let Some(areas) = parse_grid_areas(v) {
                style.grid_areas = areas;
            } else {
                return false;
            }
        }
        _ => return false,
    }
    true
}

/// Where an item sits in the grid: `grid-area`, `grid-row`, `grid-column` and their edges.
fn apply_grid_placement_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "grid-area" => return apply_grid_area(v, style),
        "grid-row" | "grid-column" => {
            let Some(lines) = parse_grid_placement(v) else {
                return false;
            };
            if name == "grid-row" {
                style.grid_row = Some(lines);
            } else {
                if let [GridLine::Span(n), GridLine::Auto] = lines {
                    style.grid_span = usize::from(n);
                }
                style.grid_column = Some(lines);
            }
        }
        "grid-row-start" | "grid-row-end" | "grid-column-start" | "grid-column-end" => {
            let Some(line) = parse_grid_line(v) else {
                return false;
            };
            let placement = if name.starts_with("grid-row") {
                &mut style.grid_row
            } else {
                &mut style.grid_column
            };
            let index = usize::from(name.ends_with("-end"));
            placement.get_or_insert([GridLine::Auto; 2])[index] = line;
        }
        _ => return false,
    }
    true
}

fn apply_grid_area(v: &str, style: &mut ComputedStyle) -> bool {
    if v.eq_ignore_ascii_case("auto") {
        style.grid_area = None;
        style.grid_row = Some([GridLine::Auto; 2]);
        style.grid_column = Some([GridLine::Auto; 2]);
    } else if grid_area_name(v) {
        style.grid_area = Some(v.to_owned());
        style.grid_row = None;
        style.grid_column = None;
    } else if let Some(lines) = parse_grid_area_lines(v) {
        style.grid_area = None;
        style.grid_row = Some([lines[0], lines[2]]);
        style.grid_column = Some([lines[1], lines[3]]);
    } else {
        return false;
    }
    true
}

/// The `row-start / column-start / row-end / column-end` lines of a `grid-area` shorthand;
/// omitted trailing lines are `auto`.
fn parse_grid_area_lines(v: &str) -> Option<[GridLine; 4]> {
    let parts: Vec<_> = v.split('/').map(parse_grid_line).collect();
    if parts.len() > 4 {
        return None;
    }
    let mut lines = [GridLine::Auto; 4];
    for (dest, value) in lines.iter_mut().zip(parts) {
        *dest = value?;
    }
    Some(lines)
}

#[cfg(test)]
mod tests {
    use super::{ComputedStyle, FlexDirection, apply_flex_declaration, apply_size_declaration};
    use crate::IntrinsicSize;
    use presentlib_ir::Length;

    #[test]
    fn flex_flow_applies_direction_and_wrap_without_partial_updates_on_invalid_input() {
        let mut style = ComputedStyle::root_default(&presentlib_ir::Theme::default_theme());
        assert!(apply_flex_declaration(
            "flex-flow",
            "column wrap-reverse",
            &mut style
        ));
        assert_eq!(style.flex_direction, FlexDirection::Column);
        assert!(style.flex_wrap && style.flex_wrap_reverse);
        assert!(!apply_flex_declaration(
            "flex-flow",
            "row wrap invalid",
            &mut style
        ));
        assert_eq!(style.flex_direction, FlexDirection::Column);
        assert!(style.flex_wrap && style.flex_wrap_reverse);
        assert!(apply_flex_declaration("flex-flow", "row", &mut style));
        assert_eq!(style.flex_direction, FlexDirection::Row);
        assert!(!style.flex_wrap && !style.flex_wrap_reverse);
    }

    #[test]
    fn min_max_size_properties_accept_intrinsic_bounds() {
        for name in ["min-width", "max-width", "min-height", "max-height"] {
            for (value, expected) in [
                ("min-content", IntrinsicSize::MinContent),
                ("max-content", IntrinsicSize::MaxContent),
                (
                    "fit-content(60pt)",
                    IntrinsicSize::FitContent(Length::Pt(60.0)),
                ),
                (
                    "fit-content(50%)",
                    IntrinsicSize::FitContent(Length::Percent(50.0)),
                ),
            ] {
                let mut style = ComputedStyle::root_default(&presentlib_ir::Theme::default_theme());
                assert!(apply_size_declaration(name, value, &mut style));
                let actual = match name {
                    "min-width" => style.min_width_intrinsic,
                    "max-width" => style.max_width_intrinsic,
                    "min-height" => style.min_height_intrinsic,
                    "max-height" => style.max_height_intrinsic,
                    _ => unreachable!(),
                };
                assert_eq!(actual, Some(expected), "{name}: {value}");
            }
        }

        let mut style = ComputedStyle::root_default(&presentlib_ir::Theme::default_theme());
        assert!(!apply_size_declaration(
            "min-width",
            "fit-content",
            &mut style
        ));
        for invalid in [
            "fit-content(auto)",
            "fit-content(-10pt)",
            "fit-content(10pt, 20pt)",
        ] {
            assert!(
                !apply_size_declaration("min-width", invalid, &mut style),
                "{invalid}"
            );
        }
    }
}
