//! Native OOXML `<p:transition>` and `<p:timing>` (entrance, exit, emphasis, triggers) emitters.

use presentlib_ir::{
    Animation, AnimationKind, AnimationTrigger, Direction, Transition, TransitionKind,
};
use presentlib_pptx_core::MediaTiming;
use presentlib_xml::El;

/// Transition durations (ms) at or below / above which PowerPoint's `fast` / `slow` speeds apply.
const FAST_TRANSITION_MAX_MS: u32 = 300;
const SLOW_TRANSITION_MIN_MS: u32 = 800;
/// Shortest effect duration (ms).
const MIN_EFFECT_DURATION_MS: u32 = 100;
/// Timing node ids 1 and 2 are the root and main sequence; per-shape ids start at 3.
const FIRST_SHAPE_TIMING_ID: u32 = 3;

const NS_MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const NS_P159: &str = "http://schemas.microsoft.com/office/powerpoint/2015/09/main";

fn dir_code(dir: Option<Direction>) -> &'static str {
    match dir.unwrap_or(Direction::Left) {
        Direction::Left => "l",
        Direction::Right => "r",
        Direction::Up => "u",
        Direction::Down => "d",
    }
}

/// How a transition is written: Morph needs an `mc:AlternateContent` wrapper, every other kind
/// is a single child of `<p:transition>`.
enum TransitionShape {
    Morph,
    Plain(El),
}

fn transition_shape(kind: TransitionKind, direction: Option<Direction>) -> TransitionShape {
    let dir = dir_code(direction);
    let elem = match kind {
        TransitionKind::Morph => return TransitionShape::Morph,
        TransitionKind::Fade => El::new("p:fade"),
        TransitionKind::Push => El::new("p:push").attr("dir", dir),
        TransitionKind::Wipe => El::new("p:wipe").attr("dir", dir),
        TransitionKind::Cut => El::new("p:cut"),
        TransitionKind::Zoom => El::new("p:zoom").attr("dir", "in"),
        TransitionKind::Split => El::new("p:split"),
        TransitionKind::Reveal => El::new("p:pull").attr("dir", dir),
        TransitionKind::Cover => El::new("p:cover").attr("dir", dir),
    };
    TransitionShape::Plain(elem)
}

fn transition_speed(duration_ms: u32) -> &'static str {
    if duration_ms <= FAST_TRANSITION_MAX_MS {
        "fast"
    } else if duration_ms >= SLOW_TRANSITION_MIN_MS {
        "slow"
    } else {
        "med"
    }
}

/// Morph for readers that understand the p159 namespace, with a fade fallback for the rest.
fn morph_transition(spd: &str) -> El {
    let morph = El::new("p:transition")
        .attr("spd", spd)
        .child(El::new("p159:morph").attr("option", "byObject"));
    let fallback = El::new("p:transition")
        .attr("spd", spd)
        .child(El::new("p:fade"));
    El::new("mc:AlternateContent")
        .attr("xmlns:mc", NS_MC)
        .child(
            El::new("mc:Choice")
                .attr("Requires", "p159")
                .attr("xmlns:p159", NS_P159)
                .child(morph),
        )
        .child(El::new("mc:Fallback").child(fallback))
}

pub fn transition_xml(tr: Option<Transition>) -> String {
    let Some(t) = tr else {
        return String::new();
    };
    let spd = transition_speed(t.duration_ms);
    let transition = match transition_shape(t.kind, t.direction) {
        TransitionShape::Morph => morph_transition(spd),
        TransitionShape::Plain(elem) => El::new("p:transition").attr("spd", spd).child(elem),
    };
    format!("  {transition}\n")
}

/// `<p:cond delay="…"/>` list wrapper such as `<p:stCondLst>`.
fn cond_list(tag: &'static str, delay: &str) -> El {
    El::new(tag).child(El::new("p:cond").attr("delay", delay))
}

/// `<p:cTn id="…" …>` with the given extra attributes.
fn ctn(id: u32) -> El {
    El::new("p:cTn").attr("id", id)
}

fn target_shape(spid: u32, paragraph: Option<usize>) -> El {
    El::new("p:tgtEl").child(
        El::new("p:spTgt")
            .attr("spid", spid)
            .child_opt(paragraph.map(|index| {
                El::new("p:txEl").child(El::new("p:pRg").attr("st", index).attr("end", index))
            })),
    )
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
    El::new("p:set")
        .child(
            El::new("p:cBhvr")
                .child(
                    ctn(id)
                        .attr("dur", 1)
                        .attr("fill", "hold")
                        .child(cond_list("p:stCondLst", delay)),
                )
                .child(target_shape(spid, paragraph))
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
pub fn timing_xml(
    animated_shapes: &[presentlib_pptx_core::AnimatedShape],
    media: &[MediaTiming],
) -> String {
    if animated_shapes.is_empty() && media.is_empty() {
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
        if let Some(count) = item.paragraphs {
            anim.trigger = AnimationTrigger::OnClick;
            for index in 1..count {
                groups.push(vec![(item.id, anim, Some(index))]);
            }
        }
    }

    let mut ids = IdGen(FIRST_SHAPE_TIMING_ID);
    let mut clicks: Vec<El> = groups.iter().map(|g| click_group_el(g, &mut ids)).collect();

    if !media.is_empty() {
        let mut auto_nodes: Vec<El> = Vec::new();
        for m in media {
            let media_tag = if m.is_video { "p:video" } else { "p:audio" };
            let mut ctn_el = ctn(ids.next()).attr("fill", "hold");
            if m.loop_playback {
                ctn_el = ctn_el.attr("repeatCount", "indefinite");
            }
            if m.autoplay {
                ctn_el = ctn_el.attr("nodeType", "afterEffect");
            }
            let delay = if m.autoplay { "0" } else { "indefinite" };
            ctn_el = ctn_el.child(cond_list("p:stCondLst", delay));
            let c_media = El::new("p:cMediaNode")
                .attr_opt("mute", m.muted.then_some(1))
                .child(ctn_el)
                .child(target_shape(m.spid, None));
            auto_nodes.push(El::new(media_tag).child(c_media));
        }
        if !auto_nodes.is_empty() {
            let inner = ctn(ids.next())
                .attr("fill", "hold")
                .child(cond_list("p:stCondLst", "0"))
                .child(El::new("p:childTnLst").children(auto_nodes));
            let outer = ctn(ids.next())
                .attr("fill", "hold")
                .child(cond_list("p:stCondLst", "0"))
                .child(El::new("p:childTnLst").child(El::new("p:par").child(inner)));
            clicks.push(El::new("p:par").child(outer));
        }
    }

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
        .child(El::new("p:childTnLst").child(seq));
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
