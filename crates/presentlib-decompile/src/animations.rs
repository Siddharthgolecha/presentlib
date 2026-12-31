//! OOXML `<p:timing>` entrance/exit/emphasis animation parser.

use std::collections::HashMap;

use presentlib_ir::{Animation, AnimationKind, AnimationTrigger, Direction};

use crate::xml_util::XmlNode;

fn infer_filter_direction(filter: &str) -> Option<Direction> {
    if filter.contains("fromLeft") || filter.contains("(left)") {
        Some(Direction::Left)
    } else if filter.contains("fromRight") || filter.contains("(right)") {
        Some(Direction::Right)
    } else if filter.contains("fromTop") || filter.contains("(up)") {
        Some(Direction::Up)
    } else if filter.contains("fromBottom") || filter.contains("(down)") {
        Some(Direction::Down)
    } else {
        None
    }
}

/// Returns a map from shape `spid` -> `Animation`.
pub fn parse_animations(slide_root: &XmlNode) -> HashMap<u32, Animation> {
    let mut result = HashMap::new();
    let Some(timing) = slide_root.child("timing") else {
        return result;
    };

    let mut ctns = Vec::new();
    timing.find_all_descendants("cTn", &mut ctns);

    let mut order_counter = 1u32;
    for ctn in ctns {
        let Some(pclass) = ctn.attr("presetClass") else {
            continue;
        };
        let preset_id = ctn.attr_i64("presetID").unwrap_or(1);
        let kind = match (pclass, preset_id) {
            ("entr", 10) => AnimationKind::Fade,
            ("entr", 2) => AnimationKind::FlyIn,
            ("entr", 22) => AnimationKind::Wipe,
            ("entr", 23) => AnimationKind::Zoom,
            ("entr", 42) => AnimationKind::FloatIn,
            ("entr", 16) => AnimationKind::Split,
            ("entr", 3) => AnimationKind::BlindsIn,
            ("entr", _) => AnimationKind::Appear,
            ("exit", 2) => AnimationKind::FlyOut,
            ("exit", 10) => AnimationKind::FadeOut,
            ("exit", _) => AnimationKind::Disappear,
            ("emph", 6) => AnimationKind::Grow,
            ("emph", _) => AnimationKind::Pulse,
            _ => continue,
        };
        let trigger = match ctn.attr("nodeType") {
            Some("withEffect") => AnimationTrigger::WithPrevious,
            Some("afterEffect") => AnimationTrigger::AfterPrevious,
            _ => AnimationTrigger::OnClick,
        };
        let delay_ms = ctn
            .child("stCondLst")
            .and_then(|st| st.child("cond"))
            .and_then(|c| c.attr_i64("delay"))
            .map(|d| d.max(0) as u32)
            .unwrap_or(0);
        let direction = ctn
            .find_descendant("animEffect")
            .and_then(|ae| ae.attr("filter"))
            .and_then(infer_filter_direction);
        let duration_ms = ctn
            .find_descendant("animEffect")
            .or_else(|| ctn.find_descendant("animScale"))
            .and_then(|ae| ae.find_descendant("cTn"))
            .and_then(|t| t.attr_i64("dur"))
            .and_then(|d| u32::try_from(d).ok())
            .unwrap_or(400);

        let mut sp_tgts = Vec::new();
        ctn.find_all_descendants("spTgt", &mut sp_tgts);
        for tgt in sp_tgts {
            if let Some(spid) = tgt.attr_i64("spid").map(|v| v as u32) {
                result.entry(spid).or_insert(Animation {
                    kind,
                    order: Some(order_counter),
                    duration_ms,
                    trigger,
                    direction,
                    delay_ms,
                });
                order_counter += 1;
            }
        }
    }

    result
}

use std::collections::BTreeSet;

use presentlib_ir::animation::{
    AnimationOptions, AnimationStep, Behavior, IterationCount, MotionPath, RepeatUntil,
    native_presets,
};

