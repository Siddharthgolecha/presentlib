//! Native OOXML `<p:timing>` emitters for element animations and media.

use presentlib_ir::{Animation, AnimationKind, AnimationTrigger, Direction};
use presentlib_pptx_core::MediaTiming;
use presentlib_xml::El;

pub(crate) mod audio;
pub(crate) mod timeline;

/// Shortest effect duration (ms).
const MIN_EFFECT_DURATION_MS: u32 = 100;
/// Timing node ids 1 and 2 are the root and main sequence; per-shape ids start at 3.
const FIRST_SHAPE_TIMING_ID: u32 = 3;

/// `<p:cond delay="…"/>` list wrapper such as `<p:stCondLst>`.
fn cond_list(tag: &'static str, delay: &str) -> El {
    El::new(tag).child(El::new("p:cond").attr("delay", delay))
}

/// `<p:cTn id="…" …>` with the given extra attributes.
fn ctn(id: u32) -> El {
    El::new("p:cTn").attr("id", id)
}

fn target_shape(spid: u32, paragraph: Option<usize>) -> El {
    target_part(
        spid,
        paragraph.map(|index| {
            El::new("p:txEl").child(El::new("p:pRg").attr("st", index).attr("end", index))
        }),
    )
}

fn target_part(spid: u32, part: Option<El>) -> El {
    El::new("p:tgtEl").child(El::new("p:spTgt").attr("spid", spid).child_opt(part))
}

struct IdGen(u32);

impl IdGen {
    fn next(&mut self) -> u32 {
        let id = self.0;
        self.0 += 1;
        id
    }
}

fn fly_filter(dir: Option<Direction>) -> &'static str {
    match dir.unwrap_or(Direction::Down) {
        Direction::Left => "slide(fromLeft)",
        Direction::Right => "slide(fromRight)",
        Direction::Up => "slide(fromTop)",
        Direction::Down => "slide(fromBottom)",
    }
}

fn wipe_filter(dir: Option<Direction>) -> &'static str {
    match dir.unwrap_or(Direction::Left) {
        Direction::Left => "wipe(left)",
        Direction::Right => "wipe(right)",
        Direction::Up => "wipe(up)",
        Direction::Down => "wipe(down)",
    }
}

#[derive(Clone, Copy)]
enum PresetClass {
    Entrance,
    Exit,
    Emphasis,
}

impl PresetClass {
    fn as_ooxml(self) -> &'static str {
        match self {
            Self::Entrance => "entr",
            Self::Exit => "exit",
            Self::Emphasis => "emph",
        }
    }
}

