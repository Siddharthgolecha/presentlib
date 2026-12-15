//! Slide transition settings and their shared PresentationML catalog.

use serde::{Deserialize, Serialize};

pub const PRESENTATION_NS: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
pub const STRICT_PRESENTATION_NS: &str = "http://purl.oclc.org/ooxml/presentationml/main";
pub const COMPATIBILITY_NS: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
pub const OFFICE_2010_NS: &str = "http://schemas.microsoft.com/office/powerpoint/2010/main";
pub const OFFICE_2013_NS: &str = "http://schemas.microsoft.com/office/powerpoint/2012/main";
pub const MORPH_NS: &str = "http://schemas.microsoft.com/office/powerpoint/2015/09/main";

macro_rules! named_enum {
    ($name:ident, $($variant:ident => $label:literal),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $label)] $variant),+
        }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$variant),+];

            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }

            pub fn parse(value: &str) -> Option<Self> {
                let value = value.trim();
                Self::ALL.iter().copied().find(|entry| entry.name().eq_ignore_ascii_case(value))
            }
        }
    };
}

named_enum!(TransitionKind,
    Fade => "fade", Push => "push", Wipe => "wipe", Cut => "cut",
    Zoom => "zoom", Morph => "morph", Split => "split", Reveal => "reveal", Cover => "cover",
    Blinds => "blinds", Checkerboard => "checkerboard", Circle => "circle",
    Dissolve => "dissolve", Comb => "comb", Diamond => "diamond", Newsflash => "newsflash",
    Plus => "plus", Random => "random", RandomBars => "random-bars", Strips => "strips",
    Wedge => "wedge", Wheel => "wheel",
    Flash => "flash", Vortex => "vortex", Switch => "switch", Flip => "flip",
    Ripple => "ripple", Honeycomb => "honeycomb", Prism => "prism", Doors => "doors",
    Window => "window", FerrisWheel => "ferris-wheel", Gallery => "gallery",
    Conveyor => "conveyor", Pan => "pan", Glitter => "glitter", Warp => "warp",
    FlyThrough => "fly-through", Shred => "shred", RevealSmooth => "reveal-smooth",
    WheelReverse => "wheel-reverse",
    FallOver => "fall-over", Drape => "drape", Curtains => "curtains", Wind => "wind",
    Prestige => "prestige", Fracture => "fracture", Crush => "crush", PeelOff => "peel-off",
    PageCurl => "page-curl", Airplane => "airplane", Origami => "origami",
);

named_enum!(TransitionDirection,
    Left => "left", Right => "right", Up => "up", Down => "down",
    UpLeft => "up-left", UpRight => "up-right", DownLeft => "down-left", DownRight => "down-right",
    Center => "center",
);

impl TransitionDirection {
    pub fn from_author(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        match value.as_str() {
            "top" => Some(Self::Up),
            "bottom" => Some(Self::Down),
            value => Self::parse(value).or_else(|| Self::from_xml(value)),
        }
    }

    pub fn from_xml(value: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|dir| dir.xml() == value)
    }

    pub const fn xml(self) -> &'static str {
        match self {
            Self::Left => "l",
            Self::Right => "r",
            Self::Up => "u",
            Self::Down => "d",
            Self::UpLeft => "lu",
            Self::UpRight => "ru",
            Self::DownLeft => "ld",
            Self::DownRight => "rd",
            Self::Center => "center",
        }
    }
}

named_enum!(TransitionOption,
    Smooth => "smooth", ThroughBlack => "through-black", In => "in", Out => "out",
    Horizontal => "horizontal", Vertical => "vertical",
    HorizontalIn => "horizontal-in", HorizontalOut => "horizontal-out",
    VerticalIn => "vertical-in", VerticalOut => "vertical-out",
    OneSpoke => "1-spoke", TwoSpokes => "2-spokes", ThreeSpokes => "3-spokes",
    FourSpokes => "4-spokes", EightSpokes => "8-spokes",
    Objects => "objects", Words => "words", Characters => "characters",
    Diamond => "diamond", Hexagon => "hexagon",
    Inverted => "inverted", Content => "content", ContentInverted => "content-inverted",
    InBounce => "in-bounce", OutBounce => "out-bounce",
    StripsIn => "strips-in", StripsOut => "strips-out",
    RectangleIn => "rectangle-in", RectangleOut => "rectangle-out",
    Single => "single", Double => "double",
);

