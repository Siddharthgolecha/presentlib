//! Bounded presentation artwork with text outlined in the compiler's fonts.

use std::collections::BTreeMap;

use cosmic_text::FontSystem;
use presentlib_ir::audio::AudioUse;
use presentlib_ir::captions::{CaptionKind, valid_webvtt};
use presentlib_ir::{SlideAdvance, Transition, TransitionKind};
use presentlib_layout::{LayoutDeck, LayoutSlide, Rect};
use resvg::usvg;
use serde::{Deserialize, Serialize};

use crate::SvgOptions;
use crate::renderer::{LayerRenderMode, RenderSlideInputs, render_layers};

const MAX_AUDIO_PAYLOAD_BYTES: usize = 24 * 1024 * 1024;
const MAX_ARTWORK_BYTES: usize = 8 * 1024 * 1024;
const MAX_OBJECTS: usize = 64;
const MAX_TEXT_CLUSTERS: usize = 512;
const ANIMATION_ARTWORK_LIMIT: &str = "Animated scene exceeds the playback byte limit";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSettings {
    pub effect: Option<PlaybackEffect>,
    pub advance: SlideAdvance,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_animations: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub has_audio: bool,
}

impl PlaybackSettings {
    pub fn new(transition: Option<Transition>, advance: SlideAdvance) -> Self {
        Self {
            effect: transition
                .map(Transition::resolved)
                .map(|tr| PlaybackEffect {
                    kind: tr.kind,
                    option: tr.option,
                    direction: tr.direction,
                    duration_ms: tr.duration_ms,
                }),
            advance,
            has_animations: false,
            has_audio: false,
        }
    }

