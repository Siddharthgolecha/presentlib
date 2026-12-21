//! PowerPoint presets and the shared authoring model for object animation.

mod path;

use std::collections::BTreeMap;
use std::sync::OnceLock;

pub use path::MotionPath;
use serde::{Deserialize, Serialize};

use crate::{AnimationKind, AnimationTrigger, Direction};

const CATALOG: &str = include_str!("catalog.json");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PresetClass {
    #[serde(rename = "entr")]
    Entrance,
    #[serde(rename = "emph")]
    Emphasis,
    #[serde(rename = "exit")]
    Exit,
    #[serde(rename = "path")]
    Path,
    #[serde(rename = "mediacall")]
    Media,
}

impl PresetClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Entrance => "entr",
            Self::Emphasis => "emph",
            Self::Exit => "exit",
            Self::Path => "path",
            Self::Media => "mediacall",
        }
    }
}

/// A normalized PowerPoint behavior. Shape and timing IDs are assigned when writing a slide.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Behavior {
    pub tag: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attributes: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Self>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

impl Behavior {
    pub fn child(&self, tag: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.tag == tag)
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preset {
    pub name: String,
    #[serde(rename = "class")]
    pub class: PresetClass,
    pub id: u32,
    pub subtype: u32,
    pub duration_ms: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<String>,
    #[serde(default, skip_serializing)]
    default_direction: Option<String>,
    #[serde(default, skip_serializing)]
    default_option: Option<String>,
    pub timing: BTreeMap<String, String>,
    pub behaviors: Vec<Behavior>,
}

#[derive(Deserialize)]
struct Catalog {
    presets: Vec<Preset>,
}

pub fn presets() -> &'static [Preset] {
    static PRESETS: OnceLock<Result<Catalog, serde_json::Error>> = OnceLock::new();
    PRESETS
        .get_or_init(|| serde_json::from_str(CATALOG))
        .as_ref()
        .map_or(&[], |catalog| catalog.presets.as_slice())
}

pub fn preset(name: &str) -> Option<&'static Preset> {
    let name = match name {
        "motion-path-custom" => "motion-path-right",
        "entrance-fly-in" => "entrance-fly",
        "exit-fly-out" => "exit-fly",
        "emphasis-flash-bulb" => "emphasis-pulse",
        "emphasis-grow" => "emphasis-grow-shrink",
        other => other,
    };
    presets()
        .iter()
        .find(|preset| preset.name == name && preset.direction.is_none() && preset.option.is_none())
}

pub fn preset_for(step: &AnimationStep) -> Option<&'static Preset> {
    let default = preset(&step.effect)?;
    if step.direction.is_none() && step.option.is_none() {
        return Some(default);
    }
    let direction = step
        .direction
        .as_deref()
        .map(|value| value.trim_start_matches("from-").trim_start_matches("to-"));
    let option = step.option.as_deref();
    let find = |direction, option| {
        presets().iter().find(|preset| {
            preset.name == default.name
                && preset.direction.as_deref() == direction
                && preset.option.as_deref() == option
        })
    };
    find(direction, option)
        .or_else(|| {
            find(
                direction.or(default.default_direction.as_deref()),
                option.or(default.default_option.as_deref()),
            )
        })
        .or_else(|| {
            if default.has_independent_direction() && find(direction, None).is_some() {
                find(None, option)
            } else {
                None
            }
        })
        .or(Some(default))
}

impl Preset {
    pub fn has_independent_direction(&self) -> bool {
        matches!(self.name.as_str(), "emphasis-spin" | "emphasis-grow-shrink")
    }
}

pub fn native_preset(class: &str, id: u32, subtype: u32) -> Option<&'static Preset> {
    native_presets(class, id, subtype).next()
}