named_enum!(TransitionSpeed, Fast => "fast", Medium => "medium", Slow => "slow");

impl TransitionSpeed {
    pub const fn xml(self) -> &'static str {
        match self {
            Self::Medium => "med",
            _ => self.name(),
        }
    }

    /// Durations observed when PowerPoint for Mac opens legacy speed-only transitions.
    pub const fn approximate_duration_ms(self) -> u32 {
        match self {
            Self::Fast => 500,
            Self::Medium => 750,
            Self::Slow => 1000,
        }
    }

    pub const fn for_duration(duration_ms: u32) -> Self {
        match duration_ms {
            0..=625 => Self::Fast,
            876.. => Self::Slow,
            _ => Self::Medium,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    pub duration_ms: u32,
    #[serde(default)]
    pub direction: Option<TransitionDirection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<TransitionOption>,
    /// A speed-only transition imported from, or intended for, a legacy presentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<TransitionSpeed>,
}

impl Transition {
    pub fn new(kind: TransitionKind) -> Self {
        Self {
            kind,
            duration_ms: kind.spec().duration_ms,
            direction: None,
            option: None,
            speed: None,
        }
    }

    pub fn resolved(mut self) -> Self {
        if self.kind == TransitionKind::Wipe
            && self
                .direction
                .is_some_and(|direction| CORNERS.contains(&direction))
        {
            self.kind = TransitionKind::Strips;
        }
        let spec = self.kind.spec();
        self.direction = self
            .direction
            .filter(|dir| spec.directions.contains(dir))
            .or(spec.author_direction)
            .or_else(|| spec.directions.first().copied());
        self.option = self
            .option
            .filter(|option| spec.allows(*option))
            .or(spec.author_option)
            .or_else(|| spec.options.first().map(|entry| entry.0));
        if let Some(speed) = self.speed {
            self.duration_ms = speed.approximate_duration_ms();
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SlideAdvance {
    pub on_click: bool,
    pub after_ms: Option<u32>,
}

impl Default for SlideAdvance {
    fn default() -> Self {
        Self {
            on_click: true,
            after_ms: None,
        }
    }
}

impl SlideAdvance {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionNamespace {
    Standard,
    Office2010,
    Office2013,
    Morph,
}

impl TransitionNamespace {
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Standard => "p",
            Self::Office2010 => "p14",
            Self::Office2013 => "p15",
            Self::Morph => "p159",
        }
    }

    pub const fn uri(self) -> &'static str {
        match self {
            Self::Standard => PRESENTATION_NS,
            Self::Office2010 => OFFICE_2010_NS,
            Self::Office2013 => OFFICE_2013_NS,
            Self::Morph => MORPH_NS,
        }
    }
}

type Attributes = &'static [(&'static str, &'static str)];
type Options = &'static [(TransitionOption, Attributes)];

#[derive(Debug)]
pub struct TransitionSpec {
    pub namespace: TransitionNamespace,
    pub element: &'static str,
    pub duration_ms: u32,
    pub directions: &'static [TransitionDirection],
    pub options: Options,
    author_direction: Option<TransitionDirection>,
    author_option: Option<TransitionOption>,
    preset: Option<&'static str>,
}

impl TransitionSpec {
    const fn new(namespace: TransitionNamespace, element: &'static str, duration_ms: u32) -> Self {
        Self {
            namespace,
            element,
            duration_ms,
            directions: &[],
            options: &[],
            author_direction: None,
            author_option: None,
            preset: None,
        }
    }

    const fn directions(mut self, directions: &'static [TransitionDirection]) -> Self {
        self.directions = directions;
        self
    }

    const fn options(mut self, options: Options) -> Self {
        self.options = options;
        self
    }

    const fn author_direction(mut self, direction: TransitionDirection) -> Self {
        self.author_direction = Some(direction);
        self
    }

    const fn author_option(mut self, option: TransitionOption) -> Self {
        self.author_option = Some(option);
        self
    }

    const fn preset(mut self, preset: &'static str) -> Self {
        self.preset = Some(preset);
        self
    }

    pub fn allows(&self, option: TransitionOption) -> bool {
        self.options.iter().any(|entry| entry.0 == option)
    }

    pub fn xml_attributes(&self, tr: Transition) -> Vec<(&'static str, &'static str)> {
        let mut attrs = Vec::new();
        if let Some(preset) = self.preset {
            attrs.push(("prst", preset));
        }
        if let Some(direction) = tr.direction {
            if self.namespace == TransitionNamespace::Office2013 {
                if self.directions.first() != Some(&direction) {
                    attrs.push(("invX", "1"));
                }
            } else {
                attrs.push(("dir", direction.xml()));
            }
        }
        if let Some((_, options)) = self.options.iter().find(|entry| Some(entry.0) == tr.option) {
            attrs.extend_from_slice(options);
        }
        attrs
    }

    pub fn matches(&self, namespace: &str, element: &str, preset: Option<&str>) -> bool {
        let expected_ns = self.namespace.uri();
        (namespace == expected_ns
            || expected_ns == PRESENTATION_NS && namespace == STRICT_PRESENTATION_NS)
            && self.element == element
            && (self.namespace != TransitionNamespace::Office2013
                || preset == self.preset
                || self
                    .options
                    .iter()
                    .any(|entry| entry.1.contains(&("prst", preset.unwrap_or("")))))
    }

    pub fn decode<'a>(
        &self,
        attr: impl Fn(&str) -> Option<&'a str>,
    ) -> (Option<TransitionDirection>, Option<TransitionOption>) {
        let direction = if self.directions.is_empty() {
            None
        } else if self.namespace == TransitionNamespace::Office2013 {
            let mirrored = matches!(attr("invX"), Some("1" | "true"));
            self.directions.get(usize::from(mirrored)).copied()
        } else {
            attr("dir")
                .and_then(TransitionDirection::from_xml)
                .or_else(|| self.directions.first().copied())
        };
        let option = self
            .options
            .iter()
            .find(|(_, attrs)| {
                !attrs.is_empty()
                    && attrs.iter().all(|(key, value)| {
                        let actual = attr(key).or_else(|| self.default_xml_attribute(key));
                        matches_attribute(actual, value)
                    })
            })
            .or_else(|| self.options.first())
            .map(|entry| entry.0);
        (direction, option)
    }

    fn default_xml_attribute(&self, key: &str) -> Option<&'static str> {
        match (self.element, key) {
            ("wheel" | "wheelReverse", "spokes") => Some("4"),
            ("warp" | "zoom", "dir") => Some("out"),
            _ => self
                .options
                .first()?
                .1
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| *value),
        }
    }
}