#[derive(Clone, Copy, Default)]
pub(crate) struct MediaPlayback {
    pub autoplay: bool,
    pub loop_playback: bool,
    pub muted: bool,
}

#[derive(Default)]
pub(crate) struct ParsedTimeline {
    pub media: HashMap<u32, MediaPlayback>,
    pub effects: HashMap<u32, Vec<AnimationStep>>,
    pub targets: BTreeSet<u32>,
    legacy_paragraphs: BTreeSet<u32>,
}

/// Read PowerPoint's main and interactive sequences. Legacy Presentlib timing
/// records retain their original markup so existing source round trips stay stable.
pub(crate) fn parse_timeline(root: &XmlNode, dimensions: (f32, f32)) -> ParsedTimeline {
    let mut timeline = ParsedTimeline::default();
    let Some(timing) = root.child("timing") else {
        return timeline;
    };
    timeline.media = media_playback(timing);
    let mut sequence_nodes = Vec::new();
    timing.find_all_descendants("seq", &mut sequence_nodes);
    let paragraph_counts = paragraph_counts(root);
    let mut order = 0;
    for sequence in sequence_nodes {
        let Some(tree) = sequence.child("cTn") else {
            continue;
        };
        let trigger_target = if tree.attr("nodeType") == Some("interactiveSeq") {
            tree.child("stCondLst")
                .and_then(|conditions| conditions.find_descendant("spTgt"))
                .and_then(|shape| u32_attr(shape, "spid"))
        } else {
            None
        };
        let interactive_group = trigger_target.and_then(|_| u32_attr(tree, "id"));
        // Effects by click group, so the parts of one chart build can be told apart from a
        // chart that builds again on a later click.
        let mut nodes = Vec::new();
        let mut entry_effects = BTreeSet::new();
        for (click, par) in tree
            .child("childTnLst")
            .into_iter()
            .flat_map(|list| list.children_named("par"))
            .enumerate()
        {
            if tree.attr("nodeType") == Some("mainSeq")
                && let Some(group) = par.child("cTn")
            {
                entry_effects.extend(immediate_entry_effects(group, tree));
            }
            let mut found = Vec::new();
            par.find_all_descendants("cTn", &mut found);
            nodes.extend(found.into_iter().map(|node| (click, node)));
        }
        let mut chart_builds = BTreeSet::new();
        let paragraph_builds = complete_legacy_paragraph_builds(timing, &nodes, &paragraph_counts);
        let mut first = true;
        for (click, node) in nodes {
            let Some(class) = node.attr("presetClass") else {
                continue;
            };
            let Some(shape) = node.find_descendant("spTgt") else {
                continue;
            };
            let Some(id) = u32_attr(shape, "spid") else {
                continue;
            };
            let group = u32_attr(node, "grpId");
            // A chart build is written as one effect per part, usually after one for the
            // chart background. The first carries the build's trigger and timing, so it
            // becomes the step, and rebuilding writes the other parts again.
            if shape.find_descendant("chart").is_some() && !chart_builds.insert((click, id, group))
            {
                continue;
            }
            // The legacy writer uses subtype zero and either omits grpId or sets
            // it to the shape ID for paragraph builds. Native effects can have
            // these values too, so check the actual legacy preset and tracks.
            if trigger_target.is_none()
                && !timeline.effects.contains_key(&id)
                && group.is_none_or(|g| g == id)
                && group.is_none_or(|_| paragraph_builds.contains(&id))
                && is_legacy_effect(node, class)
            {
                if group.is_some() && shape.find_descendant("pRg").is_some() {
                    timeline.legacy_paragraphs.insert(id);
                }
                continue;
            }
            let active_trigger = first.then_some(trigger_target).flatten();
            let Some(mut step) = parse_step(timing, node, shape, class, dimensions, active_trigger)
            else {
                continue;
            };
            if step.effect == "media-play"
                && u32_attr(node, "id").is_some_and(|id| entry_effects.contains(&id))
                && matches!(
                    step.trigger.as_deref(),
                    Some("with-previous" | "after-previous")
                )
                && node.find_descendant("cmd").is_some_and(|command| {
                    command.attr("type") == Some("call")
                        && command.attr("cmd") == Some("playFrom(0.0)")
                })
                && let Some(playback) = timeline.media.get_mut(&id)
            {
                playback.autoplay = true;
                continue;
            }
            if let Some(target) = active_trigger {
                timeline.targets.insert(target);
            }
            first = false;
            order += 1;
            step.order = Some(order);
            step.interactive_group = interactive_group;
            timeline.effects.entry(id).or_default().push(step);
        }
    }
    timeline
}

