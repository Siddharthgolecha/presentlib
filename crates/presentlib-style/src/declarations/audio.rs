//! Slide audio properties shared by CSS and presentational attributes.

use presentlib_ir::audio::{MusicRange, SlideAudio};

use crate::values::parse_css_url;
use crate::{AudioSource, ComputedStyle};

pub(crate) fn set_source(style: &mut ComputedStyle, name: &str, source: Option<AudioSource>) {
    if source.is_none() && style.audio_sources.is_none() {
        return;
    }
    let sources = style.audio_sources.get_or_insert_with(Default::default);
    match name {
        "transition-sound" => sources.transition = source,
        "background-audio" => sources.background = source,
        "background-audio-slides" => sources.range = source,
        "animation-sound" => sources.animation = source,
        _ => {}
    }
}

pub(crate) fn apply(
    name: &str,
    value: &str,
    audio: &mut SlideAudio,
    attribute: bool,
) -> Option<bool> {
    let value = value.trim();
    match name {
        "transition-sound" | "background-audio" => {
            let destination = if name == "transition-sound" {
                &mut audio.transition
            } else {
                &mut audio.background
            };
            if value == "none" || attribute && value.is_empty() {
                *destination = None;
            } else if let Some(path) =
                parse_css_url(value).or_else(|| attribute.then(|| value.into()))
            {
                *destination = Some(path);
            } else {
                return Some(false);
            }
        }
        "background-audio-slides" => {
            audio.range = match value {
                "end" => MusicRange::End,
                _ => match value.parse::<u32>() {
                    Ok(count) if count > 0 => MusicRange::Slides(count),
                    _ => return Some(false),
                },
            };
        }
        "background-audio-loop" => {
            audio.loop_playback = match value {
                "true" => true,
                "false" => false,
                _ => return Some(false),
            };
        }
        _ => return None,
    }
    Some(true)
}
