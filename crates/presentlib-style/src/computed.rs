//! Computed-style value types and the per-node `ComputedStyle` record.

use presentlib_ir::{
    Align, Color, Gradient, HAlign, ImageFit, Justify, Length, Shadow, Spacing, Theme, VAlign,
    Weight,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackgroundImage {
    pub src: String,
    pub fit: ImageFit,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Solid(Color),
    Gradient(Gradient),
}

/// One `grid-template-columns` track.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridTrack {
    /// A flexible track with this weight (`1fr`).
    Fr(f32),
    /// A fixed track in points.
    Pt(f32),
    /// A track that is this percentage of the grid's width.
    Percent(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Display {
    Flex,
    Grid,
    Stack,
    Block,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Relative,
    Absolute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BorderStyle {
    #[default]
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BorderSide {
    pub width: f32,
    pub style: BorderStyle,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct BorderSides {
    pub top: Option<BorderSide>,
    pub right: Option<BorderSide>,
    pub bottom: Option<BorderSide>,
    pub left: Option<BorderSide>,
}

impl BorderSides {
    pub fn has_any(&self) -> bool {
        self.top.is_some() || self.right.is_some() || self.bottom.is_some() || self.left.is_some()
    }

    pub fn is_uniform(&self) -> bool {
        self.top == self.right && self.top == self.bottom && self.top == self.left
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextTransform {
    #[default]
    None,
    Uppercase,
    Lowercase,
    Capitalize,
}

impl TextTransform {
    pub fn apply(self, s: &str) -> String {
        match self {
            Self::None => s.to_string(),
            Self::Uppercase => s.to_uppercase(),
            Self::Lowercase => s.to_lowercase(),
            Self::Capitalize => {
                let mut out = String::with_capacity(s.len());
                let mut prev_ws = true;
                for ch in s.chars() {
                    if ch.is_whitespace() {
                        prev_ws = true;
                        out.push(ch);
                    } else if prev_ws {
                        for uc in ch.to_uppercase() {
                            out.push(uc);
                        }
                        prev_ws = false;
                    } else {
                        out.push(ch);
                    }
                }
                out
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    LineThrough,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComputedStyle {
    // Layout
    pub display: Display,
    pub flex_direction: FlexDirection,
    pub flex_wrap: bool,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub align_items: Align,
    pub justify_content: Justify,
    pub align_self: Option<Align>,
    pub row_gap: f32,
    pub column_gap: f32,
    pub grid_span: usize,
    #[serde(default)]
    pub grid_template_columns: Option<Vec<GridTrack>>,

    // Box model
    pub width: Length,
    pub height: Length,
    pub min_width: Option<Length>,
    pub max_width: Option<Length>,
    pub min_height: Option<Length>,
    pub max_height: Option<Length>,
    pub padding: Spacing,
    pub margin: Spacing,
    pub position: Position,
    pub top: Option<Length>,
    pub right: Option<Length>,
    pub bottom: Option<Length>,
    pub left: Option<Length>,
    pub z_index: i32,

    // Visual
    pub background: Option<Background>,
    #[serde(default)]
    pub background_image: Option<BackgroundImage>,
    pub border_width: f32,
    pub border_color: Option<Color>,
    #[serde(default)]
    pub border_style: BorderStyle,
    #[serde(default)]
    pub border_sides: BorderSides,
    pub border_radius: f32,
    pub box_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,
    /// Optional CSS-triggered SmartArt conversion (e.g. `smartart: chevron;`).
    pub smartart: Option<String>,
    /// Optional CSS SmartArt QuickStyle (e.g. `smartart-style: gradient;`).
    pub smartart_style: Option<String>,
    /// Optional CSS SmartArt ColorScheme (e.g. `smartart-colors: monochrome;`).
    pub smartart_colors: Option<String>,

    // Typography (inherited)
    pub color: Color,
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: Weight,
    pub italic: bool,
    pub line_height: f32,
    pub text_align: HAlign,
    pub vertical_align: VAlign,
    #[serde(default)]
    pub letter_spacing: f32,
    #[serde(default)]
    pub text_transform: TextTransform,
    #[serde(default)]
    pub text_decoration: TextDecoration,
}

impl ComputedStyle {
    pub fn resolved_borders(&self) -> BorderSides {
        let base = if self.border_width > 0.0
            && let Some(color) = self.border_color
        {
            Some(BorderSide {
                width: self.border_width,
                style: self.border_style,
                color,
            })
        } else {
            None
        };
        let resolve_side = |ovr: Option<BorderSide>| ovr.or(base).filter(|s| s.width > 0.0);
        BorderSides {
            top: resolve_side(self.border_sides.top),
            right: resolve_side(self.border_sides.right),
            bottom: resolve_side(self.border_sides.bottom),
            left: resolve_side(self.border_sides.left),
        }
    }

    pub fn root_default(theme: &Theme) -> Self {
        let body = theme.text_styles.get("body");
        Self::with_initial_non_typography(
            Display::Flex,
            Typography {
                color: body.map(|b| b.color).unwrap_or(Color::BLACK),
                font_family: body
                    .map(|b| b.font_family.clone())
                    .unwrap_or_else(|| theme.body_font.clone()),
                font_size: body.map(|b| b.font_size).unwrap_or(14.0),
                font_weight: body.map(|b| b.weight).unwrap_or(Weight::Regular),
                italic: false,
                line_height: body.map(|b| b.line_height).unwrap_or(1.35),
                text_align: HAlign::Left,
                vertical_align: VAlign::Top,
                letter_spacing: 0.0,
                text_transform: TextTransform::None,
                text_decoration: TextDecoration::None,
            },
        )
    }

    pub(crate) fn inherit_from(parent: &Self) -> Self {
        Self::with_initial_non_typography(
            Display::Block,
            Typography {
                color: parent.color,
                font_family: parent.font_family.clone(),
                font_size: parent.font_size,
                font_weight: parent.font_weight,
                italic: parent.italic,
                line_height: parent.line_height,
                text_align: parent.text_align,
                vertical_align: parent.vertical_align,
                letter_spacing: parent.letter_spacing,
                text_transform: parent.text_transform,
                text_decoration: parent.text_decoration,
            },
        )
    }

    /// Initial values for every non-inherited property, combined with the given
    /// display mode and typography.
    fn with_initial_non_typography(display: Display, typography: Typography) -> Self {
        Self {
            display,
            flex_direction: FlexDirection::Column,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            align_items: Align::Stretch,
            justify_content: Justify::Start,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_span: 1,
            grid_template_columns: None,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            padding: Spacing::ZERO,
            margin: Spacing::ZERO,
            position: Position::Relative,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            background: None,
            background_image: None,
            border_width: 0.0,
            border_color: None,
            border_style: BorderStyle::Solid,
            border_sides: BorderSides::default(),
            border_radius: 0.0,
            box_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            smartart: None,
            smartart_style: None,
            smartart_colors: None,
            color: typography.color,
            font_family: typography.font_family,
            font_size: typography.font_size,
            font_weight: typography.font_weight,
            italic: typography.italic,
            line_height: typography.line_height,
            text_align: typography.text_align,
            vertical_align: typography.vertical_align,
            letter_spacing: typography.letter_spacing,
            text_transform: typography.text_transform,
            text_decoration: typography.text_decoration,
        }
    }
}

/// The inherited typography properties of a [`ComputedStyle`].
struct Typography {
    color: Color,
    font_family: String,
    font_size: f32,
    font_weight: Weight,
    italic: bool,
    line_height: f32,
    text_align: HAlign,
    vertical_align: VAlign,
    letter_spacing: f32,
    text_transform: TextTransform,
    text_decoration: TextDecoration,
}