fn media_playback(timing: &XmlNode) -> HashMap<u32, MediaPlayback> {
    let mut settings = HashMap::new();
    let mut media = Vec::new();
    timing.find_all_descendants("cMediaNode", &mut media);
    for node in media {
        if node.attr("numSld").is_some() {
            continue;
        }
        let Some(id) = node
            .child("tgtEl")
            .and_then(|target| target.child("spTgt"))
            .and_then(|shape| u32_attr(shape, "spid"))
        else {
            continue;
        };
        let clock = node.child("cTn");
        settings.insert(
            id,
            MediaPlayback {
                autoplay: clock.and_then(|time| time.attr("nodeType")) == Some("afterEffect"),
                loop_playback: clock.and_then(|time| time.attr("repeatCount"))
                    == Some("indefinite"),
                muted: matches!(node.attr("mute"), Some("1" | "true")),
            },
        );
    }
    settings
}

fn paragraph_counts(slide: &XmlNode) -> HashMap<u32, usize> {
    let mut shapes = Vec::new();
    slide.find_all_descendants("sp", &mut shapes);
    shapes
        .into_iter()
        .filter_map(|shape| {
            let id = u32_attr(shape.child("nvSpPr")?.child("cNvPr")?, "id")?;
            Some((id, shape.child("txBody")?.children_named("p").count()))
        })
        .collect()
}

/// Only fold a complete legacy shape-wide paragraph build into `animate-by`.
/// Individual Office paragraph effects can have different timings or target a subset.
/// Effects that run as the main sequence begins, with no delay on their block or effect.
fn immediate_entry_effects(group: &XmlNode, sequence: &XmlNode) -> Vec<u32> {
    let on_begin = group.child("stCondLst").is_some_and(|list| {
        list.children_named("cond").any(|condition| {
            condition.attr("evt") == Some("onBegin")
                && condition.attr("delay") == Some("0")
                && condition.child("tn").and_then(|node| node.attr("val")) == sequence.attr("id")
        })
    });
    if !on_begin {
        return Vec::new();
    }
    let starts_immediately = |node: &XmlNode| {
        node.child("stCondLst")
            .and_then(|list| list.child("cond"))
            .and_then(|cond| cond.attr("delay"))
            == Some("0")
    };
    group
        .child("childTnLst")
        .into_iter()
        .flat_map(|children| children.children_named("par"))
        .filter_map(|par| par.child("cTn"))
        .filter(|block| starts_immediately(block))
        .filter_map(|block| block.child("childTnLst"))
        .flat_map(|children| children.children_named("par"))
        .filter_map(|par| par.child("cTn"))
        .filter(|effect| starts_immediately(effect))
        .filter_map(|effect| u32_attr(effect, "id"))
        .collect()
}

