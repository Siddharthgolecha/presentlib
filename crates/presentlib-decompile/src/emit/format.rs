//! Escaping and small value formatters shared by every emitter.

use std::fmt::Write;

use presentlib_ir::{
    Animation, AnimationKind, AnimationTrigger, Direction, HAlign, VAlign, Weight,
};

/// Indentation prefix for `indent` nesting levels (two spaces each).
pub(super) fn indent_pad(indent: usize) -> String {
    "  ".repeat(indent)
}

/// Format a float with at most one decimal, dropping a zero fraction (`12.0` -> `12`).
pub(super) fn fmt_f(v: f32) -> String {
    let rounded = (v * 10.0).round() / 10.0;
    if (rounded - rounded.trunc()).abs() < 1e-4 {
        format!("{}", rounded as i64)
    } else {
        format!("{rounded:.1}")
    }
}

/// Comma-join floats using [`fmt_f`].
pub(super) fn join_floats(values: &[f32]) -> String {
    values
        .iter()
        .map(|v| fmt_f(*v))
        .collect::<Vec<_>>()
        .join(",")
}

/// Escape text content; also neutralizes `{{` so it is not read as a template expression.
pub(super) fn html_text_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("{{", "&#123;&#123;")
}

pub(crate) fn html_attr_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace("{{", "&#123;&#123;")
}

pub(crate) fn css_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\0' | '\n' | '\r' | '\x0c' => out.push(' '),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

/// ` class="a b"`, or an empty string when there are no classes.
pub(super) fn format_class_attr(classes: &[String]) -> String {
    if classes.is_empty() {
        String::new()
    } else {
        format!(" class=\"{}\"", classes.join(" "))
    }
}

/// Deck `size` attribute: `16:9`, `4:3`, or `WxH` in points.
pub(super) fn format_slide_size(w: f32, h: f32) -> String {
    if (w - 960.0).abs() < 2.0 && (h - 540.0).abs() < 2.0 {
        "16:9".into()
    } else if (w - 720.0).abs() < 2.0 && (h - 540.0).abs() < 2.0 {
        "4:3".into()
    } else {
        format!("{}x{}", fmt_f(w), fmt_f(h))
    }
}

pub(super) fn format_animation_attrs(a: Animation) -> String {
    let kind = match a.kind {
        AnimationKind::Appear => "appear",
        AnimationKind::Fade => "fade",
        AnimationKind::FlyIn => "fly-in",
        AnimationKind::Wipe => "wipe",
        AnimationKind::Zoom => "zoom",
        AnimationKind::FloatIn => "float-in",
        AnimationKind::Split => "split",
        AnimationKind::BlindsIn => "blinds-in",
        AnimationKind::FlyOut => "fly-out",
        AnimationKind::FadeOut => "fade-out",
        AnimationKind::Disappear => "disappear",
        AnimationKind::Pulse => "pulse",
        AnimationKind::Grow => "grow",
    };
    let mut s = format!(" animate=\"{kind}\"");
    if let Some(ord) = a.order {
        put!(s, " animate-order=\"{ord}\"");
    }
    match a.trigger {
        AnimationTrigger::OnClick => {}
        AnimationTrigger::WithPrevious => s.push_str(" animate-trigger=\"with-previous\""),
        AnimationTrigger::AfterPrevious => s.push_str(" animate-trigger=\"after-previous\""),
    }
    if a.delay_ms > 0 {
        put!(s, " animate-delay=\"{}ms\"", a.delay_ms);
    }
    if a.duration_ms != 400 {
        put!(s, " animate-duration=\"{}ms\"", a.duration_ms);
    }
    if let Some(dir) = a.direction {
        let d = match dir {
            Direction::Left => "left",
            Direction::Right => "right",
            Direction::Up => "up",
            Direction::Down => "down",
        };
        put!(s, " animate-dir=\"{d}\"");
    }
    s
}

pub(super) fn halign_name(a: HAlign) -> &'static str {
    match a {
        HAlign::Left => "left",
        HAlign::Center => "center",
        HAlign::Right => "right",
        HAlign::Justify => "justify",
    }
}

pub(super) fn valign_name(va: VAlign) -> &'static str {
    match va {
        VAlign::Top => "top",
        VAlign::Middle => "middle",
        VAlign::Bottom => "bottom",
    }
}

pub(super) fn css_font_weight(w: Weight) -> &'static str {
    match w {
        Weight::Bold => "bold",
        Weight::SemiBold => "600",
        Weight::Medium => "500",
        Weight::Light => "300",
        Weight::Regular => "normal",
    }
}