fn matches_attribute(actual: Option<&str>, expected: &str) -> bool {
    actual == Some(expected)
        || matches!(
            (actual, expected),
            (Some("true"), "1") | (Some("false"), "0") | (None, "0")
        )
}

impl TransitionKind {
    pub fn from_author(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "uncover" => Some(Self::Reveal),
            "checker" => Some(Self::Checkerboard),
            "flythrough" => Some(Self::FlyThrough),
            "ferris" => Some(Self::FerrisWheel),
            value => Self::parse(value),
        }
    }

    /// PowerPoint gallery timings for new effects. Previously supported effects retain their
    /// Presentlib authoring defaults when the source omits a duration.
    pub const fn default_duration_ms(
        self,
        option: Option<TransitionOption>,
        direction: Option<TransitionDirection>,
    ) -> u32 {
        use TransitionOption as O;

        match (self, option, direction) {
            (Self::Blinds, Some(O::Horizontal), _) => 1400,
            (Self::Ripple, _, Some(D::UpLeft | D::UpRight | D::DownLeft | D::DownRight)) => 1500,
            (Self::Prism, Some(O::Content), Some(D::Left | D::Up) | None) => 2000,
            (Self::Prism, Some(O::Inverted | O::Content | O::ContentInverted), _) => 1600,
            (Self::FlyThrough, Some(O::InBounce | O::OutBounce), _) => 900,
            _ => self.spec().duration_ms,
        }
    }

    pub const fn spec(self) -> TransitionSpec {
        use TransitionNamespace::{
            Morph as P159, Office2010 as P14, Office2013 as P15, Standard as P,
        };
        use TransitionOption as O;
        use TransitionSpec as S;

        match self {
            Self::Fade => S::new(P, "fade", 500).options(BLACK),
            Self::Push => S::new(P, "push", 500).directions(SIDES),
            Self::Wipe => S::new(P, "wipe", 500).directions(ALL_DIRECTIONS),
            Self::Cut => S::new(P, "cut", 500).options(BLACK),
            Self::Zoom => S::new(P, "zoom", 500).options(IN_OUT),
            Self::Split => S::new(P, "split", 500).options(SPLIT),
            Self::Reveal => S::new(P, "pull", 500).directions(ALL_DIRECTIONS),
            Self::Cover => S::new(P, "cover", 500).directions(ALL_DIRECTIONS),
            Self::Blinds => S::new(P, "blinds", 1600)
                .options(ORIENTATION)
                .author_option(O::Vertical),
            Self::Checkerboard => S::new(P, "checker", 2500).options(ORIENTATION),
            Self::Circle => S::new(P, "circle", 800),
            Self::Dissolve => S::new(P, "dissolve", 1200),
            Self::Comb => S::new(P, "comb", 1000).options(ORIENTATION),
            Self::Diamond => S::new(P, "diamond", 800),
            Self::Newsflash => S::new(P, "newsflash", 1500),
            Self::Plus => S::new(P, "plus", 1000),
            Self::Random => S::new(P, "random", 1500),
            Self::RandomBars => S::new(P, "randomBar", 1000)
                .options(ORIENTATION)
                .author_option(O::Vertical),
            Self::Strips => S::new(P, "strips", 1000).directions(CORNERS),
            Self::Wedge => S::new(P, "wedge", 1000),
            Self::Wheel => S::new(P, "wheel", 1000).options(WHEEL),
            Self::Flash => S::new(P14, "flash", 1000),
            Self::Vortex => S::new(P14, "vortex", 4000)
                .directions(SIDES)
                .author_direction(D::Right),
            Self::Switch => S::new(P14, "switch", 1250)
                .directions(HORIZONTAL)
                .author_direction(D::Right),
            Self::Flip => S::new(P14, "flip", 1250)
                .directions(HORIZONTAL)
                .author_direction(D::Right),
            Self::Ripple => S::new(P14, "ripple", 1400).directions(RIPPLE),
            Self::Honeycomb => S::new(P14, "honeycomb", 4400),
            Self::Prism => S::new(P14, "prism", 1200).directions(SIDES).options(PRISM),
            Self::Doors => S::new(P14, "doors", 1400)
                .options(ORIENTATION)
                .author_option(O::Vertical),
            Self::Window => S::new(P14, "window", 1500)
                .options(ORIENTATION)
                .author_option(O::Vertical),
            Self::FerrisWheel => S::new(P14, "ferris", 2000).directions(HORIZONTAL),
            Self::Gallery => S::new(P14, "gallery", 1600).directions(HORIZONTAL),
            Self::Conveyor => S::new(P14, "conveyor", 1600).directions(HORIZONTAL),
            Self::Pan => S::new(P14, "pan", 1300)
                .directions(SIDES)
                .author_direction(D::Up),
            Self::Glitter => S::new(P14, "glitter", 3900)
                .directions(SIDES)
                .author_option(O::Hexagon)
                .options(&[
                    (O::Diamond, &[("pattern", "diamond")]),
                    (O::Hexagon, &[("pattern", "hexagon")]),
                ]),
            Self::Warp => S::new(P14, "warp", 900).options(IN_OUT),
            Self::FlyThrough => S::new(P14, "flythrough", 800).options(FLY),
            Self::Shred => S::new(P14, "shred", 3000).options(SHRED),
            Self::RevealSmooth => S::new(P14, "reveal", 3400)
                .directions(HORIZONTAL)
                .options(BLACK),
            Self::WheelReverse => S::new(P14, "wheelReverse", 1000).options(WHEEL),
            Self::FallOver => S::new(P15, "prstTrans", 2000)
                .preset("fallOver")
                .directions(HORIZONTAL),
            Self::Drape => S::new(P15, "prstTrans", 2000)
                .preset("drape")
                .directions(HORIZONTAL),
            Self::Curtains => S::new(P15, "prstTrans", 6000).preset("curtains"),
            Self::Wind => S::new(P15, "prstTrans", 2000)
                .preset("wind")
                .directions(REVERSE_HORIZONTAL),
            Self::Prestige => S::new(P15, "prstTrans", 2000).preset("prestige"),
            Self::Fracture => S::new(P15, "prstTrans", 2000).preset("fracture"),
            Self::Crush => S::new(P15, "prstTrans", 2000).preset("crush"),
            Self::PeelOff => S::new(P15, "prstTrans", 1250)
                .preset("peelOff")
                .directions(HORIZONTAL),
            Self::PageCurl => S::new(P15, "prstTrans", 1250)
                .directions(HORIZONTAL)
                .author_option(O::Double)
                .options(&[
                    (O::Single, &[("prst", "pageCurlSingle")]),
                    (O::Double, &[("prst", "pageCurlDouble")]),
                ]),
            Self::Airplane => S::new(P15, "prstTrans", 1250)
                .preset("airplane")
                .directions(REVERSE_HORIZONTAL),
            Self::Origami => S::new(P15, "prstTrans", 3250)
                .preset("origami")
                .directions(REVERSE_HORIZONTAL),
            Self::Morph => S::new(P159, "morph", 500).options(&[
                (O::Objects, &[("option", "byObject")]),
                (O::Words, &[("option", "byWord")]),
                (O::Characters, &[("option", "byChar")]),
            ]),
        }
    }
}