fn complete_legacy_paragraph_builds(
    timing: &XmlNode,
    nodes: &[(usize, &XmlNode)],
    paragraph_counts: &HashMap<u32, usize>,
) -> BTreeSet<u32> {
    let builds: HashMap<_, _> = timing
        .child("bldLst")
        .into_iter()
        .flat_map(|list| list.children_named("bldP"))
        .filter(|build| build_mode(build) == Some("paragraph") && build.attr("animBg").is_none())
        .filter_map(|build| {
            let id = u32_attr(build, "spid")?;
            (u32_attr(build, "grpId") == Some(id)).then_some((id, Vec::new()))
        })
        .collect();
    let mut builds = builds;
    for &(_, node) in nodes {
        let Some(class) = node.attr("presetClass") else {
            continue;
        };
        let Some(shape) = node.find_descendant("spTgt") else {
            continue;
        };
        let Some(id) = u32_attr(shape, "spid") else {
            continue;
        };
        let Some(build) = builds.get_mut(&id) else {
            continue;
        };
        let entry = (|| {
            if u32_attr(node, "grpId") != Some(id) || !is_legacy_effect(node, class) {
                return None;
            }
            let range = shape.find_descendant("pRg")?;
            let index = u32_attr(range, "st")?;
            if u32_attr(range, "end") != Some(index) {
                return None;
            }
            let filter = node.find_descendant("animEffect");
            let duration = filter
                .and_then(|effect| effect.find_descendant("cTn"))
                .and_then(|timing| timing.attr("dur"));
            let delay = node
                .child("stCondLst")
                .and_then(|list| list.child("cond"))
                .and_then(|cond| cond.attr("delay"));
            let settings = (
                class,
                node.attr("presetID")?,
                filter.and_then(|effect| effect.attr("filter")),
                duration,
                delay,
            );
            Some((index as usize, settings))
        })();
        build.push(entry);
    }
    builds
        .into_iter()
        .filter_map(|(id, entries)| {
            let (_, model) = entries.first().copied().flatten()?;
            (paragraph_counts.get(&id) == Some(&entries.len())
                && entries
                    .iter()
                    .enumerate()
                    .all(|(index, &entry)| entry == Some((index, model))))
            .then_some(id)
        })
        .collect()
}

fn is_legacy_effect(node: &XmlNode, class: &str) -> bool {
    if effect_sound_relationship(node).is_some()
        || node.attr("presetSubtype") != Some("0")
        || node.attr("repeatCount").is_some()
        || node.attr("autoRev").is_some()
        || node.attr("fill") != Some("hold")
        || node.child("iterate").is_some()
    {
        return false;
    }
    let id = u32_attr(node, "presetID").unwrap_or_default();
    let Some(behaviors) = node.child("childTnLst") else {
        return false;
    };
    match (class, id) {
        ("entr" | "exit", 1) => {
            behaviors.children_elements().count() == 1 && behaviors.child("set").is_some()
        }
        ("entr", 2 | 3 | 10 | 16 | 22 | 23 | 42) | ("exit", 2 | 10) => {
            behaviors.children_elements().count() == 2
                && behaviors.child("set").is_some()
                && behaviors
                    .child("animEffect")
                    .and_then(|effect| effect.child("cBhvr"))
                    .and_then(|handler| handler.child("cTn"))
                    .is_some_and(|tn| tn.attrs.len() == 2 && tn.attr("dur").is_some())
        }
        ("emph", 6) => behaviors
            .child("animScale")
            .and_then(|scale| scale.child("by"))
            .is_some_and(|by| by.attr("x") == Some("120000") && by.attr("y") == Some("120000")),
        ("emph", 26) => {
            behaviors.children_elements().count() == 1
                && behaviors
                    .child("animEffect")
                    .is_some_and(|effect| effect.attr("filter") == Some("fade"))
        }
        _ => false,
    }
}

fn effect_sound_relationship(node: &XmlNode) -> Option<&str> {
    node.child("subTnLst")?
        .find_descendant("sndTgt")?
        .attr_local("embed")
}

