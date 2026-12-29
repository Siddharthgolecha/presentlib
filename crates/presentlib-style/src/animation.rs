use std::cell::Cell;
use std::collections::HashMap;

use presentlib_ir::animation::{AnimationStep, IterationCount, RepeatUntil};

use crate::values::split_top_level_commas;

#[derive(Default)]
pub(crate) struct AnimationDeclarations(HashMap<&'static str, Vec<String>>);

const MAX_ANIMATION_VALUE_BYTES: usize = 512 * 1024;
const MAX_OBJECT_EFFECTS: usize = 256;
pub(crate) const ANIMATION_LIMIT: &str =
    "animation declarations exceed the deck animation byte limit";

pub(crate) struct AnimationBudget(Cell<Option<usize>>);

impl AnimationBudget {
    pub(crate) fn new() -> Self {
        Self(Cell::new(Some(
            presentlib_ir::security::limits().input_bytes as usize,
        )))
    }

    pub(crate) fn charge(&self, bytes: usize) -> Result<(), String> {
        let remaining = self
            .0
            .get()
            .and_then(|remaining| remaining.checked_sub(bytes));
        self.0.set(remaining);
        remaining.map(|_| ()).ok_or_else(|| ANIMATION_LIMIT.into())
    }

    pub(crate) fn exhausted(&self) -> bool {
        self.0.get().is_none()
    }
}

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
    "animation-sound",
];

impl AnimationDeclarations {
    pub(crate) fn handles(name: &str) -> bool {
        name == "animation"
            || PROPERTIES.contains(&name.strip_prefix("-presentlib-").unwrap_or(name))
    }

    pub(crate) fn unset(&mut self, name: &str) {
        if name == "animation" {
            self.0.clear();
        } else {
            let property = name.strip_prefix("-presentlib-").unwrap_or(name);
            self.0.remove(property);
        }
    }

    /// Expand each shorthand atomically, at the same cascade position as the declaration.
    pub(crate) fn apply(&mut self, name: &str, value: &str) -> Option<Result<(), String>> {
        if Self::handles(name) && value.len() > MAX_ANIMATION_VALUE_BYTES {
            return Some(Err(
                "animation declaration exceeds the per-value byte limit".into(),
            ));
        }
        if name == "animation" {
            return Some(self.apply_shorthand(value));
        }
        let normalized = name.strip_prefix("-presentlib-").unwrap_or(name);
        let property = *PROPERTIES.iter().find(|p| **p == normalized)?;
        let values = split_top_level_commas(value);
        if values.len() > MAX_OBJECT_EFFECTS {
            return Some(Err("animation declaration contains too many values".into()));
        }
        if property == "animation-sound"
            && values
                .iter()
                .any(|value| *value != "none" && crate::values::parse_css_url(value).is_none())
        {
            return Some(Err(
                "animation-sound expects a list of url(...) or none".into()
            ));
        }
        self.0
            .insert(property, values.into_iter().map(str::to_owned).collect());
        Some(Ok(()))
    }

    fn apply_shorthand(&mut self, value: &str) -> Result<(), String> {
        let entries = split_top_level_commas(value);
        if entries.len() > MAX_OBJECT_EFFECTS {
            return Err("animation shorthand contains too many effects".into());
        }
        let mut names = Vec::new();
        let mut durations = Vec::new();
        let mut delays = Vec::new();
        let mut iterations = Vec::new();
        for entry in entries {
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
        budget: &AnimationBudget,
    ) -> Result<Option<Vec<AnimationStep>>, String> {
        if let Some(sequence) = structured {
            if sequence.len() > MAX_ANIMATION_VALUE_BYTES {
                return Err("animate-sequence exceeds the per-value byte limit".into());
            }
            budget.charge(sequence.len())?;
            let mut steps: Vec<AnimationStep> = serde_json::from_str(sequence)
                .map_err(|error| format!("invalid animate-sequence: {error}"))?;
            if steps.len() > MAX_OBJECT_EFFECTS {
                return Err("animate-sequence contains too many effects".into());
            }
            for (index, step) in steps.iter_mut().enumerate() {
                if step.trigger.is_none() {
                    step.trigger = self
                        .value("animation-trigger", index)
                        .filter(|value| !matches!(*value, "none" | "auto"))
                        .map(str::to_owned);
                }
                budget.charge(step.storage_bytes())?;
            }
            return Ok(Some(steps));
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
            let step = self.step(effect, idx)?;
            budget.charge(step.storage_bytes())?;
            steps.push(step);
        }
        Ok(Some(steps))
    }

    fn value(&self, property: &str, index: usize) -> Option<&str> {
        self.0
            .get(property)
            .map(|values| values[index % values.len()].as_str())
    }

    fn step(&self, effect: &str, index: usize) -> Result<AnimationStep, String> {
        let value = |property| self.value(property, index);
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
        step.sound = value("animation-sound").and_then(crate::values::parse_css_url);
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
