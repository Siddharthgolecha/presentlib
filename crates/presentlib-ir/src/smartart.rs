use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::css::Declaration;
use crate::document::RichSpan;
use crate::theme::Color;

/// Layout-generated text has this prefix in the OOXML data model.
pub const SMARTART_LAYOUT_TEXT_PREFIX: &str = "presentlib-layout:";

/// Supported native OOXML SmartArt layout kinds across all 8 PowerPoint categories (23 layouts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SmartArtKind {
    // 1. Process family
    Chevron,
    ArrowProcess,
    Steps,
    Timeline,
    // 2. List family
    HorizontalList,
    VerticalList,
    AccentList,
    // 3. Hierarchy family
    OrgChart,
    HorizontalHierarchy,
    // 4. Cycle family
    Cycle,
    Radial,
    // 5. Matrix family
    Matrix,
    TitledMatrix,
    // 6. Pyramid / Funnel family
    Pyramid,
    InvertedPyramid,
    Funnel,
    // 7. Relationship family
    Venn,
    Converging,
    Target,
    Equation,
    // 8. Picture family
    PictureStrips,
    CaptionedPictures,
    PictureAccent,
}

impl SmartArtKind {
    /// Parse a SmartArt kind name or friendly alias (case-insensitive).
    pub fn parse(raw: &str) -> Option<Self> {
        let norm = raw.trim().to_ascii_lowercase().replace('_', "-");
        match norm.as_str() {
            "chevron" | "chevron-process" | "basic-chevron" | "basic-chevron-process" => {
                Some(Self::Chevron)
            }
            "arrow-process" | "process" | "basic-process" | "flow" => Some(Self::ArrowProcess),
            "steps" | "stepped-process" | "step-process" => Some(Self::Steps),
            "timeline" | "basic-timeline" | "circle-timeline" => Some(Self::Timeline),

            "horizontal-list" | "h-list" | "horizontal-bullet-list" => Some(Self::HorizontalList),
            "vertical-list" | "v-list" | "list" | "vertical-box-list" => Some(Self::VerticalList),
            "accent-list" | "vertical-accent-list" | "accent" => Some(Self::AccentList),

            "org-chart" | "orgchart" | "org" | "hierarchy" | "tree" => Some(Self::OrgChart),
            "horizontal-hierarchy" | "h-hierarchy" | "horizontal-org-chart" => {
                Some(Self::HorizontalHierarchy)
            }

            "cycle" | "basic-cycle" | "ring" | "loop" => Some(Self::Cycle),
            "radial" | "radial-cycle" | "hub" | "hub-and-spoke" => Some(Self::Radial),

            "matrix" | "basic-matrix" | "quadrant" | "grid-matrix" | "2x2" => Some(Self::Matrix),
            "titled-matrix" | "axis-matrix" | "quadrant-matrix" => Some(Self::TitledMatrix),

            "pyramid" | "basic-pyramid" => Some(Self::Pyramid),
            "inverted-pyramid" | "reverse-pyramid" => Some(Self::InvertedPyramid),
            "funnel" | "basic-funnel" => Some(Self::Funnel),

            "venn" | "basic-venn" | "overlap" => Some(Self::Venn),
            "converging" | "converging-arrows" | "relationship" => Some(Self::Converging),
            "target" | "basic-target" | "concentric" | "bullseye" => Some(Self::Target),
            "equation" | "basic-equation" | "formula" => Some(Self::Equation),

            "picture-strips" | "picture-strip" | "photo-strips" => Some(Self::PictureStrips),
            "captioned-pictures" | "picture-grid" | "photo-cards" | "pictures" => {
                Some(Self::CaptionedPictures)
            }
            "picture-accent" | "picture-accent-list" | "avatar-list" => Some(Self::PictureAccent),

            _ => None,
        }
    }