pub fn native_presets(
    class: &str,
    id: u32,
    subtype: u32,
) -> impl Iterator<Item = &'static Preset> + '_ {
    presets().iter().filter(move |preset| {
        preset.class.as_str() == class && preset.id == id && preset.subtype == subtype
    })
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum IterationCount {
    Finite(f32),
    Unbounded(RepeatUntil),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RepeatUntil {
    Infinite,
    NextClick,
    SlideEnd,
}

#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimationStep {
    pub effect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub order: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delay_ms: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trigger: Option<String>,
    /// Keeps a sequence of effects on different objects bound to the same shape click.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interactive_group: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paragraph: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build_group: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iterations: Option<IterationCount>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat_until: Option<RepeatUntil>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<AnimationOptions>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnimationOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Rotation in degrees, scale in percent, and opacity in percent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amount: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locked: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reverse_path: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub animate_background: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_reverse: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rewind: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smooth_start: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smooth_end: Option<f32>,
}

impl AnimationStep {
    /// Bytes charged for an owned animation step, including its variable-length fields.
    pub fn storage_bytes(&self) -> usize {
        let text_bytes: usize = [
            Some(self.effect.as_str()),
            self.trigger.as_deref(),
            self.direction.as_deref(),
            self.option.as_deref(),
            self.build.as_deref(),
            self.after.as_deref(),
            self.path.as_deref(),
            self.sound.as_deref(),
            self.options
                .as_ref()
                .and_then(|options| options.color.as_deref()),
        ]
        .into_iter()
        .flatten()
        .map(str::len)
        .sum();
        size_of::<Self>() + text_bytes
    }

    pub fn new(effect: impl Into<String>) -> Self {
        Self {
            effect: effect.into(),
            order: None,
            duration_ms: None,
            delay_ms: None,
            trigger: None,
            interactive_group: None,
            direction: None,
            option: None,
            build: None,
            paragraph: None,
            background: None,
            build_group: None,
            after: None,
            iterations: None,
            repeat_until: None,
            path: None,
            sound: None,
            options: None,
        }
    }

    pub fn duration(&self, preset: &Preset) -> u32 {
        self.duration_ms.unwrap_or(preset.duration_ms)
    }

    pub fn preset_key(&self) -> String {
        let mut key = self.effect.clone();
        if let Some(direction) = &self.direction {
            key.push('/');
            key.push_str(direction);
        }
        if let Some(option) = &self.option {
            key.push('#');
            key.push_str(option);
        }
        key
    }

    pub fn repeat(&self) -> IterationCount {
        self.repeat_until
            .map(IterationCount::Unbounded)
            .or_else(|| self.iterations.clone())
            .unwrap_or(IterationCount::Finite(1.0))
    }

    /// Milliseconds from the start of this step's block to the end of its last iteration: the
    /// delay plus the duration times the repeat count, doubled by auto-reverse. Unbounded repeats
    /// count once, because they run until a click or the end of the slide.
    pub fn elapsed_ms(&self, preset: &Preset) -> u32 {
        let count = match self.repeat() {
            IterationCount::Finite(count) => f64::from(count),
            IterationCount::Unbounded(_) => 1.0,
        };
        let reverse = if self
            .options
            .as_ref()
            .is_some_and(|options| options.auto_reverse == Some(true))
        {
            2.0
        } else {
            1.0
        };
        self.delay_ms
            .unwrap_or(0)
            .saturating_add((f64::from(self.duration(preset)) * count * reverse) as u32)
    }

    /// Signed degrees for the Spin preset.
    pub fn rotation_amount(&self, captured: f64) -> f64 {
        let amount = self
            .options
            .as_ref()
            .and_then(|options| options.amount)
            .unwrap_or(captured);
        match self.direction.as_deref() {
            Some("clockwise") => amount.abs(),
            Some("counterclockwise") => -amount.abs(),
            _ => amount,
        }
    }

    /// Percent scale for a Grow/Shrink axis.
    pub fn scale_amount(&self, axis: &str, captured: f64) -> f64 {
        match (self.direction.as_deref(), axis) {
            (Some("horizontal"), "y") | (Some("vertical"), "x") => 100.0,
            _ => self
                .options
                .as_ref()
                .and_then(|options| options.amount)
                .unwrap_or(captured),
        }
    }
}

impl From<crate::Animation> for AnimationStep {
    fn from(animation: crate::Animation) -> Self {
        let effect = match animation.kind {
            AnimationKind::Appear => "entrance-appear",
            AnimationKind::Fade => "entrance-fade",
            AnimationKind::FlyIn => "entrance-fly",
            AnimationKind::Wipe => "entrance-wipe",
            AnimationKind::Zoom => "entrance-zoom",
            AnimationKind::FloatIn => "entrance-float-in",
            AnimationKind::Split => "entrance-split",
            AnimationKind::FadeOut => "exit-fade",
            AnimationKind::FlyOut => "exit-fly",
            AnimationKind::BlindsIn => "entrance-blinds",
            AnimationKind::Disappear => "exit-appear",
            AnimationKind::Pulse => "emphasis-pulse",
            AnimationKind::Grow => "emphasis-grow-shrink",
        };
        let mut step = Self::new(effect);
        step.order = animation.order;
        step.delay_ms = Some(animation.delay_ms);
        step.duration_ms = Some(animation.duration_ms);
        step.trigger = Some(
            match animation.trigger {
                AnimationTrigger::OnClick => "on-click",
                AnimationTrigger::WithPrevious => "with-previous",
                AnimationTrigger::AfterPrevious => "after-previous",
            }
            .into(),
        );
        let direction = animation.direction.or(match animation.kind {
            AnimationKind::Wipe => Some(Direction::Left),
            AnimationKind::FlyIn | AnimationKind::FlyOut => Some(Direction::Down),
            _ => None,
        });
        step.direction = direction.map(|direction| {
            match direction {
                Direction::Left => "left",
                Direction::Right => "right",
                Direction::Up => "up",
                Direction::Down => "down",
            }
            .into()
        });
        if matches!(animation.kind, AnimationKind::Grow) {
            step.options = Some(AnimationOptions {
                amount: Some(120.0),
                ..AnimationOptions::default()
            });
        }
        if animation.kind == AnimationKind::Grow {
            step.options = Some(AnimationOptions {
                amount: Some(120.0),
                ..AnimationOptions::default()
            });
        }
        step
    }
}
