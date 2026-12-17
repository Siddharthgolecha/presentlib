//! Resolve authored slide effects and independent slide-advance defaults.

use presentlib_ir::{
    Diagnostic, DiagnosticLevel, RawElement, SlideAdvance, Transition, TransitionDirection,
    TransitionKind, TransitionOption, TransitionSpeed,
};

fn milliseconds(input: &str) -> Option<u32> {
    let value = input.trim();
    if let Some(seconds) = value.strip_suffix('s').filter(|_| !value.ends_with("ms")) {
        let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
        if fraction.len() > 3 || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        let fraction_ms =
            fraction.parse::<u32>().unwrap_or(0) * 10u32.pow(3 - fraction.len() as u32);
        whole
            .parse::<u32>()
            .ok()?
            .checked_mul(1000)?
            .checked_add(fraction_ms)
    } else {
        value.strip_suffix("ms").unwrap_or(value).parse().ok()
    }
}

fn advance_settings<'a>(
    get: impl Fn(&str) -> Option<&'a str>,
    mut advance: SlideAdvance,
    mut warn: impl FnMut(String),
) -> SlideAdvance {
    if let Some(value) = get("advance-on-click") {
        match value.trim().to_ascii_lowercase().as_str() {
            "true" => advance.on_click = true,
            "false" => advance.on_click = false,
            _ => warn(format!(
                "Invalid advance-on-click '{value}'. Use true or false."
            )),
        }
    }
    if let Some(value) = get("advance-after") {
        if value.trim().eq_ignore_ascii_case("none") {
            advance.after_ms = None;
        } else if let Some(ms) = milliseconds(value) {
            advance.after_ms = Some(ms);
        } else {
            warn(format!(
                "Invalid advance-after '{value}'. Use a time such as 500ms or none."
            ));
        }
    }
    advance
}

pub(super) fn settings(
    element: &RawElement,
    inherited: (Option<Transition>, SlideAdvance),
    slide: Option<usize>,
    diagnostics: &mut Vec<Diagnostic>,
) -> (Option<Transition>, SlideAdvance) {
    let warn = |diagnostics: &mut Vec<Diagnostic>, message| {
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide,
            node_id: None,
            span: Some(element.span),
            message,
        });
    };
    let get = |key: &str| element.attrs.get(key).map(String::as_str);

    let advance = advance_settings(get, inherited.1, |message| warn(diagnostics, message));

    let effect = match get("transition") {
        Some(value) if value.trim().eq_ignore_ascii_case("none") => None,
        Some(value) => {
            let kind = TransitionKind::from_author(value);
            if kind.is_none() {
                warn(diagnostics, format!("Unknown slide transition '{value}'."));
            }
            kind.map(Transition::new)
        }
        None => inherited.0,
    };

    let duration = get("transition-duration");
    let speed = get("transition-speed");
    let option = get("transition-option");
    let direction = get("transition-dir");
    let alias = get("transition-direction");
    let Some(mut effect) = effect else {
        if [duration, speed, option, direction, alias]
            .iter()
            .any(Option::is_some)
        {
            warn(
                diagnostics,
                "Transition settings require an active slide effect.".into(),
            );
        }
        return (None, advance);
    };

    let spec = effect.kind.spec();
    if let Some(value) = duration {
        if let Some(ms) = milliseconds(value) {
            effect.duration_ms = ms;
            effect.speed = None;
        } else {
            warn(
                diagnostics,
                format!("Invalid transition-duration '{value}'. Use a time such as 850ms."),
            );
        }
    }
    if let Some(value) = speed {
        if duration.is_some() {
            warn(
                diagnostics,
                "Use either transition-duration or transition-speed. Using transition-duration."
                    .into(),
            );
        } else if let Some(speed) = TransitionSpeed::parse(value) {
            effect.speed = Some(speed);
            effect.duration_ms = speed.approximate_duration_ms();
        } else {
            warn(
                diagnostics,
                format!("Invalid transition-speed '{value}'. Use fast, medium, or slow."),
            );
        }
    }
    if let Some(value) = option {
        let parsed = TransitionOption::parse(value).filter(|option| spec.allows(*option));
        if let Some(option) = parsed {
            effect.option = Some(option);
        } else {
            warn(
                diagnostics,
                format!(
                    "Invalid transition-option '{value}' for '{}'.",
                    effect.kind.name()
                ),
            );
        }
    }
    if let (Some(direction), Some(alias)) = (direction, alias)
        && TransitionDirection::from_author(direction) != TransitionDirection::from_author(alias)
    {
        warn(
            diagnostics,
            "transition-dir and transition-direction disagree. Using transition-dir.".into(),
        );
    }
    if let Some(value) = direction.or(alias) {
        let parsed =
            TransitionDirection::from_author(value).filter(|dir| spec.directions.contains(dir));
        if let Some(dir) = parsed {
            effect.direction = Some(dir);
        } else {
            warn(
                diagnostics,
                format!(
                    "Invalid transition-dir '{value}' for '{}'.",
                    effect.kind.name()
                ),
            );
        }
    }

    if get("transition").is_some() && duration.is_none() && speed.is_none() {
        let resolved = effect.resolved();
        effect.duration_ms = resolved
            .kind
            .default_duration_ms(resolved.option, resolved.direction);
    }
    (Some(effect), advance)
}

pub(super) fn validate_morph_ids(
    root: &mut presentlib_ir::Node,
    slide: usize,
    diagnostics: &mut Vec<Diagnostic>,
) {
    use presentlib_ir::Node;
    use std::collections::HashMap;

    fn count(node: &Node, ids: &mut HashMap<String, usize>) {
        if let Some(id) = node.morph_id() {
            *ids.entry(id.to_owned()).or_default() += 1;
        }
        for child in node.children() {
            count(child, ids);
        }
    }

    fn clean(
        node: &mut Node,
        ids: &HashMap<String, usize>,
        within_group: bool,
        slide: usize,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if let Some(raw) = node.attrs.get("morph-id") {
            let problem = match node.morph_id() {
                None => Some(
                    "Use a nonempty morph-id on a single editable element or an explicit group.",
                ),
                Some(_) if within_group => Some("Assign a morph-id to the group or its children."),
                Some(id) if ids.get(id).copied().unwrap_or(0) > 1 => {
                    Some("Use each morph-id only once per slide.")
                }
                Some(_) => None,
            };
            if let Some(problem) = problem {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: Some(slide),
                    node_id: node.id.clone(),
                    span: node.span,
                    message: format!("Invalid morph-id '{raw}'. {problem}"),
                });
                node.attrs.remove("morph-id");
            }
        }
        let within_group = within_group || node.grouped && node.morph_id().is_some();
        if let Some(children) = node.children_mut() {
            for child in children {
                clean(child, ids, within_group, slide, diagnostics);
            }
        }
    }

    let mut ids = HashMap::new();
    count(root, &mut ids);
    clean(root, &ids, false, slide, diagnostics);
}