    /// Canonical kebab-case HTML attribute / CSS value for this layout kind.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Chevron => "chevron",
            Self::ArrowProcess => "arrow-process",
            Self::Steps => "steps",
            Self::Timeline => "timeline",
            Self::HorizontalList => "horizontal-list",
            Self::VerticalList => "vertical-list",
            Self::AccentList => "accent-list",
            Self::OrgChart => "org-chart",
            Self::HorizontalHierarchy => "horizontal-hierarchy",
            Self::Cycle => "cycle",
            Self::Radial => "radial",
            Self::Matrix => "matrix",
            Self::TitledMatrix => "titled-matrix",
            Self::Pyramid => "pyramid",
            Self::InvertedPyramid => "inverted-pyramid",
            Self::Funnel => "funnel",
            Self::Venn => "venn",
            Self::Converging => "converging",
            Self::Target => "target",
            Self::Equation => "equation",
            Self::PictureStrips => "picture-strips",
            Self::CaptionedPictures => "captioned-pictures",
            Self::PictureAccent => "picture-accent",
        }
    }

    /// Standard Microsoft OfficeArt SmartArt `loTypeId` URI for native PowerPoint interoperability.
    pub fn ooxml_layout_uri(self) -> &'static str {
        match self {
            Self::Chevron => "urn:microsoft.com/office/officeart/2005/8/layout/chevron1",
            Self::ArrowProcess => "urn:microsoft.com/office/officeart/2005/8/layout/process1",
            Self::Steps => "urn:microsoft.com/office/officeart/2009/3/layout/StepUpProcess",
            Self::Timeline => "urn:microsoft.com/office/officeart/2005/8/layout/arrow4",
            Self::HorizontalList => "urn:microsoft.com/office/officeart/2005/8/layout/hList1",
            Self::VerticalList => "urn:microsoft.com/office/officeart/2005/8/layout/vList2",
            Self::AccentList => "urn:microsoft.com/office/officeart/2005/8/layout/vList5",
            Self::OrgChart => "urn:microsoft.com/office/officeart/2005/8/layout/orgChart1",
            Self::HorizontalHierarchy => {
                "urn:microsoft.com/office/officeart/2005/8/layout/hierarchy4"
            }
            Self::Cycle => "urn:microsoft.com/office/officeart/2005/8/layout/cycle1",
            Self::Radial => "urn:microsoft.com/office/officeart/2005/8/layout/radial1",
            Self::Matrix => "urn:microsoft.com/office/officeart/2005/8/layout/matrix1",
            Self::TitledMatrix => "urn:microsoft.com/office/officeart/2005/8/layout/matrix2",
            Self::Pyramid => "urn:microsoft.com/office/officeart/2005/8/layout/pyramid1",
            Self::InvertedPyramid => "urn:microsoft.com/office/officeart/2005/8/layout/pyramid2",
            Self::Funnel => "urn:microsoft.com/office/officeart/2005/8/layout/funnel1",
            Self::Venn => "urn:microsoft.com/office/officeart/2005/8/layout/venn1",
            Self::Converging => "urn:microsoft.com/office/officeart/2005/8/layout/arrow2",
            Self::Target => "urn:microsoft.com/office/officeart/2005/8/layout/target1",
            Self::Equation => "urn:microsoft.com/office/officeart/2005/8/layout/equation1",
            Self::PictureStrips => "urn:microsoft.com/office/officeart/2005/8/layout/pictureStrips",
            Self::CaptionedPictures => {
                "urn:microsoft.com/office/officeart/2005/8/layout/captionedPictures"
            }
            Self::PictureAccent => "urn:microsoft.com/office/officeart/2005/8/layout/pictureAccent",
        }
    }

    /// Category id (`loCatId`) used in `<dgm:prSet>`.
    pub fn ooxml_category(self) -> &'static str {
        match self {
            Self::Chevron | Self::ArrowProcess | Self::Steps | Self::Timeline => "process",
            Self::HorizontalList | Self::VerticalList | Self::AccentList => "list",
            Self::OrgChart | Self::HorizontalHierarchy => "hierarchy",
            Self::Cycle | Self::Radial => "cycle",
            Self::Matrix | Self::TitledMatrix => "matrix",
            Self::Pyramid | Self::InvertedPyramid | Self::Funnel => "pyramid",
            Self::Venn | Self::Converging | Self::Target | Self::Equation => "relationship",
            Self::PictureStrips | Self::CaptionedPictures | Self::PictureAccent => "picture",
        }
    }

    /// Map a Microsoft OfficeArt `loTypeId` URI back to a `SmartArtKind`.
    pub fn from_ooxml_uri(uri: &str) -> Option<Self> {
        let lower = uri.to_ascii_lowercase();
        URI_MATCH_RULES
            .iter()
            .find(|rule| rule.needles.iter().any(|needle| lower.contains(needle)))
            .map(|rule| rule.kind)
    }

    /// Default intrinsic height (in pt) when height is `auto`.
    pub fn default_height_pt(self) -> f32 {
        match self {
            Self::Chevron | Self::ArrowProcess | Self::Steps | Self::Equation => 145.0,
            Self::Timeline => 185.0,
            Self::HorizontalList | Self::CaptionedPictures => 200.0,
            Self::VerticalList | Self::AccentList | Self::PictureStrips | Self::PictureAccent => {
                240.0
            }
            Self::OrgChart | Self::HorizontalHierarchy => 260.0,
            Self::Cycle | Self::Radial | Self::Target => 270.0,
            Self::Matrix
            | Self::TitledMatrix
            | Self::Pyramid
            | Self::InvertedPyramid
            | Self::Funnel
            | Self::Venn
            | Self::Converging => 250.0,
        }
    }
}