use TransitionDirection as D;
use TransitionOption as O;

const SIDES: &[D] = &[D::Left, D::Right, D::Up, D::Down];
const HORIZONTAL: &[D] = &[D::Left, D::Right];
const REVERSE_HORIZONTAL: &[D] = &[D::Right, D::Left];
const CORNERS: &[D] = &[D::UpLeft, D::UpRight, D::DownLeft, D::DownRight];
const RIPPLE: &[D] = &[D::Center, D::DownLeft, D::DownRight, D::UpLeft, D::UpRight];
const ALL_DIRECTIONS: &[D] = &[
    D::Left,
    D::Right,
    D::Up,
    D::Down,
    D::DownLeft,
    D::DownRight,
    D::UpLeft,
    D::UpRight,
];
const BLACK: Options = &[(O::Smooth, &[]), (O::ThroughBlack, &[("thruBlk", "1")])];
const IN_OUT: Options = &[(O::In, &[("dir", "in")]), (O::Out, &[("dir", "out")])];
const ORIENTATION: Options = &[
    (O::Horizontal, &[("dir", "horz")]),
    (O::Vertical, &[("dir", "vert")]),
];
const SPLIT: Options = &[
    (O::HorizontalOut, &[("orient", "horz"), ("dir", "out")]),
    (O::HorizontalIn, &[("orient", "horz"), ("dir", "in")]),
    (O::VerticalOut, &[("orient", "vert"), ("dir", "out")]),
    (O::VerticalIn, &[("orient", "vert"), ("dir", "in")]),
];
const WHEEL: Options = &[
    (O::OneSpoke, &[("spokes", "1")]),
    (O::TwoSpokes, &[("spokes", "2")]),
    (O::ThreeSpokes, &[("spokes", "3")]),
    (O::FourSpokes, &[("spokes", "4")]),
    (O::EightSpokes, &[("spokes", "8")]),
];
const PRISM: Options = &[
    (O::Smooth, &[]),
    (O::Inverted, &[("isInverted", "1"), ("isContent", "0")]),
    (O::Content, &[("isContent", "1"), ("isInverted", "0")]),
    (
        O::ContentInverted,
        &[("isContent", "1"), ("isInverted", "1")],
    ),
];
const FLY: Options = &[
    (O::In, &[("dir", "in"), ("hasBounce", "0")]),
    (O::Out, &[("dir", "out"), ("hasBounce", "0")]),
    (O::InBounce, &[("dir", "in"), ("hasBounce", "1")]),
    (O::OutBounce, &[("dir", "out"), ("hasBounce", "1")]),
];
const SHRED: Options = &[
    (O::StripsIn, &[("pattern", "strip"), ("dir", "in")]),
    (O::StripsOut, &[("pattern", "strip"), ("dir", "out")]),
    (O::RectangleIn, &[("pattern", "rectangle"), ("dir", "in")]),
    (O::RectangleOut, &[("pattern", "rectangle"), ("dir", "out")]),
];