fn parse_step(
    timing: &XmlNode,
    node: &XmlNode,
    shape: &XmlNode,
    class: &str,
    dimensions: (f32, f32),
    trigger: Option<u32>,
) -> Option<AnimationStep> {
    let id = u32_attr(node, "presetID")?;
    let subtype = u32_attr(node, "presetSubtype").unwrap_or(0);
    let custom = class == "path" && id == 0;
    let behaviors = node.child("childTnLst")?;
    let mut presets = native_presets(class, id, subtype);
    let first = presets.next();
    let spec = first
        .into_iter()
        .chain(presets)
        .find(|preset| {
            let mut nodes = behaviors.children_elements();
            preset
                .behaviors
                .iter()
                .all(|track| nodes.next().is_some_and(|node| matches_track(node, track)))
        })
        .or(first);
    let effect = if custom {
        "motion-path-custom"
    } else {
        spec?.name.as_str()
    };
    let mut step = AnimationStep::new(effect);
    // The relationship is resolved to a local asset by the slide parser.
    step.sound = effect_sound_relationship(node).map(str::to_owned);
    step.direction = spec.and_then(|preset| preset.direction.clone());
    step.option = spec.and_then(|preset| preset.option.clone());
    step.trigger = Some(if let Some(trigger) = trigger {
        format!("click(#shape-{trigger})")
    } else {
        match node.attr("nodeType") {
            Some("withEffect") => "with-previous",
            Some("afterEffect") => "after-previous",
            _ => "on-click",
        }
        .into()
    });
    step.delay_ms = node
        .child("stCondLst")
        .and_then(|start| start.child("cond"))
        .and_then(|cond| u32_attr(cond, "delay"));
    if class != "exit" {
        for set in behaviors.children_named("set") {
            let hidden = set
                .child("to")
                .and_then(|to| to.child("strVal"))
                .and_then(|value| value.attr("val"))
                == Some("hidden");
            if hidden {
                let on_next = set
                    .find_descendant("cond")
                    .and_then(|event| event.attr("evt"))
                    == Some("onNext");
                step.after = Some(
                    if on_next {
                        "hide-on-next-click"
                    } else {
                        "hide"
                    }
                    .into(),
                );
            }
        }
    }
    step.duration_ms = effect_duration(behaviors, spec, class == "exit");
    step.paragraph = shape.find_descendant("pRg").and_then(|range| {
        let index = u32_attr(range, "st")?;
        (u32_attr(range, "end") == Some(index)).then_some(index as usize)
    });
    if step.paragraph.is_some() {
        step.build = Some("paragraph".into());
    }
    let mut animate_background = None;
    if let Some(group) = u32_attr(node, "grpId")
        && let Some(build) = find_build(timing, u32_attr(shape, "spid")?, group)
    {
        step.build = build_mode(build).map(str::to_owned).or(step.build);
        if matches!(step.build.as_deref(), Some("all-at-once" | "paragraph")) {
            step.background = shape.child("bg").is_some().then_some(true);
            step.build_group = Some(group);
            animate_background = Some(matches!(build.attr("animBg"), Some("1" | "true")));
        }
    }
    if let Some(iterate) = node.child("iterate") {
        step.build = match iterate.attr("type") {
            Some("wd") => Some("word".into()),
            Some("lt") => Some("character".into()),
            _ => step.build,
        };
    }
    if let Some(repeat) = node.attr("repeatCount") {
        if repeat == "indefinite" {
            let next = node
                .child("endCondLst")
                .and_then(|end| end.child("cond"))
                .is_some_and(|condition| condition.attr("evt") == Some("onNext"));
            step.repeat_until = Some(if next {
                RepeatUntil::NextClick
            } else {
                RepeatUntil::SlideEnd
            });
        } else if let Ok(count) = repeat.parse::<f32>() {
            step.iterations = Some(IterationCount::Finite(count / 1000.0));
        }
    }
    read_options(node, behaviors, spec, dimensions, &mut step)?;
    if let Some(animate_background) = animate_background {
        step.options
            .get_or_insert_with(AnimationOptions::default)
            .animate_background = Some(animate_background);
    }
    Some(step)
}