/// A substring-match rule for [`SmartArtKind::from_ooxml_uri`]: the first rule (in order)
/// with any needle contained in the lower-cased URI wins, so specific rules precede generic ones.
struct UriMatchRule {
    needles: &'static [&'static str],
    kind: SmartArtKind,
}

const URI_MATCH_RULES: &[UriMatchRule] = &[
    UriMatchRule {
        needles: &["chevron"],
        kind: SmartArtKind::Chevron,
    },
    UriMatchRule {
        needles: &["arrow4", "timeline"],
        kind: SmartArtKind::Timeline,
    },
    UriMatchRule {
        needles: &["stepupprocess"],
        kind: SmartArtKind::Steps,
    },
    UriMatchRule {
        needles: &["process", "step"],
        kind: SmartArtKind::ArrowProcess,
    },
    UriMatchRule {
        needles: &["picturestrips"],
        kind: SmartArtKind::PictureStrips,
    },
    UriMatchRule {
        needles: &["captionedpictures"],
        kind: SmartArtKind::CaptionedPictures,
    },
    UriMatchRule {
        needles: &["pictureaccent", "picture"],
        kind: SmartArtKind::PictureAccent,
    },
    UriMatchRule {
        needles: &["hlist", "hprocess"],
        kind: SmartArtKind::HorizontalList,
    },
    UriMatchRule {
        needles: &["vlist5", "accent"],
        kind: SmartArtKind::AccentList,
    },
    UriMatchRule {
        needles: &["vlist", "list"],
        kind: SmartArtKind::VerticalList,
    },
    UriMatchRule {
        needles: &["hierarchy3", "hierarchy4"],
        kind: SmartArtKind::HorizontalHierarchy,
    },
    UriMatchRule {
        needles: &["orgchart", "hierarchy"],
        kind: SmartArtKind::OrgChart,
    },
    UriMatchRule {
        needles: &["radial"],
        kind: SmartArtKind::Radial,
    },
    UriMatchRule {
        needles: &["cycle"],
        kind: SmartArtKind::Cycle,
    },
    UriMatchRule {
        needles: &["matrix2"],
        kind: SmartArtKind::TitledMatrix,
    },
    UriMatchRule {
        needles: &["matrix"],
        kind: SmartArtKind::Matrix,
    },
    UriMatchRule {
        needles: &["funnel"],
        kind: SmartArtKind::Funnel,
    },
    UriMatchRule {
        needles: &["pyramid2"],
        kind: SmartArtKind::InvertedPyramid,
    },
    UriMatchRule {
        needles: &["pyramid"],
        kind: SmartArtKind::Pyramid,
    },
    UriMatchRule {
        needles: &["target"],
        kind: SmartArtKind::Target,
    },
    UriMatchRule {
        needles: &["equation"],
        kind: SmartArtKind::Equation,
    },
    UriMatchRule {
        needles: &["venn"],
        kind: SmartArtKind::Venn,
    },
    UriMatchRule {
        needles: &["arrow", "converg"],
        kind: SmartArtKind::Converging,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartArtDirection {
    #[default]
    Ltr,
    Rtl,
}

impl SmartArtDirection {
    pub fn parse(raw: &str) -> Self {
        if raw.trim().eq_ignore_ascii_case("rtl") {
            Self::Rtl
        } else {
            Self::Ltr
        }
    }
}

/// Visual QuickStyle preset matching PowerPoint's SmartArt Styles gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SmartArtQuickStyle {
    #[default]
    Flat,
    Subtle,
    Elevated,
    Outline,
    Gradient,
}

impl SmartArtQuickStyle {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "flat" | "simple" | "default" => Some(Self::Flat),
            "subtle" | "subtle-effect" | "soft" => Some(Self::Subtle),
            "elevated" | "moderate" | "moderate-effect" | "shadow" | "card" => Some(Self::Elevated),
            "outline" | "outlined" | "wireframe" => Some(Self::Outline),
            "gradient" | "polished" | "intense" => Some(Self::Gradient),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Subtle => "subtle",
            Self::Elevated => "elevated",
            Self::Outline => "outline",
            Self::Gradient => "gradient",
        }
    }

    pub fn from_ooxml_uri(uri: &str) -> Option<Self> {
        [
            Self::Flat,
            Self::Subtle,
            Self::Elevated,
            Self::Outline,
            Self::Gradient,
        ]
        .into_iter()
        .find(|preset| preset.ooxml_style_uri().eq_ignore_ascii_case(uri))
    }

    pub fn ooxml_style_uri(self) -> &'static str {
        match self {
            Self::Flat => "urn:microsoft.com/office/officeart/2005/8/quickstyle/simple1",
            Self::Subtle => "urn:microsoft.com/office/officeart/2005/8/quickstyle/simple2",
            Self::Elevated => "urn:microsoft.com/office/officeart/2005/8/quickstyle/moderate1",
            Self::Outline => "urn:microsoft.com/office/officeart/2005/8/quickstyle/simple3",
            Self::Gradient => "urn:microsoft.com/office/officeart/2005/8/quickstyle/intense1",
        }
    }
}

