//! Read effective slide effects across PresentationML compatibility branches.

use presentlib_ir::transition::{
    COMPATIBILITY_NS, MORPH_NS, OFFICE_2010_NS, OFFICE_2013_NS, PRESENTATION_NS,
    STRICT_PRESENTATION_NS,
};
use presentlib_ir::{SlideAdvance, Transition, TransitionKind, TransitionSpeed};

use crate::xml_util::{XmlNode, parse_xml};

fn is_presentation(node: &XmlNode) -> bool {
    matches!(
        node.namespace,
        Some(PRESENTATION_NS | STRICT_PRESENTATION_NS)
    )
}

fn candidate(node: &XmlNode) -> Option<(Option<Transition>, SlideAdvance)> {
    let advance = SlideAdvance {
        on_click: !matches!(node.attr("advClick"), Some("false" | "0")),
        after_ms: node.attr("advTm").and_then(|value| value.parse().ok()),
    };
    let Some(effect) = node.children_elements().find(|child| {
        !matches!(child.local_name.as_str(), "sndAc" | "extLst") || !is_presentation(child)
    }) else {
        return Some((None, advance));
    };
    let namespace = effect.namespace?;
    let kind = TransitionKind::ALL.iter().copied().find(|kind| {
        kind.spec()
            .matches(namespace, &effect.local_name, effect.attr("prst"))
    })?;
    let (direction, option) = kind.spec().decode(|key| effect.attr(key));
    let speed = match node.attr("spd") {
        Some("med") => TransitionSpeed::Medium,
        Some("slow") => TransitionSpeed::Slow,
        _ => TransitionSpeed::Fast,
    };
    let duration = node
        .transition_duration
        .as_deref()
        .and_then(|value| value.parse().ok());
    Some((
        Some(
            Transition {
                kind,
                option,
                direction,
                duration_ms: duration.unwrap_or_else(|| speed.approximate_duration_ms()),
                speed: duration.is_none().then_some(speed),
            }
            .resolved(),
        ),
        advance,
    ))
}

fn presentation_transition(node: &XmlNode) -> bool {
    node.local_name == "transition" && is_presentation(node)
}

fn from_compatibility(node: &XmlNode) -> Option<(Option<Transition>, SlideAdvance)> {
    node.children_elements()
        .filter(|branch| {
            branch.namespace == Some(COMPATIBILITY_NS)
                && (branch.local_name == "Fallback"
                    || branch.local_name == "Choice" && branch.compatible_choice)
        })
        .find_map(|branch| {
            branch
                .children_elements()
                .find(|node| presentation_transition(node))
                .and_then(candidate)
        })
}

pub(crate) fn parse_transition(root: &XmlNode) -> (Option<Transition>, SlideAdvance) {
    root.children_elements()
        .find_map(|node| {
            if presentation_transition(node) {
                candidate(node)
            } else if node.local_name == "AlternateContent"
                && node.namespace == Some(COMPATIBILITY_NS)
            {
                from_compatibility(node)
            } else {
                None
            }
        })
        .unwrap_or_default()
}

pub(crate) fn known_namespace(uri: &[u8]) -> Option<&'static str> {
    [
        OFFICE_2010_NS,
        OFFICE_2013_NS,
        MORPH_NS,
        PRESENTATION_NS,
        STRICT_PRESENTATION_NS,
        COMPATIBILITY_NS,
    ]
    .into_iter()
    .find(|candidate| candidate.as_bytes() == uri)
}

pub(crate) fn compatible_namespace(uri: &[u8]) -> bool {
    known_namespace(uri).is_some_and(|ns| ns != COMPATIBILITY_NS)
}

/// Decode the effective transition and advance values from a single slide XML part.
pub fn slide_transition(xml: &str) -> Result<(Option<Transition>, SlideAdvance), String> {
    parse_xml(xml).map(|root| parse_transition(&root))
}