fn matches_track(node: &XmlNode, track: &Behavior) -> bool {
    if track.tag.split_once(':').map(|(_, name)| name) != Some(node.local_name.as_str()) {
        return false;
    }
    if node.local_name == "tgtEl" {
        return true;
    }
    if !track.attributes.iter().all(|(name, value)| {
        matches!(name.as_str(), "dur" | "delay") || node.attr(name) == Some(value.as_str())
    }) || track
        .text
        .as_ref()
        .is_some_and(|text| node.text_content() != *text)
    {
        return false;
    }
    let mut children = node.children_elements();
    track.children.iter().all(|track| {
        children
            .next()
            .is_some_and(|node| matches_track(node, track))
    }) && children.next().is_none()
}

fn effect_duration(
    behaviors: &XmlNode,
    spec: Option<&presentlib_ir::animation::Preset>,
    exit: bool,
) -> Option<u32> {
    let primary = behaviors.children_named("animEffect").find_map(|behavior| {
        let time = behavior.find_descendant("cTn")?;
        u32_attr(time, "dur")
    });
    behaviors
        .children_elements()
        .take(spec.map_or(usize::MAX, |preset| preset.behaviors.len()))
        .filter_map(|behavior| {
            let time = behavior.find_descendant("cTn")?;
            let delay = time
                .child("stCondLst")
                .and_then(|conditions| conditions.child("cond"))
                .and_then(|condition| u32_attr(condition, "delay"))
                .unwrap_or_default();
            let reverse = u32::from(matches!(time.attr("autoRev"), Some("1" | "true")));
            let duration = u32_attr(time, "dur")?;
            // Office uses a one-millisecond visibility operation at the end of filter exits.
            if exit
                && behavior.local_name == "set"
                && primary == Some(delay)
                && duration == 1
                && reverse == 0
                && behavior
                    .child("to")
                    .and_then(|to| to.child("strVal"))
                    .and_then(|value| value.attr("val"))
                    == Some("hidden")
            {
                return None;
            }
            Some(delay.saturating_add(duration.saturating_mul(1 + reverse)))
        })
        .max()
}

fn read_options(
    node: &XmlNode,
    behaviors: &XmlNode,
    spec: Option<&presentlib_ir::animation::Preset>,
    dimensions: (f32, f32),
    step: &mut AnimationStep,
) -> Option<()> {
    let mut options = AnimationOptions {
        auto_reverse: node
            .attr("autoRev")
            .map(|value| matches!(value, "1" | "true")),
        smooth_start: node.attr_f32("accel").map(|value| value / 1000.0),
        smooth_end: node.attr_f32("decel").map(|value| value / 1000.0),
        rewind: (node.attr("fill") == Some("remove")
            && spec
                .is_some_and(|spec| spec.timing.get("fill").is_none_or(|fill| fill != "remove")))
        .then_some(true),
        ..AnimationOptions::default()
    };
    if spec.is_none_or(|preset| preset.class == presentlib_ir::animation::PresetClass::Path)
        && let Some(motion) = behaviors.child("animMotion")
    {
        let path = motion.attr("path")?;
        let expected = spec.and_then(|spec| {
            spec.behaviors
                .iter()
                .find(|behavior| behavior.tag == "p:animMotion")
                .and_then(|behavior| behavior.attributes.get("path"))
                .map(String::as_str)
        });
        if step.effect == "motion-path-custom" || expected != Some(path) {
            step.path = MotionPath::from_native(path, dimensions.0, dimensions.1)
                .map(|path| path.svg_pixels());
        }
        options.locked = motion.attr("pathEditMode").map(|mode| mode == "fixed");
    }
    if step.effect == "emphasis-spin"
        && let Some(angle) = behaviors
            .child("animRot")
            .and_then(|rotation| rotation.attr_f32("by"))
    {
        options.amount = Some(f64::from(angle) / 60000.0);
    }
    if step.effect == "emphasis-grow-shrink"
        && let Some(by) = behaviors
            .child("animScale")
            .and_then(|scale| scale.child("by"))
        && let (Some(x), Some(y)) = (by.attr_f32("x"), by.attr_f32("y"))
    {
        if x == y {
            options.amount = Some(f64::from(x) / 1000.0);
        } else if x == 100_000.0 || y == 100_000.0 {
            let vertical = x == 100_000.0;
            step.direction = Some(if vertical { "vertical" } else { "horizontal" }.into());
            options.amount = Some(f64::from(if vertical { y } else { x }) / 1000.0);
        }
    }
    if step.effect == "emphasis-transparency" {
        options.amount = behaviors
            .child("set")
            .and_then(|set| set.child("to")?.child("strVal")?.attr("val"))
            .and_then(|value| value.parse::<f64>().ok())
            .map(|opacity| opacity * 100.0);
    }
    options.color = behaviors
        .child("animClr")
        .and_then(|color| color.child("to"))
        .and_then(|to| to.child("srgbClr"))
        .and_then(|color| color.attr("val"))
        .filter(|hex| hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|hex| format!("#{hex}"));
    if options != AnimationOptions::default() {
        step.options = Some(options);
    }
    Some(())
}