/// Color distribution scheme matching PowerPoint's SmartArt "Change Colors" gallery.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SmartArtColorScheme {
    #[default]
    Colorful,
    Monochrome,
    AccentGradient,
    DarkOutline,
}

impl SmartArtColorScheme {
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().replace('_', "-").as_str() {
            "colorful" | "multi" | "default" => Some(Self::Colorful),
            "monochrome" | "mono" | "tint" | "shades" => Some(Self::Monochrome),
            "accent-gradient" | "gradient" | "blend" | "ramp" => Some(Self::AccentGradient),
            "dark-outline" | "outline" | "light" => Some(Self::DarkOutline),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Colorful => "colorful",
            Self::Monochrome => "monochrome",
            Self::AccentGradient => "accent-gradient",
            Self::DarkOutline => "dark-outline",
        }
    }

    pub fn from_ooxml_uri(uri: &str) -> Option<Self> {
        [
            Self::Colorful,
            Self::Monochrome,
            Self::AccentGradient,
            Self::DarkOutline,
        ]
        .into_iter()
        .find(|preset| preset.ooxml_colors_uri().eq_ignore_ascii_case(uri))
    }

    pub fn ooxml_colors_uri(self) -> &'static str {
        match self {
            Self::Colorful => "urn:microsoft.com/office/officeart/2005/8/colors/colorful1",
            Self::Monochrome => "urn:microsoft.com/office/officeart/2005/8/colors/accent1_2",
            Self::AccentGradient => "urn:microsoft.com/office/officeart/2005/8/colors/colorful3",
            Self::DarkOutline => "urn:microsoft.com/office/officeart/2005/8/colors/accent1_4",
        }
    }
}

