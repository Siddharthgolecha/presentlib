use presentlib_ir::units::{parse_length, parse_pt};
use presentlib_ir::{FontChoice, HAlign, Length, TextDir, Theme, VAlign, Weight};

use crate::{
    ComputedStyle, ListStyleType, TextDecoration, TextOverflow, TextTransform, WhiteSpace,
};

/// Font, colour and text alignment properties.
pub(super) fn apply_text_declaration(
    name: &str,
    v: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
) -> bool {
    if ["inherit", "initial", "unset", "revert", "revert-layer"]
        .iter()
        .any(|keyword| v.eq_ignore_ascii_case(keyword))
        && matches!(
            name,
            "color"
                | "font"
                | "font-family"
                | "font-size"
                | "font-weight"
                | "font-style"
                | "line-height"
                | "text-align"
                | "text-indent"
                | "vertical-align"
                | "direction"
                | "text-overflow"
                | "line-clamp"
                | "white-space"
                | "text-wrap"
                | "letter-spacing"
                | "text-transform"
                | "text-decoration"
                | "list-style"
                | "list-style-type"
        )
    {
        return true;
    }
    apply_font_declaration(name, v, style, theme)
        || apply_alignment_declaration(name, v, style)
        || apply_text_effect_declaration(name, v, style)
}

/// Colour, font face, size, weight, style and line height.
fn apply_font_declaration(name: &str, v: &str, style: &mut ComputedStyle, theme: &Theme) -> bool {
    match name {
        "color" => {
            let Some(color) = theme.resolve_color(v) else {
                return false;
            };
            style.color = color;
        }
        "font-family" | "font" => {
            let Some(families) = parse_font_family_list(v) else {
                return false;
            };
            let mut choices = families.iter().map(|&token| {
                let family = if families.len() > 1 && token.eq_ignore_ascii_case("monospace") {
                    "monospace".to_owned()
                } else {
                    theme.resolve_font(token)
                };
                FontChoice {
                    theme: Theme::font_token_role(token)
                        .and_then(|role| theme.font_link(role, &family)),
                    family,
                }
            });
            let primary = choices.next().expect("a font list has at least one family");
            style.font_family = primary.family;
            style.font_theme = primary.theme;
            style.font_fallbacks = choices.collect();
        }
        "font-size" => return apply_font_size(v, style),
        "font-weight" => {
            let Some(weight) = Weight::parse(v) else {
                return false;
            };
            style.font_weight = weight;
        }
        "font-style" => {
            if v.eq_ignore_ascii_case("italic") {
                style.italic = true;
            } else if v.eq_ignore_ascii_case("normal") {
                style.italic = false;
            } else {
                return false;
            }
        }
        "line-height" => return apply_line_height(v, style),
        _ => return false,
    }
    true
}

/// Commas inside quoted family names belong to that name.
fn parse_font_family_list(value: &str) -> Option<Vec<&str>> {
    let mut choices = Vec::new();
    let mut start = 0;
    let mut quote = None;
    let mut escaped = false;
    for (index, ch) in value.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
        } else if Some(ch) == quote {
            quote = None;
        } else if quote.is_none() {
            match ch {
                '\'' | '"' => quote = Some(ch),
                ',' => {
                    choices.push(value[start..index].trim());
                    start = index + 1;
                }
                _ => {}
            }
        }
    }
    choices.push(value[start..].trim());
    (quote.is_none()
        && !escaped
        && choices
            .iter()
            .all(|choice| !choice.trim_matches(['\'', '"']).trim().is_empty()))
    .then_some(choices)
}

fn apply_font_size(v: &str, style: &mut ComputedStyle) -> bool {
    let Ok(length) = parse_length(v) else {
        return false;
    };
    let point_size = match length {
        Length::Pt(pt) => pt,
        Length::Percent(pct) => style.font_size * pct / 100.0,
        Length::Auto => return false,
    };
    if !point_size.is_finite() || point_size < 0.0 {
        return false;
    }
    style.font_size = point_size.min(10_000.0);
    true
}

