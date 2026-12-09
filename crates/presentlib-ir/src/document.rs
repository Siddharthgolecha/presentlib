use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::chart::ChartSpec;
use crate::css::{Declaration, Stylesheet};
use crate::smartart::SmartArtSpec;
use crate::units::Length;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SourceSpan {
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticLevel {
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub level: DiagnosticLevel,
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
        match raw.trim().to_ascii_lowercase().as_str() {
            "4:3" => Self::STANDARD_4_3,
            "16:9" | "" => Self::WIDESCREEN_16_9,
            other => {
                if let Some((w, h)) = other.split_once('x')
                    && let (Ok(w), Ok(h)) = (w.trim().parse::<f32>(), h.trim().parse::<f32>())
                {
                    return Self {
                        width_pt: w,
                        height_pt: h,
                    };
                }
                Self::WIDESCREEN_16_9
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
    Ellipse,
    Circle,
    Chevron,
    Pentagon,
    Arrow,
    Triangle,
    Diamond,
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
            Self::Ellipse => "ellipse",
            Self::Circle => "circle",
            Self::Chevron => "chevron",
            Self::Pentagon => "pentagon",
            Self::Arrow => "arrow",
            Self::Triangle => "triangle",
            Self::Diamond => "diamond",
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
        match name.to_ascii_lowercase().as_str() {
            "rounded" => Self::Rounded,
            "ellipse" => Self::Ellipse,
            "circle" => Self::Circle,
            "chevron" => Self::Chevron,
            "pentagon" => Self::Pentagon,
            "arrow" => Self::Arrow,
            "triangle" => Self::Triangle,
            "diamond" => Self::Diamond,
            "line" => Self::Line,
            "brace-left" | "left-brace" => Self::BraceLeft,
            "brace-right" | "right-brace" => Self::BraceRight,
            "brace-up" | "up-brace" => Self::BraceUp,
            "brace-down" | "down-brace" => Self::BraceDown,
            _ => Self::Rect,
        }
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

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct RichSpan {
    pub text: String,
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
    /// Dynamic slide field (`<slide-number />` or `<slide-count />`).
    pub field: Option<TextField>,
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
    pub spans: Vec<RichSpan>,
    pub header: bool,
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
    pub merged_h: bool,
    #[serde(default)]
    pub merged_v: bool,
}

impl Default for TableCell {
    fn default() -> Self {
        Self {
            spans: Vec::new(),
            header: false,
            align: None,
            colspan: 1,
            rowspan: 1,
            fill: None,
            text_color: None,
            border_color: None,
            merged_h: false,
            merged_v: false,
        }
    }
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
    },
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
pub enum TransitionKind {
    Fade,
    Push,
    Wipe,
    Cut,
    Zoom,
    Morph,
    Split,
    Reveal,
    Cover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    /// Duration in milliseconds (default 500).
    pub duration_ms: u32,
    #[serde(default)]
    pub direction: Option<Direction>,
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
    pub animate: Option<Animation>,
    pub span: Option<SourceSpan>,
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
            animate: None,
            span: None,
            kind,
        }
    }

    pub fn children(&self) -> &[Node] {
        match &self.kind {
            NodeKind::Row { children }
            | NodeKind::Column { children }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children }
            | NodeKind::Box { children } => children,
            _ => &[],
        }
    }

    pub fn children_mut(&mut self) -> Option<&mut Vec<Node>> {
        match &mut self.kind {
            NodeKind::Row { children }
            | NodeKind::Column { children }
            | NodeKind::Grid { children, .. }
            | NodeKind::Stack { children }
            | NodeKind::Box { children } => Some(children),
            _ => None,
        }
    }

    pub fn length_attr(&self, key: &str) -> Option<Length> {
        self.attrs
            .get(key)
            .and_then(|v| crate::units::parse_length(v).ok())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlideLayoutDef {
    pub name: String,
    pub root: Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slide {
    pub name: Option<String>,
    pub notes: Option<String>,
    pub transition: Option<Transition>,
    #[serde(default)]
    pub layout: Option<String>,
    pub root: Node,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Deck {
    pub title: Option<String>,
    pub theme: String,
    pub size: SlideSize,
    pub stylesheets: Vec<Stylesheet>,
    #[serde(default)]
    pub layouts: Vec<SlideLayoutDef>,
    #[serde(default)]
    pub default_transition: Option<Transition>,
    pub slides: Vec<Slide>,
}

impl Default for Deck {
    fn default() -> Self {
        Self {
            title: None,
            theme: "default".to_string(),
            size: SlideSize::default(),
            stylesheets: Vec::new(),
            layouts: Vec::new(),
            default_transition: None,
            slides: Vec::new(),
        }
    }
}
