//! OOXML `<p:transition>` and `<p:timing>` entrance/exit/emphasis animation parser.

use std::collections::HashMap;

use presentlib_ir::{
    Animation, AnimationKind, AnimationTrigger, Direction, Transition, TransitionKind,
};

use crate::xml_util::XmlNode;

fn parse_dir(raw: Option<&str>) -> Option<Direction> {
    match raw {
        Some("l") => Some(Direction::Left),
        Some("r") => Some(Direction::Right),
        Some("u") => Some(Direction::Up),
        Some("d") => Some(Direction::Down),
        _ => None,
    }
}

pub fn parse_transition(slide_root: &XmlNode) -> Option<Transition> {
    let tr = slide_root.child("transition").or_else(|| {
        slide_root
            .child("AlternateContent")
            .and_then(|ac| ac.child("Choice"))
            .and_then(|ch| ch.child("transition"))
    })?;
    let duration_ms = match tr.attr("spd") {
        Some("fast") => 250,
        Some("slow") => 900,
        _ => 500,
    };
    let (kind, direction) = tr.children_elements().find_map(|c| {
        let dir = parse_dir(c.attr("dir"));
        match c.local_name.as_str() {
            "fade" => Some((TransitionKind::Fade, None)),
            "push" => Some((TransitionKind::Push, dir)),
            "wipe" => Some((TransitionKind::Wipe, dir)),
            "cut" => Some((TransitionKind::Cut, None)),
            "zoom" => Some((TransitionKind::Zoom, None)),
            "morph" => Some((TransitionKind::Morph, None)),
            "split" => Some((TransitionKind::Split, None)),
            "pull" => Some((TransitionKind::Reveal, dir)),
            "cover" => Some((TransitionKind::Cover, dir)),
            _ => None,
        }
    })?;
    Some(Transition {
        kind,
        duration_ms,
        direction,
    })
}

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
            .map(|d| d.max(100) as u32)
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