    pub fn for_slide(slide: &LayoutSlide) -> Self {
        let mut settings = Self::new(slide.transition, slide.advance);
        settings.has_animations = !slide.animations.is_empty()
            || presentlib_layout::animation::target_nodes(&slide.root)
                .iter()
                .any(|(_, node)| captioned_video(node));
        let audio = &slide.root.style.slide_audio;
        settings.has_audio = audio.transition.is_some()
            || audio.background.is_some()
            || slide
                .animations
                .effects()
                .any(|effect| effect.authored.sound.is_some());
        settings
    }
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackEffect {
    pub kind: TransitionKind,
    pub option: Option<presentlib_ir::TransitionOption>,
    pub direction: Option<presentlib_ir::TransitionDirection>,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayerMode {
    Slide,
    Morph,
    Foreground,
    Animation,
    Audio,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackArtwork {
    pub svg: String,
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub objects: Vec<MotionObject>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animation: Option<AnimationArtwork>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audio: Option<AudioArtwork>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnimationArtwork {
    timeline: presentlib_layout::animation::Timeline,
    presets: BTreeMap<String, &'static presentlib_ir::animation::Preset>,
    width: f32,
    height: f32,
    paths: BTreeMap<String, String>,
    media: BTreeMap<u32, MediaArtwork>,
    morph: Vec<SceneMorphObject>,
}

#[derive(Serialize)]
struct SceneMorphObject {
    id: String,
    bounds: Rect,
    clusters: Vec<TextCluster>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MediaArtwork {
    kind: presentlib_ir::MediaKind,
    mime: &'static str,
    data: String,
    muted: bool,
    loop_playback: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    autoplay: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    tracks: Vec<TrackArtwork>,
}

#[derive(Serialize)]
struct TrackArtwork {
    kind: CaptionKind,
    label: String,
    language: Option<String>,
    default: bool,
    data: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionObject {
    pub id: String,
    pub bounds: Rect,
    pub svg: String,
    pub clusters: Vec<TextCluster>,
}

#[derive(Clone, Serialize)]
pub struct TextCluster {
    pub text: String,
    pub word: usize,
    pub bounds: Rect,
}

#[derive(Default)]
pub(crate) struct Capture {
    pub background_end: usize,
    pub objects: Vec<ObjectRange>,
    pub active: Option<ObjectRange>,
}

pub(crate) struct ObjectRange {
    pub id: String,
    pub bounds: Rect,
    pub range: std::ops::Range<usize>,
    pub clusters: Vec<TextCluster>,
}

impl Capture {
    pub fn begin(&mut self, id: Option<&str>, bounds: Rect, start: usize) -> bool {
        if let Some(id) = id
            && self.active.is_none()
            && self.objects.len() < MAX_OBJECTS
        {
            self.active = Some(ObjectRange {
                id: id.into(),
                bounds,
                range: start..start,
                clusters: Vec::new(),
            });
            return true;
        }
        false
    }

    pub fn end(&mut self, end: usize) {
        if let Some(mut object) = self.active.take() {
            object.range.end = end;
            self.objects.push(object);
        }
    }

    pub fn push_cluster(&mut self, cluster: TextCluster) {
        if let Some(object) = &mut self.active
            && object.clusters.len() < MAX_TEXT_CLUSTERS
        {
            object.clusters.push(cluster);
        }
    }
}

pub(crate) struct RenderedLayers {
    pub width: f32,
    pub height: f32,
    pub defs: String,
    pub body: String,
    pub capture: Capture,
}

impl RenderedLayers {
    pub fn svg(&self, body: &str) -> String {
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n  <defs>\n{defs}  </defs>\n{body}</svg>\n",
            w = self.width,
            h = self.height,
            defs = self.defs,
        )
    }
}

pub fn prepare_playback_slide(
    deck: &LayoutDeck,
    slide_index: usize,
    mode: LayerMode,
    fonts: &mut FontSystem,
    opts: &SvgOptions,
) -> Result<PlaybackArtwork, String> {
    let slide = deck
        .slides
        .get(slide_index)
        .ok_or("Slide is outside the presentation")?;
    if mode == LayerMode::Audio {
        return audio_artwork(slide, deck.slides.len() - slide_index, opts);
    }
    let tpl = slide
        .layout
        .as_deref()
        .and_then(|name| deck.layouts.iter().find(|layout| layout.name == name));
    let inputs = RenderSlideInputs {
        slide,
        slide_count: deck.slides.len(),
        layout_tpl: tpl,
        theme: &deck.theme,
        loaded_fonts: &[],
        opts,
        zoom: None,
    };
    if mode == LayerMode::Animation {
        return animation_artwork(&inputs, fonts);
    }
    let mut outline_options = usvg::Options {
        image_href_resolver: crate::zoom::bounded_image_resolver(),
        ..Default::default()
    };
    crate::zoom::share_fonts(fonts, outline_options.fontdb_mut());
    let aliases: Vec<_> = deck
        .loaded_fonts
        .iter()
        .map(|f| {
            (
                f.family.as_str(),
                f.weight.numeric(),
                f.italic,
                f.bytes.as_slice(),
            )
        })
        .collect();
    install_font_aliases(&mut outline_options, aliases);
    let mut remaining = MAX_ARTWORK_BYTES;
    let mut standalone = |svg: &str| -> Result<String, String> {
        if svg.len() > MAX_ARTWORK_BYTES {
            return Err("Slide artwork exceeds the playback byte limit".into());
        }
        let tree =
            usvg::Tree::from_str(svg, &outline_options).map_err(|error| error.to_string())?;
        let artwork = tree.to_string(&usvg::WriteOptions::default());
        remaining = remaining
            .checked_sub(artwork.len())
            .ok_or("Prepared artwork exceeds the playback byte limit")?;
        Ok(artwork)
    };
    if slide.root.node.attrs.contains_key("pptx") {
        let svg = standalone(&crate::renderer::render_slide(&inputs, fonts))?;
        return Ok(PlaybackArtwork {
            svg,
            background: None,
            foreground: None,
            objects: Vec::new(),
            animation: None,
            audio: None,
        });
    }
    let render_mode = if mode == LayerMode::Morph {
        LayerRenderMode::Morph
    } else {
        LayerRenderMode::Slide
    };
    let layers = render_layers(&inputs, fonts, render_mode, MAX_ARTWORK_BYTES);
    if layers.defs.len().saturating_add(layers.body.len()) > MAX_ARTWORK_BYTES {
        return Err("Slide artwork exceeds the playback byte limit".into());
    }
    let svg = standalone(&layers.svg(&layers.body))?;
    let mut output = PlaybackArtwork {
        svg,
        background: None,
        foreground: None,
        objects: Vec::new(),
        animation: None,
        audio: None,
    };
    if mode == LayerMode::Foreground {
        let (bg, fg) = layers.body.split_at(layers.capture.background_end);
        output.background = Some(standalone(&layers.svg(bg))?);
        output.foreground = Some(standalone(&layers.svg(fg))?);
    } else if mode == LayerMode::Morph && !layers.capture.objects.is_empty() {
        add_morph_artwork(&layers, &mut standalone, &mut output)?;
    }
    Ok(output)
}

fn animation_artwork(
    inputs: &RenderSlideInputs<'_>,
    fonts: &mut FontSystem,
) -> Result<PlaybackArtwork, String> {
    let slide = inputs.slide;
    let layers = render_layers(
        inputs,
        fonts,
        LayerRenderMode::ObjectAnimation,
        MAX_ARTWORK_BYTES,
    );
    if layers.defs.len().saturating_add(layers.body.len()) > MAX_ARTWORK_BYTES {
        return Err(ANIMATION_ARTWORK_LIMIT.into());
    }
    let svg = layers.svg(&layers.body);
    let mut remaining = MAX_ARTWORK_BYTES
        .checked_sub(svg.len())
        .ok_or(ANIMATION_ARTWORK_LIMIT)?;
    let morph = layers
        .capture
        .objects
        .into_iter()
        .map(|object| SceneMorphObject {
            id: object.id,
            bounds: object.bounds,
            clusters: object.clusters,
        })
        .collect();
    let presets: BTreeMap<_, _> = slide
        .animations
        .effects()
        .filter_map(|effect| {
            presentlib_ir::animation::preset_for(&effect.authored)
                .map(|preset| (effect.authored.preset_key(), preset))
        })
        .collect();
    let paths = presets
        .values()
        .flat_map(|preset| &preset.behaviors)
        .filter(|behavior| behavior.tag == "p:animMotion")
        .filter_map(|behavior| {
            let source = behavior.attributes.get("path")?;
            let path = presentlib_ir::animation::MotionPath::from_native(
                source,
                slide.width_pt,
                slide.height_pt,
            )?;
            Some((source.clone(), path.svg_points()))
        })
        .collect();
    let mut media = BTreeMap::new();
    let mut timeline = slide.animations.clone();
    for (key, node) in presentlib_layout::animation::target_nodes(&slide.root) {
        if (timeline.targets.contains_key(&key) || captioned_video(node))
            && let Some(asset) = media_source(node, inputs.opts)
        {
            timeline.targets.entry(key).or_insert(node.rect);
            let encoded_bytes = asset.bytes.len().div_ceil(3) * 4
                + asset
                    .tracks
                    .iter()
                    .map(|track| track.data.len())
                    .sum::<usize>();
            remaining = remaining
                .checked_sub(encoded_bytes)
                .ok_or(ANIMATION_ARTWORK_LIMIT)?;
            media.insert(
                key,
                MediaArtwork {
                    kind: asset.kind,
                    mime: asset.mime,
                    data: presentlib_ir::text::base64_encode(&asset.bytes),
                    muted: asset.muted,
                    loop_playback: asset.loop_playback,
                    autoplay: asset.autoplay,
                    tracks: asset.tracks,
                },
            );
        }
    }
    let animation = AnimationArtwork {
        timeline,
        presets,
        width: slide.width_pt,
        height: slide.height_pt,
        paths,
        media,
        morph,
    };
    serde_json::to_writer(ArtworkBudget(MAX_ARTWORK_BYTES - svg.len()), &animation)
        .map_err(|error| error.to_string())?;
    Ok(PlaybackArtwork {
        svg,
        background: None,
        foreground: None,
        objects: Vec::new(),
        animation: Some(animation),
        audio: None,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioArtwork {
    transition: Option<String>,
    background: Option<BackgroundAudio>,
    assets: BTreeMap<String, AudioSource>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BackgroundAudio {
    source: String,
    slides: u32,
    loop_playback: bool,
}

#[derive(Serialize)]
struct AudioSource {
    mime: &'static str,
    data: String,
}

fn audio_artwork(
    slide: &LayoutSlide,
    remaining_slides: usize,
    opts: &SvgOptions,
) -> Result<PlaybackArtwork, String> {
    let audio = &slide.root.style.slide_audio;
    let mut sources = BTreeMap::new();
    let mut remaining = MAX_AUDIO_PAYLOAD_BYTES;
    let mut add = |source: &str, use_as: AudioUse| -> Result<(), String> {
        if sources.contains_key(source) {
            return Ok(());
        }
        let asset = use_as.read(opts.asset_source(), source)?;
        let encoded_bytes = asset.bytes.len().div_ceil(3) * 4;
        remaining = remaining
            .checked_sub(encoded_bytes + source.len())
            .ok_or("Audio assets exceed the slide playback byte limit")?;
        sources.insert(
            source.to_owned(),
            AudioSource {
                mime: asset.mime,
                data: presentlib_ir::text::base64_encode(&asset.bytes),
            },
        );
        Ok(())
    };
    for source in audio.transition.as_deref().into_iter().chain(
        slide
            .animations
            .effects()
            .filter_map(|effect| effect.authored.sound.as_deref()),
    ) {
        add(source, AudioUse::Cue)?;
    }
    let background = if let Some((source, slides)) = audio
        .background
        .as_ref()
        .zip(audio.range.count(remaining_slides))
    {
        add(source, AudioUse::Music)?;
        Some(BackgroundAudio {
            source: source.clone(),
            slides,
            loop_playback: audio.loop_playback,
        })
    } else {
        None
    };
    Ok(PlaybackArtwork {
        audio: Some(AudioArtwork {
            transition: audio.transition.clone(),
            background,
            assets: sources,
        }),
        ..PlaybackArtwork::default()
    })
}

struct ArtworkBudget(usize);

impl std::io::Write for ArtworkBudget {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0 = self
            .0
            .checked_sub(data.len())
            .ok_or_else(|| std::io::Error::other(ANIMATION_ARTWORK_LIMIT))?;
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct MediaSource {
    kind: presentlib_ir::MediaKind,
    mime: &'static str,
    bytes: Vec<u8>,
    muted: bool,
    loop_playback: bool,
    autoplay: bool,
    tracks: Vec<TrackArtwork>,
}

pub(crate) fn captioned_video(node: &presentlib_layout::LayoutNode) -> bool {
    matches!(&node.node.kind,
        presentlib_ir::NodeKind::Media { kind: presentlib_ir::MediaKind::Video, tracks, .. }
            if !tracks.is_empty() && !node.node.hidden)
}

fn media_source(node: &presentlib_layout::LayoutNode, opts: &SvgOptions) -> Option<MediaSource> {
    use presentlib_ir::{MediaKind, NodeKind};
    let NodeKind::Media {
        kind,
        src,
        muted,
        loop_playback,
        autoplay,
        tracks,
        ..
    } = &node.node.kind
    else {
        return None;
    };
    let extension = std::path::Path::new(src)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    let mime = match (kind, extension.as_str()) {
        (MediaKind::Audio, "wav") => "audio/wav",
        (MediaKind::Audio, "mp3") => "audio/mpeg",
        (MediaKind::Audio, "m4a" | "aac") => "audio/mp4",
        (MediaKind::Audio, "ogg" | "oga") => "audio/ogg",
        (MediaKind::Video, "mp4" | "m4v" | "mov") => "video/mp4",
        (MediaKind::Video, "webm") => "video/webm",
        (MediaKind::Video, "ogv") => "video/ogg",
        _ => return None,
    };
    let bytes = opts.asset_source().read(src)?;
    if !presentlib_ir::security::validate_package_part(src, &bytes) {
        return None;
    }
    let tracks: Vec<_> = tracks
        .iter()
        .filter_map(|track| {
            let data = opts.asset_source().read(&track.src)?;
            valid_webvtt(&data).then(|| TrackArtwork {
                kind: track.kind,
                label: track.label.clone(),
                language: track.language.clone(),
                default: track.default,
                data: presentlib_ir::text::base64_encode(&data),
            })
        })
        .collect();
    Some(MediaSource {
        kind: *kind,
        mime,
        bytes,
        muted: *muted,
        loop_playback: *loop_playback,
        autoplay: *autoplay && !tracks.is_empty(),
        tracks,
    })
}

fn add_morph_artwork(
    layers: &RenderedLayers,
    outline: &mut impl FnMut(&str) -> Result<String, String>,
    output: &mut PlaybackArtwork,
) -> Result<(), String> {
    let mut base = String::new();
    let mut offset = 0;
    for object in &layers.capture.objects {
        base.push_str(&layers.body[offset..object.range.start]);
        offset = object.range.end;
        let svg = outline(&layers.svg(&layers.body[object.range.clone()]))?;
        output.objects.push(MotionObject {
            id: object.id.clone(),
            bounds: object.bounds,
            svg,
            clusters: object.clusters.clone(),
        });
    }
    base.push_str(&layers.body[offset..]);
    output.background = Some(outline(&layers.svg(&base))?);
    Ok(())
}

fn install_font_aliases<'a>(
    opts: &mut usvg::Options<'a>,
    aliases: Vec<(&'a str, u16, bool, &'a [u8])>,
) {
    if aliases.is_empty() {
        return;
    }
    let ids: Vec<_> = aliases
        .into_iter()
        .flat_map(|(alias, weight, italic, bytes)| {
            let db = opts.fontdb_mut();
            db.load_font_source(usvg::fontdb::Source::Binary(std::sync::Arc::new(
                bytes.to_vec(),
            )))
            .into_iter()
            .map(move |id| (alias, weight, italic, id))
        })
        .collect();
    let default_select = usvg::FontResolver::default_font_selector();
    opts.font_resolver.select_font = Box::new(move |font, db| {
        for family in font.families() {
            let best = ids
                .iter()
                .filter(|(alias, _, _, _)| family.to_string().eq_ignore_ascii_case(alias))
                .min_by_key(|(_, weight, italic, _)| {
                    u32::from(weight.abs_diff(font.weight()))
                        + if *italic == (font.style() != usvg::FontStyle::Normal) {
                            0
                        } else {
                            1000
                        }
                });
            if let Some((_, _, _, id)) = best {
                return Some(*id);
            }
        }
        default_select(font, db)
    });
}
