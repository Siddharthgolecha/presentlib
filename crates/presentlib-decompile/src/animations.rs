//! OOXML `<p:transition>` and `<p:timing>` entrance animation parser.

use std::collections::HashMap;

use presentlib_ir::{Animation, AnimationKind, Transition, TransitionKind};

use crate::xml_util::XmlNode;

pub fn parse_transition(slide_root: &XmlNode) -> Option<Transition> {
    let tr = slide_root.child("transition")?;
    let duration_ms = match tr.attr("spd") {
        Some("fast") => 250,
        Some("slow") => 900,
        _ => 500,
    };
    let kind = tr
        .children_elements()
        .find_map(|c| match c.local_name.as_str() {
            "fade" => Some(TransitionKind::Fade),
            "push" => Some(TransitionKind::Push),
            "wipe" => Some(TransitionKind::Wipe),
            "cut" => Some(TransitionKind::Cut),
            "zoom" => Some(TransitionKind::Zoom),
            _ => None,
        })?;
    Some(Transition { kind, duration_ms })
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
        if ctn.attr("presetClass") != Some("entr") {
            continue;
        }
        let preset_id = ctn.attr_i64("presetID").unwrap_or(1);
        let kind = match preset_id {
            10 => AnimationKind::Fade,
            2 => AnimationKind::FlyIn,
            22 => AnimationKind::Wipe,
            _ => AnimationKind::Appear,
        };
        let duration_ms = ctn
            .find_descendant("animEffect")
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
                });
                order_counter += 1;
            }
        }
    }

    result
}