enum EffectMotion {
    None,
    Filter(&'static str),
    Scale,
}

struct EffectSpec {
    preset_class: PresetClass,
    preset_id: u32,
    motion: EffectMotion,
}

fn effect_spec(anim: Animation) -> EffectSpec {
    use AnimationKind::*;
    use EffectMotion::{Filter, Scale};
    use PresetClass::{Emphasis, Entrance, Exit};

    let (preset_class, preset_id, motion) = match anim.kind {
        Appear => (Entrance, 1, EffectMotion::None),
        Fade => (Entrance, 10, Filter("fade")),
        FlyIn => (Entrance, 2, Filter(fly_filter(anim.direction))),
        Wipe => (Entrance, 22, Filter(wipe_filter(anim.direction))),
        Zoom => (Entrance, 23, Filter("zoom(in)")),
        FloatIn => (Entrance, 42, Filter("slide(fromBottom)")),
        Split => (Entrance, 16, Filter("split(in)")),
        Disappear => (Exit, 1, EffectMotion::None),
        BlindsIn => (Entrance, 3, Filter("blinds(horizontal)")),
        FlyOut => (Exit, 2, Filter(fly_filter(anim.direction))),
        FadeOut => (Exit, 10, Filter("fade")),
        Pulse => (Emphasis, 26, Filter("fade")),
        Grow => (Emphasis, 6, Scale),
    };
    EffectSpec {
        preset_class,
        preset_id,
        motion,
    }
}

fn set_visibility(spid: u32, id: u32, visible: bool, delay: &str, paragraph: Option<usize>) -> El {
    visibility_change(
        target_shape(spid, paragraph),
        id,
        visible,
        cond_list("p:stCondLst", delay),
    )
}

fn visibility_change(target: El, id: u32, visible: bool, condition: El) -> El {
    El::new("p:set")
        .child(
            El::new("p:cBhvr")
                .child(ctn(id).attr("dur", 1).attr("fill", "hold").child(condition))
                .child(target)
                .child(
                    El::new("p:attrNameLst").child(El::new("p:attrName").text("style.visibility")),
                ),
        )
        .child(
            El::new("p:to")
                .child(El::new("p:strVal").attr("val", if visible { "visible" } else { "hidden" })),
        )
}

fn build_effect_par(
    spid: u32,
    anim: Animation,
    paragraph: Option<usize>,
    is_first_in_click: bool,
    ids: &mut IdGen,
) -> El {
    let effect_id = ids.next();
    let EffectSpec {
        preset_class,
        preset_id,
        motion,
    } = effect_spec(anim);
    let dur = anim.duration_ms.max(MIN_EFFECT_DURATION_MS);
    let node_type = if is_first_in_click {
        "clickEffect"
    } else {
        match anim.trigger {
            AnimationTrigger::OnClick => "clickEffect",
            AnimationTrigger::WithPrevious => "withEffect",
            AnimationTrigger::AfterPrevious => "afterEffect",
        }
    };

    let mut children = Vec::new();
    match preset_class {
        PresetClass::Entrance => {
            children.push(set_visibility(spid, ids.next(), true, "0", paragraph));
        }
        PresetClass::Exit => {
            let hide_delay = if matches!(motion, EffectMotion::Filter(_)) {
                dur.to_string()
            } else {
                "0".to_string()
            };
            children.push(set_visibility(
                spid,
                ids.next(),
                false,
                &hide_delay,
                paragraph,
            ));
        }
        PresetClass::Emphasis => {}
    }

    match motion {
        EffectMotion::Filter(filter) => {
            let transition = if matches!(preset_class, PresetClass::Exit) {
                "out"
            } else {
                "in"
            };
            children.push(
                El::new("p:animEffect")
                    .attr("transition", transition)
                    .attr("filter", filter)
                    .child(effect_behavior(spid, paragraph, dur, ids)),
            );
        }
        EffectMotion::Scale => children.push(
            El::new("p:animScale")
                .child(effect_behavior(spid, paragraph, dur, ids))
                .child(El::new("p:by").attr("x", 120_000).attr("y", 120_000)),
        ),
        EffectMotion::None => {}
    }

    let delay_str = anim.delay_ms.to_string();
    let effect = ctn(effect_id)
        .attr("presetID", preset_id)
        .attr("presetClass", preset_class.as_ooxml())
        .attr("presetSubtype", 0)
        .attr_opt("grpId", paragraph.map(|_| spid))
        .attr("fill", "hold")
        .attr("nodeType", node_type)
        .child(cond_list("p:stCondLst", &delay_str))
        .child(El::new("p:childTnLst").children(children));
    El::new("p:par").child(effect)
}

fn effect_behavior(spid: u32, paragraph: Option<usize>, duration_ms: u32, ids: &mut IdGen) -> El {
    El::new("p:cBhvr")
        .child(ctn(ids.next()).attr("dur", duration_ms))
        .child(target_shape(spid, paragraph))
}

type Effect = (u32, Animation, Option<usize>);

fn click_group_el(group: &[Effect], ids: &mut IdGen) -> El {
    let outer_id = ids.next();
    let inner_id = ids.next();
    let effect_pars: Vec<El> = group
        .iter()
        .enumerate()
        .map(|(i, &(spid, anim, paragraph))| build_effect_par(spid, anim, paragraph, i == 0, ids))
        .collect();
    let inner = ctn(inner_id)
        .attr("fill", "hold")
        .child(cond_list("p:stCondLst", "0"))
        .child(El::new("p:childTnLst").children(effect_pars));
    let outer = ctn(outer_id)
        .attr("fill", "hold")
        .child(cond_list("p:stCondLst", "indefinite"))
        .child(El::new("p:childTnLst").child(El::new("p:par").child(inner)));
    El::new("p:par").child(outer)
}

fn navigation_cond(tag: &'static str, evt: &str) -> El {
    El::new(tag).child(
        El::new("p:cond")
            .attr("evt", evt)
            .attr("delay", "0")
            .child(El::new("p:tgtEl").child(El::new("p:sldTgt"))),
    )
}

/// Emit native OOXML `<p:timing>` sequence for `(spid, Animation)` and `<video>`/`<audio>` entries.
/// `companions` lists the extra shapes that play each target's effects with it.
pub fn timing_xml(
    animated_shapes: &[presentlib_pptx_core::AnimatedShape],
    companions: &std::collections::HashMap<u32, Vec<u32>>,
    media: &[MediaTiming],
    music: Option<audio::MusicTiming>,
) -> String {
    if animated_shapes.is_empty() && media.is_empty() && music.is_none() {
        return String::new();
    }
    let mut items: Vec<_> = animated_shapes.iter().collect();
    items.sort_by_key(|item| item.animation.order.unwrap_or(u32::MAX));
    let mut groups: Vec<Vec<Effect>> = Vec::new();
    let mut named = std::collections::HashMap::<&str, usize>::new();
    for item in items {
        let mut anim = item.animation;
        let paragraph = item.paragraphs.map(|_| 0);
        let active_group = groups.len().saturating_sub(1);
        if let Some(name) = &item.click_group {
            if let Some(&index) = named.get(name.as_str()) {
                anim.trigger = AnimationTrigger::WithPrevious;
                groups[index].push((item.id, anim, paragraph));
            } else {
                named.insert(name.as_str(), groups.len());
                groups.push(vec![(item.id, anim, paragraph)]);
            }
        } else if anim.trigger == AnimationTrigger::OnClick || groups.is_empty() {
            groups.push(vec![(item.id, anim, paragraph)]);
        } else {
            groups[active_group].push((item.id, anim, paragraph));
        }
        if let Some(shapes) = companions.get(&item.id)
            && let Some(group) = groups
                .iter_mut()
                .rev()
                .find(|group| group.iter().any(|effect| effect.0 == item.id))
        {
            let mut with = anim;
            with.trigger = AnimationTrigger::WithPrevious;
            group.extend(shapes.iter().map(|&shape| (shape, with, None)));
        }
        if let Some(count) = item.paragraphs {
            anim.trigger = AnimationTrigger::OnClick;
            for index in 1..count {
                groups.push(vec![(item.id, anim, Some(index))]);
            }
        }
    }

    let mut ids = IdGen(FIRST_SHAPE_TIMING_ID);
    let plays = media_plays(media, music, &mut ids);
    let mut clicks: Vec<El> = media_entry(plays, &mut ids).into_iter().collect();
    clicks.extend(groups.iter().map(|g| click_group_el(g, &mut ids)));

    let has_clicks = !clicks.is_empty();
    let main_seq = ctn(2)
        .attr("dur", "indefinite")
        .attr("nodeType", "mainSeq")
        .child(El::new("p:childTnLst").children(clicks));
    let seq = El::new("p:seq")
        .attr("concurrent", 1)
        .attr("nextAc", "seek")
        .child(main_seq)
        .child(navigation_cond("p:prevCondLst", "onPrev"))
        .child(navigation_cond("p:nextCondLst", "onNext"));
    let root = ctn(1)
        .attr("dur", "indefinite")
        .attr("restart", "never")
        .attr("nodeType", "tmRoot")
        .child(
            El::new("p:childTnLst")
                .child_opt(has_clicks.then_some(seq))
                .children(media_nodes(media, &mut ids))
                .child_opt(music.map(|track| track.node(&mut ids))),
        );
    let builds = animated_shapes
        .iter()
        .filter(|shape| shape.paragraphs.is_some())
        .map(|shape| {
            El::new("p:bldP")
                .attr("spid", shape.id)
                .attr("grpId", shape.id)
                .attr("build", "p")
        })
        .collect::<Vec<_>>();
    let timing = El::new("p:timing")
        .child(El::new("p:tnLst").child(El::new("p:par").child(root)))
        .child_opt((!builds.is_empty()).then(|| El::new("p:bldLst").children(builds)));
    format!("  {timing}\n")
}

fn entry_conditions() -> El {
    cond_list("p:stCondLst", "indefinite").child(
        El::new("p:cond")
            .attr("evt", "onBegin")
            .attr("delay", "0")
            .child(El::new("p:tn").attr("val", 2)),
    )
}

fn media_entry(plays: Vec<El>, ids: &mut IdGen) -> Option<El> {
    if plays.is_empty() {
        return None;
    }
    let outer = ids.next();
    let inner = ctn(ids.next())
        .attr("fill", "hold")
        .child(cond_list("p:stCondLst", "0"))
        .child(El::new("p:childTnLst").children(plays));
    Some(
        El::new("p:par").child(
            ctn(outer)
                .attr("fill", "hold")
                .child(entry_conditions())
                .child(El::new("p:childTnLst").child(El::new("p:par").child(inner))),
        ),
    )
}

fn media_plays(
    media: &[MediaTiming],
    music: Option<audio::MusicTiming>,
    ids: &mut IdGen,
) -> Vec<El> {
    media
        .iter()
        .filter(|medium| medium.autoplay)
        .map(|medium| medium.spid)
        .chain(music.map(|track| track.shape))
        .map(|shape| audio::media_play(shape, ids))
        .collect()
}

fn media_nodes(media: &[MediaTiming], ids: &mut IdGen) -> Vec<El> {
    media
        .iter()
        .map(|m| {
            let media_tag = if m.is_video { "p:video" } else { "p:audio" };
            let timing = ctn(ids.next())
                .attr("fill", "hold")
                .attr("display", 0)
                .attr_opt("repeatCount", m.loop_playback.then_some("indefinite"))
                .child(cond_list("p:stCondLst", "indefinite"));
            El::new(media_tag).child(
                El::new("p:cMediaNode")
                    .attr_opt("mute", m.muted.then_some(1))
                    .child(timing)
                    .child(target_shape(m.spid, None)),
            )
        })
        .collect()
}
