use presentlib_ir::SlideAdvance;

use presentlib_ir::{
    Animation, ArrowHead, ChartSpec, Color, ConnectorRouting, ImageFit, MediaKind, NoteBlock,
    Shadow, ShapeKind, SmartArtSpec, Transition,
};
use presentlib_layout::Rect;
use presentlib_style::Background;

use crate::table::ParsedTable;
use crate::text::ParsedTextBody;

#[derive(Debug, Clone)]
pub struct ElementStyle {
    pub background: Option<Background>,
    pub border_width_pt: f32,
    pub border_color: Option<Color>,
    pub border_style: &'static str,
    pub border_radius_pt: f32,
    pub corner_radii_pt: Option<Box<[(f32, f32); 4]>>,
    pub box_shadow: Option<Shadow>,
    pub inner_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub alt: Option<String>,
    pub morph_id: Option<String>,
    pub decorative: bool,
    pub connector_target: bool,
    pub animation_target: Option<u32>,
    pub animation_sequence: Vec<presentlib_ir::animation::AnimationStep>,
    pub href: Option<String>,
    pub tooltip: Option<String>,
}

impl Default for ElementStyle {
    fn default() -> Self {
        Self {
            background: None,
            border_width_pt: 0.0,
            border_color: None,
            border_style: "solid",
            border_radius_pt: 0.0,
            corner_radii_pt: None,
            box_shadow: None,
            inner_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            flip_h: false,
            flip_v: false,
            alt: None,
            morph_id: None,
            decorative: false,
            connector_target: false,
            animation_target: None,
            animation_sequence: Vec::new(),
            href: None,
            tooltip: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ParsedConnector {
    pub ends: [ConnectorEnd; 2],
    pub routing: ConnectorRouting,
    pub arrow: ArrowHead,
    pub dashed: bool,
}

#[derive(Debug, Clone)]
pub struct ConnectorEnd {
    pub position: (f32, f32),
    pub reference: Option<u32>,
    pub site: Option<u8>,
    pub anchor: Option<&'static str>,
}

#[derive(Debug, Clone)]
pub enum ElementPayload {
    Text(ParsedTextBody),
    Shape {
        kind: ShapeKind,
        text: Option<ParsedTextBody>,
    },
    Image {
        asset_rel_path: String,
        fit: ImageFit,
    },
    Media {
        kind: MediaKind,
        asset_rel_path: String,
        poster_rel_path: Option<String>,
    },
    Divider {
        vertical: bool,
        thickness_pt: f32,
    },
    Connector(ParsedConnector),
    Table(ParsedTable),
    Chart(ChartSpec),
    SmartArt(SmartArtSpec),
    Group {
        children: Vec<ParsedElement>,
    },
}

#[derive(Debug, Clone)]
pub struct ParsedElement {
    pub spid: Option<u32>,
    pub name: Option<String>,
    pub rect: Rect,
    pub style: ElementStyle,
    pub animate: Option<Animation>,
    pub payload: ElementPayload,
}

#[derive(Debug, Clone)]
pub struct ParsedSlide {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub background: Option<Background>,
    pub transition: Option<Transition>,
    pub advance: SlideAdvance,
    pub audio: presentlib_ir::audio::SlideAudio,
    pub elements: Vec<ParsedElement>,
}
