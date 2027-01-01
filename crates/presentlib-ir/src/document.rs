use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use crate::chart::ChartSpec;
use crate::css::{Declaration, Stylesheet};
use crate::smartart::SmartArtSpec;
use crate::template::TemplatePackage;
use crate::transition::{SlideAdvance, Transition};
use crate::units::Length;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SourceSpan {
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    Advisory,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
    /// The slide the diagnostic belongs to, numbered from 1 as users count slides.
    pub slide: Option<usize>,
    pub node_id: Option<String>,
    pub span: Option<SourceSpan>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlideSize {
    pub width_pt: f32,
    pub height_pt: f32,
}

impl SlideSize {
    pub const WIDESCREEN_16_9: Self = Self {
        width_pt: 960.0,
        height_pt: 540.0,
    };
    pub const STANDARD_4_3: Self = Self {
        width_pt: 720.0,
        height_pt: 540.0,
    };

    pub fn parse(raw: &str) -> Self {
        Self::try_parse(raw).unwrap_or_default()
    }

    pub fn try_parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "4:3" => Some(Self::STANDARD_4_3),
            "16:9" | "" => Some(Self::WIDESCREEN_16_9),
            other => {
                if let Some((w, h)) = other.split_once('x')
                    && let (Ok(w), Ok(h)) = (w.trim().parse::<f32>(), h.trim().parse::<f32>())
                    && w.is_finite()
                    && h.is_finite()
                    && w > 0.0
                    && h > 0.0
                    && w <= 5000.0
                    && h <= 5000.0
                {
                    return Some(Self {
                        width_pt: w,
                        height_pt: h,
                    });
                }
                None
            }
        }
    }
}