fn apply_line_height(v: &str, style: &mut ComputedStyle) -> bool {
    if let Ok(multiplier) = v.parse::<f32>()
        && multiplier.is_finite()
        && multiplier >= 0.0
    {
        style.line_height = multiplier.min(10_000.0);
        style.line_height_pt = None;
    } else if v.eq_ignore_ascii_case("normal") {
        style.line_height = 1.35;
        style.line_height_pt = None;
    } else {
        let Ok(length) = parse_length(v) else {
            return false;
        };
        let Some(points) = length.resolve_pt(Some(style.font_size)) else {
            return false;
        };
        if !points.is_finite() || points < 0.0 {
            return false;
        }
        style.line_height_pt = Some(points.min(10_000.0));
    }
    true
}

/// Horizontal and vertical alignment and text direction.
fn apply_alignment_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "text-align" => {
            let (align, logical_start) = match v.to_ascii_lowercase().as_str() {
                "left" => (HAlign::Left, None),
                "right" => (HAlign::Right, None),
                "center" => (HAlign::Center, None),
                "justify" => (HAlign::Justify, None),
                "start" => (HAlign::Left, Some(true)),
                "end" => (HAlign::Right, Some(false)),
                _ => return false,
            };
            style.text_align = align;
            style.text_align_start = logical_start;
            style.resolve_logical_alignment();
        }
        "vertical-align" => match v.to_ascii_lowercase().as_str() {
            "top" => style.vertical_align = VAlign::Top,
            "middle" | "center" => style.vertical_align = VAlign::Middle,
            "bottom" => style.vertical_align = VAlign::Bottom,
            _ => return false,
        },
        "direction" => {
            style.dir = match v.to_ascii_lowercase().as_str() {
                "ltr" => TextDir::Ltr,
                "rtl" => TextDir::Rtl,
                _ => return false,
            };
            style.resolve_logical_alignment();
        }
        _ => return false,
    }
    true
}

/// White space, letter spacing, transform, decoration and list style.
fn apply_text_effect_declaration(name: &str, v: &str, style: &mut ComputedStyle) -> bool {
    match name {
        "text-overflow" => {
            style.text_overflow = match v.to_ascii_lowercase().as_str() {
                "clip" => TextOverflow::Clip,
                "ellipsis" => TextOverflow::Ellipsis,
                _ => return false,
            };
        }
        "line-clamp" => {
            if v.eq_ignore_ascii_case("none") {
                style.line_clamp = None;
            } else {
                let Ok(lines) = v.parse::<usize>() else {
                    return false;
                };
                if lines == 0 {
                    return false;
                }
                style.line_clamp = Some(lines.min(10_000));
            }
        }
        "white-space" => {
            style.white_space = Some(match v.to_ascii_lowercase().as_str() {
                "normal" => WhiteSpace::Normal,
                "nowrap" => WhiteSpace::NoWrap,
                "pre" => WhiteSpace::Pre,
                "pre-wrap" => WhiteSpace::PreWrap,
                "pre-line" => WhiteSpace::PreLine,
                _ => return false,
            });
        }
        "text-wrap" => match v.to_ascii_lowercase().as_str() {
            "wrap" => style.text_wrap_balance = false,
            "balance" => style.text_wrap_balance = true,
            _ => return false,
        },
        "letter-spacing" => {
            if v.eq_ignore_ascii_case("normal") {
                style.letter_spacing = 0.0;
            } else if let Ok(pt) = parse_pt(v)
                && pt.is_finite()
            {
                style.letter_spacing = pt.clamp(-1_000.0, 1_000.0);
            } else {
                return false;
            }
        }
        "text-indent" => {
            let Ok(length) = parse_length(v) else {
                return false;
            };
            style.text_indent = Some(match length {
                Length::Pt(points) if points.is_finite() => {
                    Length::Pt(points.clamp(-1000.0, 1000.0))
                }
                Length::Percent(percent) if percent.is_finite() => {
                    Length::Percent(percent.clamp(-1000.0, 1000.0))
                }
                Length::Pt(_) | Length::Percent(_) | Length::Auto => return false,
            });
        }
        "text-transform" => match v.to_ascii_lowercase().as_str() {
            "none" => style.text_transform = TextTransform::None,
            "uppercase" => style.text_transform = TextTransform::Uppercase,
            "lowercase" => style.text_transform = TextTransform::Lowercase,
            "capitalize" => style.text_transform = TextTransform::Capitalize,
            _ => return false,
        },
        "text-warp" => {
            let Some(preset) = presentlib_ir::native_text::warp_preset(v) else {
                return false;
            };
            style.text_warp = Some(preset.to_owned());
        }
        "text-warp-adjustment" => {
            let Some(adjustments) = presentlib_ir::native_text::warp_adjustments(v) else {
                return false;
            };
            style.text_warp_adjustments = adjustments
                .into_iter()
                .map(|(name, value)| (name.to_owned(), value))
                .collect();
        }
        "text-decoration" => match v.to_ascii_lowercase().as_str() {
            "none" => style.text_decoration = TextDecoration::None,
            "underline" => style.text_decoration = TextDecoration::Underline,
            "line-through" => style.text_decoration = TextDecoration::LineThrough,
            _ => return false,
        },
        "list-style-type" | "list-style" => return apply_list_style(v, style),
        _ => return false,
    }
    true
}