/// Semantic role of an item inside a SmartArt diagram (e.g. Org Chart assistant branch).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SmartArtRole {
    #[default]
    Node,
    Assistant,
}

impl SmartArtRole {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "assistant" | "asst" => Self::Assistant,
            _ => Self::Node,
        }
    }
}

/// A single semantic node inside a SmartArt diagram (supports nesting, roles, images & links).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SmartArtItem {
    /// Primary heading/label spans for this node.
    pub title: Vec<RichSpan>,
    /// Optional body paragraphs / descriptions rendered beneath the title.
    pub body: Vec<Vec<RichSpan>>,
    /// Nested child items (used by Hierarchy/OrgChart, Radial spokes, List sub-bullets, etc.).
    pub children: Vec<SmartArtItem>,
    /// Semantic role (`Node` or `Assistant` for Org Chart side-branches).
    #[serde(default)]
    pub role: SmartArtRole,
    /// Optional image path/URL (`img="..."` or child `<img src="..."/>`).
    #[serde(default)]
    pub image: Option<String>,
    /// Optional item-level hyperlink (`href="..."`).
    #[serde(default)]
    pub href: Option<String>,
    /// Optional CSS-resolved per-item visual overrides.
    pub fill: Option<Color>,
    pub text_color: Option<Color>,
    pub border_color: Option<Color>,
    pub border_width: Option<f32>,
    pub border_radius: Option<f32>,
    /// Raw CSS metadata retained from parsing until `presentlib-style` resolves them.
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub classes: Vec<String>,
    #[serde(default)]
    pub inline_style: Vec<Declaration>,
    #[serde(default)]
    pub attrs: HashMap<String, String>,
}

impl SmartArtItem {
    pub fn plain_title(&self) -> String {
        self.title.iter().map(|s| s.text.as_str()).collect()
    }

    pub fn is_empty(&self) -> bool {
        self.title.iter().all(|s| s.text.trim().is_empty())
            && self
                .body
                .iter()
                .all(|p| p.iter().all(|s| s.text.trim().is_empty()))
            && self.children.is_empty()
            && self.image.is_none()
    }
}

/// Complete declarative specification for a native OOXML SmartArt graphic.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SmartArtSpec {
    pub kind: SmartArtKind,
    pub direction: SmartArtDirection,
    #[serde(default)]
    pub quick_style: SmartArtQuickStyle,
    #[serde(default)]
    pub color_scheme: SmartArtColorScheme,
    /// Optional palette override tokens/hex values (from `colors="primary, purple, teal"`).
    pub colors: Vec<String>,
    /// Optional spacing between shapes in points.
    pub gap_pt: Option<f32>,
    /// Optional axis labels for `TitledMatrix`.
    #[serde(default)]
    pub x_axis: Option<String>,
    #[serde(default)]
    pub y_axis: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_axis_labels: Option<[String; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y_axis_labels: Option<[String; 2]>,
    /// Top-level items in the diagram.
    pub items: Vec<SmartArtItem>,
}

/// Two labels for the columns or rows of a titled matrix.
pub fn matrix_axis_labels(value: &str) -> Option<[String; 2]> {
    let (first, second) = value.split_once('|')?;
    let (first, second) = (first.trim(), second.trim());
    (!first.is_empty() && !second.is_empty() && !second.contains('|'))
        .then(|| [first.to_owned(), second.to_owned()])
}

impl Default for SmartArtSpec {
    fn default() -> Self {
        Self {
            kind: SmartArtKind::Chevron,
            direction: SmartArtDirection::Ltr,
            quick_style: SmartArtQuickStyle::Flat,
            color_scheme: SmartArtColorScheme::Colorful,
            colors: Vec::new(),
            gap_pt: None,
            x_axis: None,
            y_axis: None,
            x_axis_labels: None,
            y_axis_labels: None,
            items: Vec::new(),
        }
    }
}
