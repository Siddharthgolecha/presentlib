use presentlib_ir::{Animation, AnimationKind, AnimationTrigger, Direction, RawElement as Element};

const DEFAULT_ANIMATION_DURATION_MS: u32 = 400;

/// The `animate*` attributes of `el`, or `None` when `animate` is missing or unknown.
pub(super) fn parse_animation(el: &Element) -> Option<Animation> {
    let kind = parse_animation_kind(el.attrs.get("animate")?)?;
    let attr = |name: &str| el.attrs.get(name).map(String::as_str);
    Some(Animation {
        kind,
        order: attr("animate-order").and_then(|o| o.parse::<u32>().ok()),
        duration_ms: attr("animate-duration")
            .and_then(parse_millis)
            .unwrap_or(DEFAULT_ANIMATION_DURATION_MS),
        trigger: parse_animation_trigger(attr("animate-trigger")),
        direction: attr("animate-dir")
            .or_else(|| attr("animate-direction"))
            .and_then(parse_animation_direction),
        delay_ms: attr("animate-delay").and_then(parse_millis).unwrap_or(0),
    })
}

fn parse_animation_kind(raw: &str) -> Option<AnimationKind> {
    Some(match raw.trim().to_ascii_lowercase().as_str() {
        "appear" => AnimationKind::Appear,
        "fade" => AnimationKind::Fade,
        "fly-in" | "fly_in" | "fly" => AnimationKind::FlyIn,
        "wipe" => AnimationKind::Wipe,
        "zoom" => AnimationKind::Zoom,
        "float-in" | "float_in" | "float" => AnimationKind::FloatIn,
        "split" => AnimationKind::Split,
        "fade-out" | "fade_out" => AnimationKind::FadeOut,
        "fly-out" => AnimationKind::FlyOut,
        "blinds-in" => AnimationKind::BlindsIn,
        "disappear" => AnimationKind::Disappear,
        "pulse" => AnimationKind::Pulse,
        "grow" => AnimationKind::Grow,
        _ => return None,
    })
}

fn parse_animation_trigger(raw: Option<&str>) -> AnimationTrigger {
    match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
        Some("with-previous") | Some("with_previous") | Some("with") => {
            AnimationTrigger::WithPrevious
        }
        Some("after-previous") | Some("after_previous") | Some("after") => {
            AnimationTrigger::AfterPrevious
        }
        _ => AnimationTrigger::OnClick,
    }
}

fn parse_animation_direction(raw: &str) -> Option<Direction> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "left" | "l" => Some(Direction::Left),
        "right" | "r" => Some(Direction::Right),
        "up" | "top" | "u" => Some(Direction::Up),
        "down" | "bottom" | "d" => Some(Direction::Down),
        _ => None,
    }
}

/// A duration in milliseconds, with an optional `ms` suffix.
fn parse_millis(raw: &str) -> Option<u32> {
    raw.trim_end_matches("ms").parse::<u32>().ok()
}
