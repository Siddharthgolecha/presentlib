//! Native slide effects and presentation compatibility fallbacks.

use presentlib_ir::transition::{COMPATIBILITY_NS, OFFICE_2010_NS, TransitionNamespace};
use presentlib_ir::{SlideAdvance, Transition, TransitionSpeed};
use presentlib_xml::El;

fn transition_element(advance: SlideAdvance) -> El {
    El::new("p:transition")
        .attr_opt("advClick", (!advance.on_click).then_some(0))
        .attr_opt("advTm", advance.after_ms)
}

pub fn transition_xml(
    effect: Option<Transition>,
    advance: SlideAdvance,
    sound: Option<El>,
) -> String {
    let Some(effect) = effect.map(Transition::resolved) else {
        return if advance.is_default() && sound.is_none() {
            String::new()
        } else {
            format!("  {}\n", transition_element(advance).child_opt(sound))
        };
    };
    let spec = effect.kind.spec();
    let namespace = spec.namespace;
    let speed = effect
        .speed
        .unwrap_or_else(|| TransitionSpeed::for_duration(effect.duration_ms));
    let base = transition_element(advance).attr("spd", speed.xml());
    let mut child = El::new(format!("{}:{}", namespace.prefix(), spec.element));
    for (name, value) in spec.xml_attributes(effect) {
        child = child.attr(name, value);
    }
    let extended = namespace != TransitionNamespace::Standard;
    if !extended && effect.speed.is_some() {
        return format!("  {}\n", base.child(child).child_opt(sound));
    }

    let required = if extended {
        namespace
    } else {
        TransitionNamespace::Office2010
    };
    let mut choice = El::new("mc:Choice")
        .attr("Requires", required.prefix())
        .attr(format!("xmlns:{}", required.prefix()), required.uri());
    let mut modern = base.clone();
    if effect.speed.is_none() {
        if required != TransitionNamespace::Office2010 {
            choice = choice.attr("xmlns:p14", OFFICE_2010_NS);
        }
        modern = modern.attr("p14:dur", effect.duration_ms);
    }
    let fallback = if extended {
        El::new("p:fade")
    } else {
        child.clone()
    };
    let both = El::new("mc:AlternateContent")
        .attr("xmlns:mc", COMPATIBILITY_NS)
        .child(choice.child(modern.child(child).child_opt(sound.clone())))
        .child(El::new("mc:Fallback").child(base.child(fallback).child_opt(sound)));
    format!("  {both}\n")
}
