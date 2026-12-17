//! Recover sound assets and the automatic background media shape.

use presentlib_ir::MediaKind;
use presentlib_ir::audio::{MusicRange, SlideAudio};

use crate::animations::ParsedTimeline;
use crate::xml_util::XmlNode;

use super::pic::extract_sound;
use super::scope::{ParseContext, SlideScope};
use super::types::{ElementPayload, ParsedElement};

pub(super) fn resolve_cues(
    scope: &SlideScope<'_>,
    ctx: &mut ParseContext<'_, '_>,
    transition_sound: Option<&str>,
    timeline: &mut ParsedTimeline,
    audio: &mut SlideAudio,
) {
    let mut resolve = |rid: &str, tag: &str| {
        let asset = extract_sound(rid, scope, ctx);
        if asset.is_none() {
            scope.warn(
                ctx,
                None,
                tag,
                format!("Missing or unsupported embedded sound `{rid}`"),
            );
        }
        asset
    };
    audio.transition = transition_sound.and_then(|rid| resolve(rid, "p:snd"));
    for step in timeline.effects.values_mut().flatten() {
        step.sound = step.sound.take().and_then(|rid| resolve(&rid, "p:sndTgt"));
    }
}

pub(super) fn recover_background(
    root: &XmlNode,
    elements: &mut Vec<ParsedElement>,
    timeline: &mut ParsedTimeline,
    audio: &mut SlideAudio,
) {
    let Some(list) = root
        .child("timing")
        .and_then(|timing| timing.child("tnLst"))
        .and_then(|list| list.child("par"))
        .and_then(|par| par.child("cTn"))
        .and_then(|root| root.child("childTnLst"))
    else {
        return;
    };
    for media in list
        .children_named("audio")
        .filter_map(|audio| audio.child("cMediaNode"))
    {
        let Some(count) = media
            .attr("numSld")
            .and_then(|value| value.parse::<u32>().ok())
        else {
            continue;
        };
        if !matches!(media.attr("showWhenStopped"), Some("0" | "false")) {
            continue;
        }
        let Some(id) = media
            .child("tgtEl")
            .and_then(|node| node.child("spTgt"))
            .and_then(|target| target.attr("spid")?.parse::<u32>().ok())
        else {
            continue;
        };
        let Some(effects) = timeline.effects.get(&id) else {
            continue;
        };
        let [play] = effects.as_slice() else { continue };
        if play.effect != "media-play"
            || !matches!(
                play.trigger.as_deref(),
                Some("with-previous" | "after-previous")
            )
        {
            continue;
        }
        let Some((index, source)) = elements.iter().enumerate().find_map(|(index, element)| {
            if element.spid != Some(id) {
                return None;
            }
            match &element.payload {
                ElementPayload::Media {
                    kind: MediaKind::Audio,
                    asset_rel_path,
                    ..
                } => Some((index, asset_rel_path.clone())),
                _ => None,
            }
        }) else {
            continue;
        };
        audio.background = Some(source);
        audio.range = MusicRange::Slides(count.max(1));
        audio.loop_playback = media
            .child("cTn")
            .and_then(|timing| timing.attr("repeatCount"))
            == Some("indefinite");
        timeline.effects.remove(&id);
        elements.remove(index);
        return;
    }
}
