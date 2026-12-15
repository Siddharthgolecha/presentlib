use std::collections::HashMap;

use presentlib_ir::animation::{AnimationStep, IterationCount, RepeatUntil};

use crate::values::split_top_level_commas;

#[derive(Default)]
pub(crate) struct AnimationDeclarations(HashMap<&'static str, Vec<String>>);

const PROPERTIES: &[&str] = &[
    "animation-name",
    "animation-duration",
    "animation-delay",
    "animation-iteration-count",
    "animation-order",
    "animation-trigger",
    "animation-effect-direction",
    "animation-effect-option",
    "animation-build",
    "animation-after-effect",
    "animation-repeat-until",
    "animation-path",
];

impl AnimationDeclarations {
    /// Expand each shorthand atomically, at the same cascade position as the declaration.
    pub(crate) fn apply(&mut self, name: &str, value: &str) -> Option<Result<(), String>> {
        if name == "animation" {
            return Some(self.apply_shorthand(value));
        }
        let normalized = name.strip_prefix("-presentlib-").unwrap_or(name);
        let property = *PROPERTIES.iter().find(|p| **p == normalized)?;
        self.0.insert(
            property,
            split_top_level_commas(value)
                .into_iter()
                .map(str::to_owned)
                .collect(),
        );
        Some(Ok(()))
    }

    fn apply_shorthand(&mut self, value: &str) -> Result<(), String> {
        let mut names = Vec::new();
        let mut durations = Vec::new();
        let mut delays = Vec::new();
        let mut iterations = Vec::new();
        for entry in split_top_level_commas(value) {
            let mut name = None;
            let mut times = Vec::new();
            let mut count = None;
            for token in entry.split_whitespace() {
                if time(token).is_some() && times.len() < 2 {
                    times.push(token);
                } else if count.is_none() && iteration(token).is_some() {
                    count = Some(token);
                } else if name.is_none() && (token.starts_with("pptx-") || token == "none") {
                    name = Some(token);
                } else {
                    return Err(format!("unsupported animation shorthand value '{token}'"));
                }
            }
            names.push(name.unwrap_or("none").to_owned());
            durations.push(times.first().copied().unwrap_or("auto").to_owned());
            delays.push(times.get(1).copied().unwrap_or("0s").to_owned());
            iterations.push(count.unwrap_or("1").to_owned());
        }
        self.0.insert("animation-name", names);
        self.0.insert("animation-duration", durations);
        self.0.insert("animation-delay", delays);
        self.0.insert("animation-iteration-count", iterations);
        Ok(())
    }

    pub(crate) fn resolve(
        &self,
        structured: Option<&String>,
    ) -> Result<Option<Vec<AnimationStep>>, String> {
        if let Some(sequence) = structured {
            return serde_json::from_str(sequence)
                .map(Some)
                .map_err(|error| format!("invalid animate-sequence: {error}"));
        }
        let Some(names) = self.0.get("animation-name") else {
            return Ok(None);
        };
        let mut steps = Vec::new();
        for (idx, name) in names.iter().enumerate() {
            if name == "none" {
                continue;
            }
            let Some(effect) = name.strip_prefix("pptx-") else {
                return Err(format!("animation-name '{name}' must name a pptx- preset"));
            };
            steps.push(self.step(effect, idx)?);
        }
        Ok(Some(steps))
    }

    fn step(&self, effect: &str, index: usize) -> Result<AnimationStep, String> {
        let value = |property| {
            self.0
                .get(property)
                .map(|values| values[index % values.len()].as_str())
        };
        let read_time = |property| match value(property) {
            None | Some("auto") => Ok(None),
            Some(raw) => time(raw)
                .map(Some)
                .ok_or_else(|| format!("invalid {property} '{raw}'")),
        };
        let text = |property| {
            value(property)
                .filter(|value| !matches!(*value, "none" | "auto"))
                .map(str::to_owned)
        };
        let mut step = AnimationStep::new(effect);
        step.duration_ms = read_time("animation-duration")?;
        step.delay_ms = read_time("animation-delay")?;
        step.order = text("animation-order")
            .map(|v| {
                v.parse::<u32>()
                    .map_err(|_| format!("invalid animation-order '{v}'"))
            })
            .transpose()?;
        step.trigger = text("animation-trigger");
        step.direction = text("animation-effect-direction");
        step.option = text("animation-effect-option");
        step.build = text("animation-build");
        step.after = text("animation-after-effect");
        step.iterations = value("animation-iteration-count")
            .map(|value| {
                iteration(value)
                    .ok_or_else(|| format!("invalid animation-iteration-count '{value}'"))
            })
            .transpose()?;
        step.repeat_until = text("animation-repeat-until")
            .map(|value| match value.as_str() {
                "next-click" => Ok(RepeatUntil::NextClick),
                "slide-end" => Ok(RepeatUntil::SlideEnd),
                _ => Err(format!("invalid animation-repeat-until '{value}'")),
            })
            .transpose()?;
        step.path = text("animation-path")
            .map(|value| path(&value).ok_or_else(|| format!("invalid animation-path '{value}'")))
            .transpose()?;
        Ok(step)
    }
}

fn time(value: &str) -> Option<u32> {
    let (value, scale) = if let Some(ms) = value.strip_suffix("ms") {
        (ms, 1.0)
    } else {
        (value.strip_suffix('s')?, 1000.0)
    };
    let ms = value.parse::<f64>().ok()? * scale;
    (ms.is_finite() && ms >= 0.0 && ms <= f64::from(u32::MAX)).then(|| ms.round() as u32)
}

fn iteration(value: &str) -> Option<IterationCount> {
    if value == "infinite" {
        return Some(IterationCount::Unbounded(RepeatUntil::Infinite));
    }
    let count = value.parse::<f32>().ok()?;
    (count.is_finite() && count >= 0.0).then_some(IterationCount::Finite(count))
}

fn path(value: &str) -> Option<String> {
    let source = value.strip_prefix("path(")?.strip_suffix(')')?.trim();
    let quote @ ('"' | '\'') = source.chars().next()? else {
        return None;
    };
    Some(source.strip_prefix(quote)?.strip_suffix(quote)?.to_owned())
}