fn u32_attr(node: &XmlNode, name: &str) -> Option<u32> {
    node.attr(name)?.parse().ok()
}

fn find_build(timing: &XmlNode, shape: u32, group: u32) -> Option<&XmlNode> {
    timing.child("bldLst")?.children_elements().find(|build| {
        u32_attr(build, "spid") == Some(shape) && u32_attr(build, "grpId") == Some(group)
    })
}

fn build_mode(build: &XmlNode) -> Option<&'static str> {
    match build.local_name.as_str() {
        "bldP" => match build.attr("build") {
            Some("p") => Some("paragraph"),
            Some("allAtOnce") => Some("all-at-once"),
            _ => None,
        },
        "bldGraphic" => {
            if let Some(chart) = build.find_descendant("bldChart") {
                return match chart.attr("bld")? {
                    "series" => Some("series"),
                    "category" => Some("category"),
                    "seriesEl" => Some("series-element"),
                    "categoryEl" => Some("category-element"),
                    _ => None,
                };
            }
            diagram_build_mode(build.find_descendant("bldDgm")?.attr("bld")?)
        }
        "bldDgm" => diagram_build_mode(build.attr("bld")?),
        _ => None,
    }
}

fn diagram_build_mode(build: &str) -> Option<&'static str> {
    match build {
        "one" | "depthByNode" => Some("one-by-one"),
        "lvlAtOnce" | "breadthByLvl" => Some("level"),
        "branch" | "depthByBranch" => Some("branch"),
        "lvlOne" | "breadthByNode" => Some("level-one-by-one"),
        _ => None,
    }
}

pub(crate) fn attach_timeline(
    elements: &mut [crate::slide::ParsedElement],
    mut timeline: ParsedTimeline,
    stats: &mut crate::ElementStats,
) {
    fn attach(
        elements: &mut [crate::slide::ParsedElement],
        timeline: &mut ParsedTimeline,
        stats: &mut crate::ElementStats,
    ) {
        for element in elements {
            if let Some(id) = element.spid {
                if let Some(effects) = timeline.effects.remove(&id) {
                    stats.animations += effects.len();
                    element.style.animation_sequence = effects;
                } else if timeline.legacy_paragraphs.contains(&id) {
                    element.style.animate_by_paragraph = true;
                }
                if timeline.targets.contains(&id) {
                    element.style.animation_target = Some(id);
                }
            }
            if let crate::slide::ElementPayload::Group { children } = &mut element.payload {
                attach(children, timeline, stats);
            }
        }
    }
    attach(elements, &mut timeline, stats);
}