fn apply_list_style(v: &str, style: &mut ComputedStyle) -> bool {
    let token = v
        .split_whitespace()
        .next()
        .unwrap_or(v)
        .to_ascii_lowercase();
    style.list_style_type = Some(match token.as_str() {
        "none" => ListStyleType::None,
        "disc" | "bullet" | "circle" | "square" => ListStyleType::Disc,
        "dash" => ListStyleType::Dash,
        "decimal" | "number" | "numbered" => ListStyleType::Decimal,
        "lower-alpha" | "lower-latin" => ListStyleType::LowerAlpha,
        "upper-alpha" | "upper-latin" => ListStyleType::UpperAlpha,
        "lower-roman" => ListStyleType::LowerRoman,
        "upper-roman" => ListStyleType::UpperRoman,
        _ => return false,
    });
    true
}

#[cfg(test)]
mod tests {
    use super::apply_text_declaration;
    use crate::{ComputedStyle, TextOverflow};
    use presentlib_ir::Theme;

    #[test]
    fn text_clamping_declarations_accept_supported_values_only() {
        let theme = Theme::default_theme();
        let mut style = ComputedStyle::root_default(&theme);
        assert!(apply_text_declaration(
            "text-overflow",
            "ellipsis",
            &mut style,
            &theme
        ));
        assert_eq!(style.text_overflow, TextOverflow::Ellipsis);
        assert!(apply_text_declaration(
            "line-clamp",
            "2",
            &mut style,
            &theme
        ));
        assert_eq!(style.line_clamp, Some(2));
        assert!(apply_text_declaration(
            "line-clamp",
            "none",
            &mut style,
            &theme
        ));
        assert_eq!(style.line_clamp, None);
        assert!(!apply_text_declaration(
            "line-clamp",
            "0",
            &mut style,
            &theme
        ));
        assert!(!apply_text_declaration(
            "text-overflow",
            "fade",
            &mut style,
            &theme
        ));
        assert!(apply_text_declaration(
            "text-overflow",
            "ellipsis",
            &mut style,
            &theme
        ));
        assert!(apply_text_declaration(
            "line-clamp",
            "2",
            &mut style,
            &theme
        ));
        let child = ComputedStyle::inherit_from(&style);
        assert_eq!(child.text_overflow, TextOverflow::Clip);
        assert_eq!(child.line_clamp, None);
    }

    #[test]
    fn text_wrap_balance_is_inherited_and_accepts_only_wrap_or_balance() {
        let theme = Theme::default_theme();
        let mut style = ComputedStyle::root_default(&theme);
        assert!(apply_text_declaration(
            "text-wrap",
            "balance",
            &mut style,
            &theme
        ));
        assert!(style.text_wrap_balance);
        assert!(ComputedStyle::inherit_from(&style).text_wrap_balance);
        assert!(apply_text_declaration(
            "text-wrap",
            "wrap",
            &mut style,
            &theme
        ));
        assert!(!style.text_wrap_balance);
        assert!(!apply_text_declaration(
            "text-wrap",
            "pretty",
            &mut style,
            &theme
        ));
    }
}
