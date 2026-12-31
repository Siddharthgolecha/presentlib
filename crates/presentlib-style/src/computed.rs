//! Computed-style value types and the per-node `ComputedStyle` record.

use presentlib_ir::{
    Align, Color, Gradient, HAlign, ImageFit, Justify, Length, Shadow, Spacing, TextDir, Theme,
    VAlign, Weight,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSource {
    pub origin: Option<String>,
    pub span: presentlib_ir::SourceSpan,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AudioSources {
    pub transition: Option<AudioSource>,
    pub background: Option<AudioSource>,
    pub range: Option<AudioSource>,
    pub animation: Option<AudioSource>,
}

/// Text properties declared on a node itself (by CSS, an inline style or an attribute),
/// as opposed to inherited or defaulted. Not inherited by children.
///
/// The writer uses this to keep an authored value that happens to equal the template's
/// inherited one, so the value stays put when the template changes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuthoredText(u16);

impl AuthoredText {
    pub const FAMILY: u16 = 1;
    pub const SIZE: u16 = 1 << 1;
    pub const WEIGHT: u16 = 1 << 2;
    pub const ITALIC: u16 = 1 << 3;
    pub const COLOR: u16 = 1 << 4;
    pub const LINE_HEIGHT: u16 = 1 << 5;
    pub const ALIGN: u16 = 1 << 6;
    pub const LETTER_SPACING: u16 = 1 << 7;
    pub const VERTICAL_ALIGN: u16 = 1 << 8;

    fn bit(name: &str) -> u16 {
        match name {
            "font" | "font-family" => Self::FAMILY,
            "size" | "font-size" => Self::SIZE,
            "weight" | "font-weight" => Self::WEIGHT,
            "font-style" | "italic" => Self::ITALIC,
            "color" => Self::COLOR,
            "line-height" => Self::LINE_HEIGHT,
            "text-align" | "align" => Self::ALIGN,
            "letter-spacing" => Self::LETTER_SPACING,
            "vertical-align" | "valign" => Self::VERTICAL_ALIGN,
            _ => 0,
        }
    }

    /// Note a declared property name.
    pub fn record(&mut self, name: &str) {
        self.0 |= Self::bit(name);
    }

    /// Whether any of the given property bits was declared.
    pub fn has(self, bits: u16) -> bool {
        self.0 & bits != 0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackgroundImage {
    pub src: String,
    pub fit: ImageFit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<Gradient>,
}

/// Keep the existing centered crop unless a slide author chooses another focal point.
pub const DEFAULT_BACKGROUND_POSITION: [Length; 2] = [Length::Percent(50.0); 2];

fn default_background_position() -> [Length; 2] {
    DEFAULT_BACKGROUND_POSITION
}

fn is_default_background_position(position: &[Length; 2]) -> bool {
    *position == DEFAULT_BACKGROUND_POSITION
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Solid(Color),
    Gradient(Gradient),
}

/// One explicit or implicit grid track.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridTrack {
    /// A flexible track with this weight (`1fr`).
    Fr(f32),
    /// A fixed track in points.
    Pt(f32),
    /// A track that is this percentage of the grid's width.
    Percent(f32),
    MinContent,
    MaxContent,
    MinMax(GridBreadth, GridBreadth),
}

/// A list of tracks repeated at the given position among the axis's fixed-count tracks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridAutoRepeat {
    pub index: usize,
    pub collapse_empty: bool,
    pub tracks: Vec<GridTrack>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridBreadth {
    Auto,
    MinContent,
    MaxContent,
    Pt(f32),
    Percent(f32),
    Fr(f32),
}

/// An intrinsic sizing value on a min/max width or height declaration.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IntrinsicSize {
    MinContent,
    MaxContent,
    FitContent(Length),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PictureEllipseClip {
    pub radii: [Length; 2],
    pub circle: bool,
    pub center: [Length; 2],
    pub center_from_end: [bool; 2],
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridLine {
    #[default]
    Auto,
    Line(i16),
    Span(u16),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GridFlow {
    #[default]
    Row,
    Column,
    RowDense,
    ColumnDense,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridArea {
    pub name: String,
    pub row: [GridLine; 2],
    pub column: [GridLine; 2],
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GridAreas {
    pub rows: usize,
    pub columns: usize,
    pub areas: Vec<GridArea>,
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
    RowReverse,
    ColumnReverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Static,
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

    /// Returns a border that can be emitted natively on the shape outline (`<a:ln>`),
    /// either because all 4 sides match or because 3 sides match and the 4th is a
    /// solid accent edge at least as wide as the base border.
    pub fn shared_base_border(&self) -> Option<BorderSide> {
        if self.is_uniform() {
            return self.top;
        }
        let sides = [self.top, self.right, self.bottom, self.left];
        for i in 0..4 {
            let Some(accent) = sides[i] else {
                continue;
            };
            let others = [sides[(i + 1) % 4], sides[(i + 2) % 4], sides[(i + 3) % 4]];
            if let Some(base) = others[0]
                && others[1] == Some(base)
                && others[2] == Some(base)
                && accent.style == BorderStyle::Solid
                && accent.width >= base.width
            {
                return Some(base);
            }
        }
        None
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
pub enum CaptionSide {
    #[default]
    Top,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListStyleType {
    None,
    Disc,
    Dash,
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDecoration {
    #[default]
    None,
    Underline,
    LineThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransformOp {
    Translate(Length, Length),
    Scale(f32, f32),
    Rotate(f32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectFit {
    Fill,
    Contain,
    Cover,
    None,
    ScaleDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WhiteSpace {
    Normal,
    NoWrap,
    Pre,
    PreWrap,
    PreLine,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOverflow {
    #[default]
    Clip,
    Ellipsis,
}

impl WhiteSpace {
    pub fn wraps(self) -> bool {
        !matches!(self, Self::NoWrap | Self::Pre)
    }

    pub fn preserves_breaks(self) -> bool {
        matches!(self, Self::Pre | Self::PreWrap | Self::PreLine)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComputedStyle {
    // Layout
    pub display: Display,
    #[serde(default)]
    pub explicit_block: bool,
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
    /// `grid-template-columns: subgrid`; expanded against the parent grid by layout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grid_template_columns_subgrid: bool,
    /// `grid-template-rows: subgrid`; expanded against the parent grid by layout.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub grid_template_rows_subgrid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_template_columns_repeat: Option<GridAutoRepeat>,

    #[serde(default)]
    pub flex_wrap_reverse: bool,
    #[serde(default)]
    pub flex_basis: Option<Length>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flex_basis_content: bool,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub aspect_ratio: Option<f32>,
    #[serde(default)]
    pub content_box: bool,
    #[serde(default)]
    pub align_content: Option<Justify>,
    #[serde(default)]
    pub justify_items: Option<Align>,
    #[serde(default)]
    pub justify_self: Option<Align>,
    #[serde(default)]
    pub grid_template_rows: Option<Vec<GridTrack>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid_template_rows_repeat: Option<GridAutoRepeat>,
    #[serde(default)]
    pub grid_auto_rows: Vec<GridTrack>,
    #[serde(default)]
    pub grid_auto_columns: Vec<GridTrack>,
    #[serde(default)]
    pub grid_flow: GridFlow,
    #[serde(default)]
    pub grid_row: Option<[GridLine; 2]>,
    #[serde(default)]
    pub grid_column: Option<[GridLine; 2]>,
    #[serde(default)]
    pub grid_areas: GridAreas,
    #[serde(default)]
    pub grid_area: Option<String>,
    #[serde(default)]
    pub padding_lengths: [Option<Length>; 4],
    #[serde(default)]
    pub margin_lengths: [Option<Length>; 4],
    #[serde(default)]
    pub row_gap_percent: bool,
    #[serde(default)]
    pub column_gap_percent: bool,

    // Box model
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_math: Option<Box<crate::LayoutMath>>,
    pub width: Length,
    /// This node can answer the supported `@container` inline-size queries.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub container_inline_size: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub container_block_size: bool,
    /// Names assigned by `container-name`; container properties are not inherited.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub container_names: Vec<String>,
    /// Content inline size used to evaluate descendant queries in this pass.
    #[serde(skip)]
    pub container_query_inline_size: Option<f32>,
    #[serde(skip)]
    pub container_query_block_size: Option<f32>,
    #[serde(skip)]
    pub container_query_key: Option<(usize, Vec<usize>)>,
    #[serde(skip)]
    pub container_measured_inline_size: Option<f32>,
    #[serde(skip)]
    pub container_measured_block_size: Option<f32>,
    pub height: Length,
    pub min_width: Option<Length>,
    pub max_width: Option<Length>,
    pub min_height: Option<Length>,
    pub max_height: Option<Length>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_width_intrinsic: Option<IntrinsicSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_width_intrinsic: Option<IntrinsicSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_height_intrinsic: Option<IntrinsicSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_height_intrinsic: Option<IntrinsicSize>,
    pub padding: Spacing,
    pub margin: Spacing,
    pub position: Position,
    #[serde(default)]
    pub position_declared: bool,
    #[serde(default)]
    pub z_index_declared: bool,
    pub top: Option<Length>,
    pub right: Option<Length>,
    pub bottom: Option<Length>,
    pub left: Option<Length>,
    pub z_index: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generated_content: Option<String>,
    #[serde(skip)]
    pub counter_reset: Vec<(String, i32)>,
    #[serde(skip)]
    pub counter_increment: Vec<(String, i32)>,

    // Visual
    pub background: Option<Background>,
    #[serde(default)]
    pub background_image: Option<BackgroundImage>,
    #[serde(
        default = "default_background_position",
        skip_serializing_if = "is_default_background_position"
    )]
    pub background_position: [Length; 2],
    pub border_width: f32,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub border_authored: bool,
    pub border_color: Option<Color>,
    #[serde(default)]
    pub border_style: BorderStyle,
    #[serde(default)]
    pub border_sides: BorderSides,
    pub border_radius: f32,
    #[serde(default)]
    pub corner_radii: [Option<[Length; 2]>; 4],
    pub box_shadow: Option<Shadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture_drop_shadow: Option<Shadow>,
    #[serde(skip)]
    pub filter_shadow: Option<(Shadow, bool)>,
    #[serde(default)]
    pub inner_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub transforms: Vec<TransformOp>,
    #[serde(default)]
    pub transform_origin: Option<[Length; 2]>,
    #[serde(default)]
    pub flip_v: bool,
    #[serde(default)]
    pub object_fit: Option<ObjectFit>,
    #[serde(default)]
    pub object_position: Option<[Length; 2]>,
    #[serde(default)]
    pub object_position_from_end: [bool; 2],
    #[serde(default)]
    pub clip_inset: Option<[Length; 4]>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clip_polygon: Vec<[Length; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip_ellipse: Option<PictureEllipseClip>,
    /// Optional CSS-triggered SmartArt conversion (e.g. `smartart: chevron;`).
    pub smartart: Option<String>,
    /// Optional CSS SmartArt QuickStyle (e.g. `smartart-style: gradient;`).
    pub smartart_style: Option<String>,
    /// Optional CSS SmartArt ColorScheme (e.g. `smartart-colors: monochrome;`).
    pub smartart_colors: Option<String>,

    /// Text properties declared on this node itself. Not inherited.
    #[serde(default)]
    pub authored_text: AuthoredText,

    /// Font sizes of nested list levels 2–9, from the template placeholder a list is bound to.
    /// Empty when the list has none or sets its own size. Not inherited.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub list_level_font_sizes: Vec<f32>,

    // Typography (inherited)
    pub color: Color,
    pub font_family: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_fallbacks: Vec<presentlib_ir::FontChoice>,
    /// The theme font `font_family` refers to, when it came from the template's heading or
    /// body font; written as `+mj-*` / `+mn-*` so it follows the theme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_theme: Option<presentlib_ir::ThemeFont>,
    pub font_size: f32,
    pub font_weight: Weight,
    pub italic: bool,
    pub line_height: f32,
    #[serde(default)]
    pub line_height_pt: Option<f32>,
    #[serde(default)]
    pub white_space: Option<WhiteSpace>,
    /// CSS `text-wrap: balance`, applied during fixed layout to supported short headings.
    #[serde(default)]
    pub text_wrap_balance: bool,
    #[serde(default)]
    pub text_overflow: TextOverflow,
    #[serde(default)]
    pub line_clamp: Option<usize>,
    pub text_align: HAlign,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_align_start: Option<bool>,
    /// CSS `text-indent`, retained until the text box width is known.
    /// `None` leaves legacy first-line and hanging-indent attributes in force.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_indent: Option<Length>,
    pub vertical_align: VAlign,
    #[serde(default)]
    pub letter_spacing: f32,
    #[serde(default)]
    pub text_transform: TextTransform,
    #[serde(default)]
    pub text_decoration: TextDecoration,
    /// The selected editable DrawingML preset text warp, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_warp: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub text_warp_adjustments: Vec<(String, i64)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "is_default_dir")]
    pub dir: TextDir,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub list_style_type: Option<ListStyleType>,
    #[serde(default, skip_serializing_if = "is_default_caption_side")]
    pub caption_side: CaptionSide,
    /// An explicit animation sequence from CSS or HTML. An empty list suppresses legacy effects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animations: Option<Vec<presentlib_ir::animation::AnimationStep>>,
    #[serde(
        default,
        skip_serializing_if = "presentlib_ir::audio::SlideAudio::is_default"
    )]
    pub slide_audio: presentlib_ir::audio::SlideAudio,
    #[serde(skip)]
    pub audio_sources: Option<Box<AudioSources>>,
}

fn is_default_dir(dir: &TextDir) -> bool {
    *dir == TextDir::Ltr
}

fn is_default_caption_side(side: &CaptionSide) -> bool {
    *side == CaptionSide::Top
}

impl ComputedStyle {
    pub fn line_height_at(&self, font_size: f32) -> f32 {
        self.line_height_pt.map_or_else(
            || {
                font_size
                    * self
                        .line_height
                        .max(presentlib_ir::line_spacing::MIN_LINE_HEIGHT)
            },
            |points| points.max(1.0),
        )
    }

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
                font_fallbacks: Vec::new(),
                font_theme: body.and_then(|b| theme.font_link(b.font_role?, &b.font_family)),
                font_size: body.map(|b| b.font_size).unwrap_or(14.0),
                font_weight: body.map(|b| b.weight).unwrap_or(Weight::Regular),
                italic: false,
                line_height: body.map(|b| b.line_height).unwrap_or(1.35),
                line_height_pt: None,
                white_space: None,
                text_wrap_balance: false,
                text_align: HAlign::Left,
                vertical_align: VAlign::Top,
                letter_spacing: 0.0,
                text_transform: TextTransform::None,
                text_decoration: TextDecoration::None,
                text_warp: None,
            },
            InheritedTraits {
                lang: None,
                dir: TextDir::Ltr,
                accent_color: None,
                list_style_type: None,
                caption_side: CaptionSide::Top,
            },
        )
    }

    pub(crate) fn inherit_from(parent: &Self) -> Self {
        let mut style = Self::with_initial_non_typography(
            Display::Block,
            Typography {
                color: parent.color,
                font_family: parent.font_family.clone(),
                font_fallbacks: parent.font_fallbacks.clone(),
                font_theme: parent.font_theme,
                font_size: parent.font_size,
                font_weight: parent.font_weight,
                italic: parent.italic,
                line_height: parent.line_height,
                line_height_pt: parent.line_height_pt,
                white_space: parent.white_space,
                text_wrap_balance: parent.text_wrap_balance,
                text_align: parent.text_align,
                vertical_align: parent.vertical_align,
                letter_spacing: parent.letter_spacing,
                text_transform: parent.text_transform,
                text_decoration: parent.text_decoration,
                text_warp: None,
            },
            InheritedTraits {
                lang: parent.lang.clone(),
                dir: parent.dir,
                accent_color: parent.accent_color,
                list_style_type: parent.list_style_type,
                caption_side: parent.caption_side,
            },
        );
        style.text_align_start = parent.text_align_start;
        style.text_indent = parent.text_indent;
        style
    }

    pub(crate) fn resolve_logical_alignment(&mut self) {
        if let Some(start) = self.text_align_start {
            self.text_align = if start == (self.dir == TextDir::Ltr) {
                HAlign::Left
            } else {
                HAlign::Right
            };
        }
    }

    /// Initial values for every non-inherited property, combined with the given
    /// display mode and typography.
    // Keep the exhaustive initial-value mapping beside the computed-style fields.
    #[allow(clippy::too_many_lines)]
    fn with_initial_non_typography(
        display: Display,
        typography: Typography,
        traits: InheritedTraits,
    ) -> Self {
        Self {
            authored_text: AuthoredText::default(),
            list_level_font_sizes: Vec::new(),
            display,
            explicit_block: false,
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
            grid_template_columns_subgrid: false,
            grid_template_rows_subgrid: false,
            grid_template_columns_repeat: None,
            flex_wrap_reverse: Default::default(),
            flex_basis: Default::default(),
            flex_basis_content: false,
            order: Default::default(),
            aspect_ratio: Default::default(),
            content_box: Default::default(),
            align_content: Default::default(),
            justify_items: Default::default(),
            justify_self: Default::default(),
            grid_template_rows: Default::default(),
            grid_template_rows_repeat: None,
            grid_auto_rows: Default::default(),
            grid_auto_columns: Default::default(),
            grid_flow: Default::default(),
            grid_row: Default::default(),
            grid_column: Default::default(),
            grid_areas: Default::default(),
            grid_area: Default::default(),
            padding_lengths: Default::default(),
            margin_lengths: Default::default(),
            row_gap_percent: Default::default(),
            column_gap_percent: Default::default(),
            layout_math: None,
            width: Length::Auto,
            container_inline_size: false,
            container_block_size: false,
            container_names: Vec::new(),
            container_query_inline_size: None,
            container_query_block_size: None,
            container_query_key: None,
            container_measured_inline_size: None,
            container_measured_block_size: None,
            height: Length::Auto,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            min_width_intrinsic: None,
            max_width_intrinsic: None,
            min_height_intrinsic: None,
            max_height_intrinsic: None,
            padding: Spacing::ZERO,
            margin: Spacing::ZERO,
            position: Position::Relative,
            position_declared: false,
            z_index_declared: false,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            generated_content: None,
            counter_reset: Vec::new(),
            counter_increment: Vec::new(),
            background: None,
            background_image: None,
            background_position: DEFAULT_BACKGROUND_POSITION,
            border_width: 0.0,
            border_authored: false,
            border_color: None,
            border_style: BorderStyle::Solid,
            border_sides: BorderSides::default(),
            border_radius: 0.0,
            corner_radii: [None; 4],
            box_shadow: None,
            picture_drop_shadow: None,
            filter_shadow: None,
            inner_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            transforms: Vec::new(),
            transform_origin: None,
            flip_v: false,
            object_fit: None,
            object_position: None,
            object_position_from_end: [false; 2],
            clip_inset: None,
            clip_polygon: Vec::new(),
            clip_ellipse: None,
            smartart: None,
            smartart_style: None,
            smartart_colors: None,
            color: typography.color,
            font_family: typography.font_family,
            font_fallbacks: typography.font_fallbacks,
            font_theme: typography.font_theme,
            font_size: typography.font_size,
            font_weight: typography.font_weight,
            italic: typography.italic,
            line_height: typography.line_height,
            line_height_pt: typography.line_height_pt,
            white_space: typography.white_space,
            text_wrap_balance: typography.text_wrap_balance,
            text_overflow: TextOverflow::default(),
            line_clamp: None,
            text_align: typography.text_align,
            text_align_start: None,
            text_indent: None,
            vertical_align: typography.vertical_align,
            letter_spacing: typography.letter_spacing,
            text_transform: typography.text_transform,
            text_decoration: typography.text_decoration,
            text_warp: typography.text_warp,
            text_warp_adjustments: Vec::new(),
            lang: traits.lang,
            dir: traits.dir,
            accent_color: traits.accent_color,
            list_style_type: traits.list_style_type,
            caption_side: traits.caption_side,
            animations: None,
            slide_audio: Default::default(),
            audio_sources: None,
        }
    }
}

struct InheritedTraits {
    lang: Option<String>,
    dir: TextDir,
    accent_color: Option<Color>,
    list_style_type: Option<ListStyleType>,
    caption_side: CaptionSide,
}

/// The inherited typography properties of a [`ComputedStyle`].
struct Typography {
    color: Color,
    font_family: String,
    font_fallbacks: Vec<presentlib_ir::FontChoice>,
    font_theme: Option<presentlib_ir::ThemeFont>,
    font_size: f32,
    font_weight: Weight,
    italic: bool,
    line_height: f32,
    line_height_pt: Option<f32>,
    white_space: Option<WhiteSpace>,
    text_wrap_balance: bool,
    text_align: HAlign,
    vertical_align: VAlign,
    letter_spacing: f32,
    text_transform: TextTransform,
    text_decoration: TextDecoration,
    text_warp: Option<String>,
}
