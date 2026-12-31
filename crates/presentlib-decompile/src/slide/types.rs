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
    pub(crate) freeform: Option<Box<presentlib_ir::freeform::FreeformGeometry>>,
    pub(crate) native_geometry: Option<Box<presentlib_ir::freeform::NativeGeometryMetadata>>,
    pub(crate) picture_mask: Option<presentlib_ir::picture_mask::PictureMask>,
    pub(crate) picture_crop: Option<[f32; 4]>,
    pub background: Option<Background>,
    pub(crate) background_image: Option<(String, ImageFit)>,
    pub border_width_pt: f32,
    pub border_color: Option<Color>,
    pub border_style: &'static str,
    pub border_radius_pt: f32,
    pub corner_radii_pt: Option<Box<[(f32, f32); 4]>>,
    pub(crate) preset_adjustments: [Option<u32>; 2],
    pub box_shadow: Option<Shadow>,
    pub picture_drop_shadow: Option<Shadow>,
    pub inner_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub alt: Option<String>,
    pub morph_id: Option<String>,
    pub decorative: bool,
    pub(crate) authored_absolute: bool,
    pub(crate) placeholder: Option<String>,
    pub connector_target: bool,
    pub animation_target: Option<u32>,
    pub(crate) animate_by_paragraph: bool,
    pub animation_sequence: Vec<presentlib_ir::animation::AnimationStep>,
    pub href: Option<String>,
    pub tooltip: Option<String>,
}

impl Default for ElementStyle {
    fn default() -> Self {
        Self {
            freeform: None,
            native_geometry: None,
            picture_mask: None,
            picture_crop: None,
            background: None,
            background_image: None,
            border_width_pt: 0.0,
            border_color: None,
            border_style: "solid",
            border_radius_pt: 0.0,
            corner_radii_pt: None,
            preset_adjustments: [None; 2],
            box_shadow: None,
            picture_drop_shadow: None,
            inner_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            flip_h: false,
            flip_v: false,
            alt: None,
            morph_id: None,
            decorative: false,
            authored_absolute: false,
            placeholder: None,
            connector_target: false,
            animation_target: None,
            animate_by_paragraph: false,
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
    pub arrow_attrs: Vec<(&'static str, String)>,
    pub points: Vec<(f32, f32)>,
    pub bend: Option<f32>,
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
    Model3d {
        asset_rel_path: String,
        poster_rel_path: String,
        rotation: presentlib_ir::model3d::ModelRotation,
        view: Option<presentlib_ir::model3d::ModelView>,
    },
    Media {
        kind: MediaKind,
        asset_rel_path: String,
        poster_rel_path: Option<String>,
        autoplay: bool,
        loop_playback: bool,
        muted: bool,
        caption_placement: presentlib_ir::captions::CaptionPlacement,
        tracks: Vec<presentlib_ir::captions::CaptionTrack>,
    },
    Divider {
        vertical: bool,
        thickness_pt: f32,
    },
    Connector(ParsedConnector),
    Table(ParsedTable),
    Chart(ChartSpec),
    SmartArt(SmartArtSpec),
    Zoom {
        kind: presentlib_ir::ZoomKind,
        targets: Vec<String>,
        return_to_zoom: bool,
    },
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
    pub(crate) source_layout: Option<String>,
    pub(crate) show_master_artwork: bool,
    pub(crate) has_inherited_artwork: bool,
    pub index: usize,
    pub hidden: bool,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub rich_notes: Option<Vec<NoteBlock>>,
    pub background: Option<Background>,
    pub transition: Option<Transition>,
    pub advance: SlideAdvance,
    pub audio: presentlib_ir::audio::SlideAudio,
    pub inherited_elements: Vec<ParsedElement>,
    pub elements: Vec<ParsedElement>,
    /// Every word of the slide's own text runs, read from the source XML rather than from
    /// the parsed elements, so the round-trip check sees text the parse dropped.
    pub(crate) source_words: Vec<String>,
}