impl Default for SlideSize {
    fn default() -> Self {
        Self::WIDESCREEN_16_9
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HAlign {
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VAlign {
    Top,
    Middle,
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rect,
    Rounded,
    Stadium,
    Cylinder,
    Ellipse,
    Circle,
    Chevron,
    Pentagon,
    Arrow,
    Triangle,
    Diamond,
    Hexagon,
    Octagon,
    Trapezoid,
    Parallelogram,
    Star,
    Plus,
    LeftArrow,
    UpArrow,
    DownArrow,
    Line,
    BraceLeft,
    BraceRight,
    BraceUp,
    BraceDown,
}

impl ShapeKind {
    /// Canonical name used in presentlib HTML (`<pl-shape kind="...">`).
    pub fn html_name(self) -> &'static str {
        match self {
            Self::Rect => "rect",
            Self::Rounded => "rounded",
            Self::Stadium => "stadium",
            Self::Cylinder => "cylinder",
            Self::Ellipse => "ellipse",
            Self::Circle => "circle",
            Self::Chevron => "chevron",
            Self::Pentagon => "pentagon",
            Self::Arrow => "arrow",
            Self::Triangle => "triangle",
            Self::Diamond => "diamond",
            Self::Hexagon => "hexagon",
            Self::Octagon => "octagon",
            Self::Trapezoid => "trapezoid",
            Self::Parallelogram => "parallelogram",
            Self::Star => "star",
            Self::Plus => "plus",
            Self::LeftArrow => "left-arrow",
            Self::UpArrow => "up-arrow",
            Self::DownArrow => "down-arrow",
            Self::Line => "line",
            Self::BraceLeft => "brace-left",
            Self::BraceRight => "brace-right",
            Self::BraceUp => "brace-up",
            Self::BraceDown => "brace-down",
        }
    }

    /// Parse an HTML shape name (case-insensitive, accepts `left-brace` style aliases).
    /// Unknown names fall back to [`ShapeKind::Rect`].
    pub fn from_html_name(name: &str) -> Self {
        Self::parse_html_name(name).unwrap_or(Self::Rect)
    }

    pub fn parse_html_name(name: &str) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "rect" => Self::Rect,
            "rounded" => Self::Rounded,
            "stadium" => Self::Stadium,
            "cylinder" | "can" => Self::Cylinder,
            "ellipse" => Self::Ellipse,
            "circle" => Self::Circle,
            "chevron" => Self::Chevron,
            "pentagon" => Self::Pentagon,
            "arrow" => Self::Arrow,
            "triangle" => Self::Triangle,
            "diamond" => Self::Diamond,
            "hexagon" => Self::Hexagon,
            "octagon" => Self::Octagon,
            "trapezoid" => Self::Trapezoid,
            "parallelogram" => Self::Parallelogram,
            "star" => Self::Star,
            "plus" => Self::Plus,
            "left-arrow" => Self::LeftArrow,
            "up-arrow" => Self::UpArrow,
            "down-arrow" => Self::DownArrow,
            "line" => Self::Line,
            "brace-left" | "left-brace" => Self::BraceLeft,
            "brace-right" | "right-brace" => Self::BraceRight,
            "brace-up" | "up-brace" => Self::BraceUp,
            "brace-down" | "down-brace" => Self::BraceDown,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectorRouting {
    #[default]
    Straight,
    Elbow,
    Curved,
}

/// An explicit multi-point connector path in points, first point to last point.
///
/// `label_at` fixes the centre of the connector label when set.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ConnectorRoute {
    pub points: Vec<(f32, f32)>,
    #[serde(default)]
    pub label_at: Option<(f32, f32)>,
}

impl ConnectorRoute {
    /// Find a label position on the path. A single elbow centres it on its horizontal leg.
    pub fn label_position(&self) -> Option<(f32, f32)> {
        if let Some(label_at) = self.label_at {
            return Some(label_at);
        }
        if let [(ax, ay), (bx, by), (cx, cy)] = self.points.as_slice() {
            if ay == by && bx == cx && ax != bx && by != cy {
                return Some(((ax + bx) * 0.5, *ay));
            }
            if ax == bx && by == cy && ay != by && bx != cx {
                return Some(((bx + cx) * 0.5, *by));
            }
        }
        let segment_length = |segment: &[(f32, f32)]| {
            (segment[1].0 - segment[0].0).hypot(segment[1].1 - segment[0].1)
        };
        let mut remaining = self.points.windows(2).map(segment_length).sum::<f32>() * 0.5;
        for segment in self.points.windows(2) {
            let length = segment_length(segment);
            if length > 0.0 && remaining <= length {
                let ratio = remaining / length;
                let [(x1, y1), (x2, y2)] = [segment[0], segment[1]];
                return Some((x1 + (x2 - x1) * ratio, y1 + (y2 - y1) * ratio));
            }
            remaining -= length;
        }
        self.points.first().copied()
    }

    /// The same route shifted by `(dx, dy)`.
    pub fn translated(&self, dx: f32, dy: f32) -> Self {
        Self {
            points: self.points.iter().map(|&(x, y)| (x + dx, y + dy)).collect(),
            label_at: self.label_at.map(|(x, y)| (x + dx, y + dy)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrowHead {
    None,
    #[default]
    End,
    Start,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageFit {
    Contain,
    Cover,
    Stretch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDir {
    #[default]
    Ltr,
    Rtl,
}

impl TextDir {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ltr" => Some(Self::Ltr),
            "rtl" => Some(Self::Rtl),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrderedListType {
    #[default]
    Decimal,
    LowerAlpha,
    UpperAlpha,
    LowerRoman,
    UpperRoman,
}

impl OrderedListType {
    pub fn parse_html_type(raw: &str) -> Option<Self> {
        match raw.trim() {
            "1" => Some(Self::Decimal),
            "a" => Some(Self::LowerAlpha),
            "A" => Some(Self::UpperAlpha),
            "i" => Some(Self::LowerRoman),
            "I" => Some(Self::UpperRoman),
            _ => None,
        }
    }

    pub fn html_type(self) -> &'static str {
        match self {
            Self::Decimal => "1",
            Self::LowerAlpha => "a",
            Self::UpperAlpha => "A",
            Self::LowerRoman => "i",
            Self::UpperRoman => "I",
        }
    }

    pub fn ooxml_autonum_type(self) -> &'static str {
        match self {
            Self::Decimal => "arabicPeriod",
            Self::LowerAlpha => "alphaLcPeriod",
            Self::UpperAlpha => "alphaUcPeriod",
            Self::LowerRoman => "romanLcPeriod",
            Self::UpperRoman => "romanUcPeriod",
        }
    }

    pub fn from_ooxml_autonum(raw: &str) -> Self {
        match raw {
            "alphaLcPeriod" | "alphaLcParenR" | "alphaLcParenBoth" => Self::LowerAlpha,
            "alphaUcPeriod" | "alphaUcParenR" | "alphaUcParenBoth" => Self::UpperAlpha,
            "romanLcPeriod" | "romanLcParenR" | "romanLcParenBoth" => Self::LowerRoman,
            "romanUcPeriod" | "romanUcParenR" | "romanUcParenBoth" => Self::UpperRoman,
            _ => Self::Decimal,
        }
    }
}

fn default_list_start() -> i32 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BulletMarker {
    Bullet,
    Number,
    Dash,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextField {
    SlideNumber,
    SlideCount,
}

/// Selector metadata for HTML elements that are lowered into a native text or table object.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceElement {
    pub tag: String,
    pub attrs: HashMap<String, String>,
    pub inline_style: Vec<Declaration>,
    pub span: SourceSpan,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceBranch {
    pub index: usize,
    pub siblings: Arc<[SourceElement]>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RichSpan {
    pub text: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub soft_break: bool,
    pub bold: Option<bool>,
    pub italic: Option<bool>,
    pub underline: Option<bool>,
    #[serde(default)]
    pub strikethrough: Option<bool>,
    pub color: Option<String>,
    #[serde(default)]
    pub highlight: Option<String>,
    #[serde(default)]
    pub code: bool,
    pub href: Option<String>,
    pub superscript: bool,
    pub subscript: bool,
    /// Inline LaTeX math expression (emitted as native OMML `<m:oMath>` in PPTX).
    pub math: Option<String>,
    /// A block equation occupying its own text paragraph.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub display_math: bool,
    /// Space before a display equation's native paragraph, in points.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub math_margin_top_pt: f32,
    /// Space after a display equation's native paragraph, in points.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub math_margin_bottom_pt: f32,
    /// Dynamic slide field (`<slide-number />` or `<slide-count />`).
    pub field: Option<TextField>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_theme: Option<crate::ThemeFont>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub font_fallbacks: Vec<crate::FontChoice>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f32>,
    /// Resolved CSS line height of a styled inline box, in points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_height_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_path: Vec<SourceBranch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(default)]
    pub small: bool,
    #[serde(default)]
    pub kbd: bool,
    #[serde(default)]
    pub ins: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub abbr: Option<String>,
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

impl RichSpan {
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Default::default()
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BulletItem {
    pub spans: Vec<RichSpan>,
    pub children: Vec<BulletItem>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_marker: Option<BulletMarker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_list_type: Option<OrderedListType>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_number: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_bullet_char: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_indent_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nested_item_gap_pt: Option<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableBorder {
    All,
    Horizontal,
    None,
}

fn default_span_one() -> usize {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TableCell {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub source_path: Vec<SourceBranch>,
    pub spans: Vec<RichSpan>,
    /// Paragraph boundaries are retained for native table text bodies. `spans` remains the
    /// flattened compatibility view used by older serialized IR.
    #[serde(default)]
    pub paragraphs: Vec<Vec<RichSpan>>,
    pub header: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub row_header: bool,
    pub align: Option<HAlign>,
    #[serde(default = "default_span_one")]
    pub colspan: usize,
    #[serde(default = "default_span_one")]
    pub rowspan: usize,
    #[serde(default)]
    pub fill: Option<String>,
    #[serde(default)]
    pub text_color: Option<String>,
    #[serde(default)]
    pub border_color: Option<String>,
    #[serde(default)]
    pub border_top: Option<String>,
    #[serde(default)]
    pub border_right: Option<String>,
    #[serde(default)]
    pub border_bottom: Option<String>,
    #[serde(default)]
    pub border_left: Option<String>,
    #[serde(default)]
    pub padding: Option<[f32; 4]>,
    #[serde(default)]
    pub valign: Option<VAlign>,
    #[serde(default)]
    pub overlays: Vec<TableCellOverlay>,
    #[serde(default)]
    pub merged_h: bool,
    #[serde(default)]
    pub merged_v: bool,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            source_path: Vec::new(),
            spans: Vec::new(),
            paragraphs: Vec::new(),
            header: false,
            row_header: false,
            align: None,
            colspan: 1,
            rowspan: 1,
            fill: None,
            text_color: None,
            border_color: None,
            border_top: None,
            border_right: None,
            border_bottom: None,
            border_left: None,
            padding: None,
            valign: None,
            overlays: Vec::new(),
            merged_h: false,
            merged_v: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum TableCellOverlay {
    DataBar {
        value: f32,
        min: f32,
        max: f32,
        color: Option<String>,
        track: Option<String>,
    },
    Sparkline {
        values: Vec<f32>,
        color: Option<String>,
        width: f32,
    },
    Visual {
        node: Box<Node>,
    },
    Shape {
        shape: ShapeKind,
        color: Option<String>,
    },
}

fn default_stroke_width() -> f32 {
    2.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaKind {
    Video,
    Audio,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKind {
    Row {
        children: Vec<Node>,
    },
    Column {
        children: Vec<Node>,
    },
    Grid {
        columns: Vec<f32>,
        children: Vec<Node>,
    },
    Stack {
        children: Vec<Node>,
    },
    Box {
        children: Vec<Node>,
    },
    Text {
        /// Paragraphs, each paragraph is a list of styled spans.
        paragraphs: Vec<Vec<RichSpan>>,
        text_style: Option<String>,
        wrap: bool,
        autofit: bool,
    },
    Bullets {
        items: Vec<BulletItem>,
        marker: BulletMarker,
        indent_pt: f32,
        item_gap_pt: f32,
        #[serde(default = "default_list_start")]
        start: i32,
        #[serde(default)]
        reversed: bool,
        #[serde(default)]
        list_type: OrderedListType,
    },
    Shape {
        shape: ShapeKind,
        label: Option<Vec<Vec<RichSpan>>>,
    },
    Image {
        src: String,
        fit: ImageFit,
        #[serde(default)]
        crop: Option<[f32; 4]>,
    },
    Connector {
        from: Option<String>,
        to: Option<String>,
        from_anchor: Option<String>,
        to_anchor: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from_site: Option<u8>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to_site: Option<u8>,
        x1: Option<f32>,
        y1: Option<f32>,
        x2: Option<f32>,
        y2: Option<f32>,
        routing: ConnectorRouting,
        arrow: ArrowHead,
        dashed: bool,
        label: Option<String>,
    },
    Divider {
        vertical: bool,
        thickness_pt: f32,
    },
    Spacer,
    Math {
        latex: String,
    },
    CodeBlock {
        code: String,
        #[serde(default)]
        lang: Option<String>,
        #[serde(default)]
        line_numbers: bool,
        #[serde(default)]
        highlight_lines: Vec<usize>,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        code_theme: Option<String>,
    },
    Chart(ChartSpec),
    SmartArt(SmartArtSpec),
    Table {
        rows: Vec<Vec<TableCell>>,
        col_widths: Vec<f32>,
        borders: TableBorder,
        header_fill: Option<String>,
        zebra: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<Vec<Vec<RichSpan>>>,
        #[serde(default)]
        footer_row_count: usize,
    },
    Svg {
        raw_svg: String,
        #[serde(default)]
        view_box: Option<[f32; 4]>,
    },
    Icon {
        name: String,
        #[serde(default = "default_stroke_width")]
        stroke_width: f32,
    },
    Model3d {
        src: String,
        poster: String,
        rotation: crate::model3d::ModelRotation,
        view: Option<crate::model3d::ModelView>,
    },
    Media {
        kind: MediaKind,
        src: String,
        #[serde(default)]
        poster: Option<String>,
        #[serde(default)]
        autoplay: bool,
        #[serde(default)]
        loop_playback: bool,
        #[serde(default)]
        muted: bool,
        #[serde(
            default,
            skip_serializing_if = "crate::captions::CaptionPlacement::is_media"
        )]
        caption_placement: crate::captions::CaptionPlacement,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tracks: Vec<crate::captions::CaptionTrack>,
    },
    /// Native PowerPoint Zoom navigation. Summary zooms list section names in `targets`.
    Zoom {
        kind: ZoomKind,
        targets: Vec<String>,
        #[serde(default)]
        return_to_zoom: bool,
    },
    Diagram {
        source: String,
    },
    /// Native HTML5 `<progress value max>` rendered as grouped editable shapes.
    Progress {
        value: Option<f32>,
        max: f32,
    },
    /// Native HTML5 `<meter value min max low high optimum>` rendered as grouped editable shapes.
    Meter {
        value: f32,
        min: f32,
        max: f32,
        low: Option<f32>,
        high: Option<f32>,
        optimum: Option<f32>,
    },
    /// Native HTML5 `<input type="checkbox">` rendered as editable box + checkmark + optional label.
    Checkbox {
        checked: bool,
        label: Vec<RichSpan>,
    },
    /// Native HTML5 `<fieldset>` with optional `<legend>` frame.
    Fieldset {
        legend: Option<Vec<RichSpan>>,
        children: Vec<Node>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoomKind {
    Slide,
    Section,
    Summary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationTrigger {
    #[default]
    OnClick,
    WithPrevious,
    AfterPrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnimationKind {
    Appear,
    Fade,
    FlyIn,
    Wipe,
    Zoom,
    FloatIn,
    Split,
    FadeOut,
    FlyOut,
    BlindsIn,
    Disappear,
    Pulse,
    Grow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Animation {
    pub kind: AnimationKind,
    pub order: Option<u32>,
    pub duration_ms: u32,
    #[serde(default)]
    pub trigger: AnimationTrigger,
    #[serde(default)]
    pub direction: Option<Direction>,
    #[serde(default)]
    pub delay_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub tag: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub inline_style: Vec<Declaration>,
    /// Presentational HTML attributes (e.g., `gap="12pt"`, `flex="1"`, `width="200pt"`).
    pub attrs: HashMap<String, String>,
    /// When true, emits a native PowerPoint `<p:grpSp>` group wrapping this container's children.
    pub grouped: bool,
    /// Optional template placeholder binding (`title`, `ctrTitle`, `subTitle`, `body`, `pic`, `tbl`, `idx:N`).
    #[serde(default)]
    pub placeholder: Option<String>,
    pub animate: Option<Animation>,
    pub span: Option<SourceSpan>,
    #[serde(skip)]
    pub source_file: Option<std::path::PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<TextDir>,
    #[serde(default)]
    pub hidden: bool,
    pub kind: NodeKind,
}

impl Node {
    pub fn new(tag: impl Into<String>, kind: NodeKind) -> Self {
        Self {
            tag: tag.into(),
            id: None,
            classes: Vec::new(),
            inline_style: Vec::new(),
            attrs: HashMap::new(),
            grouped: false,
            placeholder: None,
            animate: None,
            span: None,
            source_file: None,
            href: None,
            tooltip: None,
            lang: None,
            dir: None,
            hidden: false,
            kind,
        }
    }

    /// Whether the author explicitly accepts overflow beyond the slide canvas.
    pub fn allows_offslide(&self) -> bool {
        self.attrs
            .get("allow-offslide")
            .is_some_and(|value| value.is_empty() || value.eq_ignore_ascii_case("true"))
    }

    /// A named element that can be matched as one editable PowerPoint object.
    pub fn morph_id(&self) -> Option<&str> {
        let name = self.attrs.get("morph-id")?.trim();
        let supported = self.grouped
            || matches!(
                self.kind,
                NodeKind::Text { .. }
                    | NodeKind::Bullets { .. }
                    | NodeKind::Shape { .. }
                    | NodeKind::Image { .. }
                    | NodeKind::Svg { .. }
                    | NodeKind::Icon { .. }
                    | NodeKind::Media { .. }
                    | NodeKind::Model3d { .. }
                    | NodeKind::Chart { .. }
                    | NodeKind::Math { .. }
                    | NodeKind::Connector { .. }
                    | NodeKind::CodeBlock { .. }
            );
        (supported && !name.is_empty() && !name.chars().any(char::is_control)).then_some(name)
    }

    pub fn children(&self) -> &[Node] {
        match &self.kind {
            NodeKind::Row { children }
            | NodeKind::Column { children }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children }
            | NodeKind::Box { children }
            | NodeKind::Fieldset { children, .. } => children,
            _ => &[],
        }
    }

    pub fn children_mut(&mut self) -> Option<&mut Vec<Node>> {
        match &mut self.kind {
            NodeKind::Row { children }
            | NodeKind::Column { children }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children }
            | NodeKind::Box { children }
            | NodeKind::Fieldset { children, .. } => Some(children),
            _ => None,
        }
    }

    /// Authored description for assistive technology (`alt` or `aria-label`).
    pub fn alt_text(&self) -> Option<&str> {
        self.attrs
            .get("alt")
            .or_else(|| self.attrs.get("aria-label"))
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
    }

    /// Whether this object is excluded from assistive reading order (`decorative` or `aria-hidden="true"`).
    pub fn is_decorative(&self) -> bool {
        let decorative = self.attrs.get("decorative").is_some_and(|value| {
            let value = value.trim();
            value.is_empty() || value.eq_ignore_ascii_case("true") || value == "1"
        });
        let aria_hidden = self.attrs.get("aria-hidden").is_some_and(|value| {
            let value = value.trim();
            value.eq_ignore_ascii_case("true") || value == "1"
        });
        decorative || aria_hidden
    }

    pub fn length_attr(&self, key: &str) -> Option<Length> {
        self.attrs
            .get(key)
            .and_then(|v| crate::units::parse_length(v).ok())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeckMetadata {
    /// `<deck start-slide-number="...">`: number assigned to physical slide 1.
    /// `None` means the PowerPoint default, 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_slide_number: Option<u16>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub subject: Option<String>,
    #[serde(default)]
    pub company: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub keywords: Option<String>,
}

impl DeckMetadata {
    pub fn is_empty(&self) -> bool {
        self.start_slide_number.is_none()
            && self.author.is_none()
            && self.subject.is_none()
            && self.company.is_none()
            && self.description.is_none()
            && self.keywords.is_none()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlideSection {
    pub name: String,
    pub start_slide: usize,
    pub slide_count: usize,
}

/// A named PowerPoint custom show. Slides are zero-based physical slide indexes, in show order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomShow {
    pub name: String,
    pub slides: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteBlock {
    Paragraph(Vec<RichSpan>),
    List {
        ordered: bool,
        items: Vec<Vec<RichSpan>>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlideLayoutDef {
    pub name: String,
    /// `<layout type="...">`: the PowerPoint layout type (`obj`, `twoObj`, `secHead`, ...).
    /// `None` writes `cust`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout_type: Option<String>,
    /// `<layout master="...">`: the master of the base template that `presentlib template build`
    /// adds the layout to. `None` uses the base's first master.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub master: Option<String>,
    pub root: Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    /// `<slide hidden>`: retain the slide and its physical links, but omit it from sequential
    /// slide-show navigation.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    pub name: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub transition: Option<Transition>,
    #[serde(default, skip_serializing_if = "SlideAdvance::is_default")]
    pub advance: SlideAdvance,
    #[serde(default)]
    pub layout: Option<String>,
    pub root: Node,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deck {
    pub title: Option<String>,
    pub theme: String,
    #[serde(default)]
    pub theme_explicit: bool,
    pub size: SlideSize,
    #[serde(default)]
    pub size_explicit: bool,
    #[serde(default)]
    pub template: Option<String>,
    #[serde(skip)]
    pub template_pkg: Option<Arc<TemplatePackage>>,
    /// `<deck footers="template">`: put each template layout's footer and slide-number
    /// placeholders on every slide that does not bind them itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub template_footers: bool,
    /// `<deck bind="auto">`: bind each slide's title, subtitle and content to the template
    /// layout's placeholders when the slide does not bind them itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bind_auto: bool,
    /// `<deck template-fidelity="off">`: skip the template conformance checks of `lint --strict`
    /// and `build --strict`. Decompile writes it, because a decompiled deck's template is the
    /// source file itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub no_template_fidelity: bool,
    #[serde(default)]
    pub metadata: DeckMetadata,
    #[serde(default)]
    pub sections: Vec<SlideSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub custom_shows: Vec<CustomShow>,
    /// `<deck kiosk="true">`: run the PowerPoint slide show in full-screen kiosk mode.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub kiosk_mode: bool,
    /// `<deck show-loop="true">`: restart the PowerPoint slide show after its last slide.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub show_loop: bool,
    pub stylesheets: Vec<Stylesheet>,
    #[serde(default)]
    pub layouts: Vec<SlideLayoutDef>,
    #[serde(default)]
    pub default_transition: Option<Transition>,
    #[serde(default, skip_serializing_if = "SlideAdvance::is_default")]
    pub default_advance: SlideAdvance,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<TextDir>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
    pub slides: Vec<Slide>,
}

impl PartialEq for Deck {
    fn eq(&self, other: &Self) -> bool {
        self.title == other.title
            && self.theme == other.theme
            && self.theme_explicit == other.theme_explicit
            && self.size == other.size
            && self.size_explicit == other.size_explicit
            && self.template == other.template
            && self.template_footers == other.template_footers
            && self.bind_auto == other.bind_auto
            && self.no_template_fidelity == other.no_template_fidelity
            && self.metadata == other.metadata
            && self.sections == other.sections
            && self.custom_shows == other.custom_shows
            && self.kiosk_mode == other.kiosk_mode
            && self.show_loop == other.show_loop
            && self.stylesheets == other.stylesheets
            && self.layouts == other.layouts
            && self.default_transition == other.default_transition
            && self.default_advance == other.default_advance
            && self.lang == other.lang
            && self.dir == other.dir
            && self.slides == other.slides
    }
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            title: None,
            theme: "default".to_string(),
            theme_explicit: false,
            size: SlideSize::default(),
            size_explicit: false,
            template: None,
            template_pkg: None,
            template_footers: false,
            bind_auto: false,
            no_template_fidelity: false,
            metadata: DeckMetadata::default(),
            sections: Vec::new(),
            custom_shows: Vec::new(),
            kiosk_mode: false,
            show_loop: false,
            stylesheets: Vec::new(),
            layouts: Vec::new(),
            default_transition: None,
            default_advance: SlideAdvance::default(),
            lang: None,
            dir: None,
            diagnostics: Vec::new(),
            slides: Vec::new(),
        }
    }
}
