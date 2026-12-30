//! Resolve animation targets and click groups against a laid-out slide.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use presentlib_ir::animation::{self, AnimationStep, IterationCount, MotionPath, PresetClass};
use presentlib_ir::{ChartKind, Diagnostic, DiagnosticLevel, NodeKind};
use presentlib_style::Display;
use serde::{Deserialize, Serialize};

use crate::{LayoutNode, Rect};

const MAX_SLIDE_EFFECTS: usize = 4096;
const TIMELINE_LIMIT: &str = "expanded animations exceed the timeline limit";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub targets: BTreeMap<u32, Rect>,
    pub entry: Vec<Effect>,
    pub clicks: Vec<Vec<Effect>>,
    pub interactive: Vec<InteractiveGroup>,
    #[serde(default)]
    pub legacy_only: bool,
}

impl Timeline {
    pub fn is_empty(&self) -> bool {
        self.entry.is_empty() && self.clicks.is_empty() && self.interactive.is_empty()
    }

    pub fn effects(&self) -> impl Iterator<Item = &Effect> {
        self.entry
            .iter()
            .chain(self.clicks.iter().flatten())
            .chain(self.interactive.iter().flat_map(|group| &group.effects))
    }

    /// When the last finite effect of the automatic chain ends, in milliseconds after the
    /// incoming transition, or `None` when nothing finite runs without a click. Effects that
    /// repeat without a count are left out, since they are meant to run until the slide ends.
    ///
    /// Uses the blocks the PPTX writer builds: an `after-previous` effect starts once the
    /// longest effect of the block before it has finished.
    pub fn automatic_end_ms(&self) -> Option<u32> {
        let mut offset = 0u32;
        let mut block = 0u32;
        let mut end: Option<u32> = None;
        for (index, effect) in self.entry.iter().enumerate() {
            let Some(preset) = animation::preset_for(&effect.authored) else {
                continue;
            };
            if index > 0 && effect.authored.trigger.as_deref() == Some("after-previous") {
                offset = offset.saturating_add(block);
                block = 0;
            }
            let elapsed = effect.elapsed_ms(preset);
            block = block.max(elapsed);
            if matches!(effect.authored.repeat(), IterationCount::Finite(_)) {
                let finish = offset.saturating_add(elapsed);
                end = Some(end.map_or(finish, |end| end.max(finish)));
            }
        }
        end
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractiveGroup {
    pub trigger: u32,
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Effect {
    pub target: u32,
    pub paragraph: Option<usize>,
    pub authored: AnimationStep,
    #[serde(skip)]
    pub text_build: Option<TextBuild>,
    /// The parts of a chart build (`series`, `category`, `series-element` or
    /// `category-element`) in play order. Each part plays for the step's duration, starting
    /// when the part before it ends; empty for every other effect.
    #[serde(skip)]
    pub chart_parts: Vec<ChartPart>,
}

impl Effect {
    /// When the effect ends, counted from its block's start, including every part of a
    /// chart build.
    pub fn elapsed_ms(&self, preset: &animation::Preset) -> u32 {
        let later_parts = self.chart_parts.len().saturating_sub(1) as u32;
        self.authored
            .elapsed_ms(preset)
            .saturating_add(self.authored.duration(preset).saturating_mul(later_parts))
    }
}

/// One step of a chart that builds in parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChartPart {
    Series(usize),
    Category(usize),
    /// One data point, for builds by series element or by category element.
    Point {
        series: usize,
        category: usize,
    },
}

#[derive(Debug, Clone)]
pub struct TextBuild {
    pub group: usize,
    pub animate_background: bool,
}

struct Pending<'a> {
    target: u32,
    node: &'a LayoutNode,
    authored: AnimationStep,
    legacy_group: Option<&'a str>,
    legacy: bool,
}

#[derive(Clone, Copy)]
enum Chain {
    Entry,
    Click(usize),
    Interactive(usize),
}

enum Trigger<'a> {
    Click,
    WithPrevious,
    AfterPrevious,
    Shape(&'a str),
}

fn trigger(source: Option<&str>) -> Option<Trigger<'_>> {
    Some(match source.unwrap_or("on-click") {
        "on-click" => Trigger::Click,
        "with-previous" => Trigger::WithPrevious,
        "after-previous" => Trigger::AfterPrevious,
        value => Trigger::Shape(
            value
                .strip_prefix("click(#")?
                .strip_suffix(')')
                .filter(|target| !target.is_empty())?,
        ),
    })
}

/// The shared ID space is document preorder, independent of each renderer's paint order.
pub fn target_nodes(root: &LayoutNode) -> Vec<(u32, &LayoutNode)> {
    fn visit<'a>(node: &'a LayoutNode, nodes: &mut Vec<(u32, &'a LayoutNode)>) {
        if node.style.display != Display::None {
            nodes.push((nodes.len() as u32 + 1, node));
            for child in &node.children {
                visit(child, nodes);
            }
        }
    }
    let mut nodes = Vec::new();
    for child in &root.children {
        visit(child, &mut nodes);
    }
    nodes
}

fn targetable(node: &LayoutNode, legacy: bool) -> bool {
    if node.node.hidden {
        return false;
    }
    match node.node.kind {
        NodeKind::Spacer => false,
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Box { .. }
        | NodeKind::Diagram { .. } => {
            node.node.grouped || ((legacy || node.children.is_empty()) && has_decoration(node))
        }
        _ => true,
    }
}

fn has_decoration(node: &LayoutNode) -> bool {
    node.style.background.is_some()
        || node.style.background_image.is_some()
        || node.style.resolved_borders().has_any()
}

fn pending(target: u32, node: &LayoutNode) -> impl Iterator<Item = Pending<'_>> {
    let authored = node
        .style
        .animations
        .iter()
        .flatten()
        .map(move |step| Pending {
            target,
            node,
            authored: step.clone(),
            legacy_group: None,
            legacy: false,
        });
    let legacy = node
        .node
        .animate
        .filter(|_| node.style.animations.is_none())
        .map(|animation| {
            let mut authored = AnimationStep::from(animation);
            authored.build = node.node.attrs.get("animate-by").cloned();
            Pending {
                target,
                node,
                authored,
                legacy_group: node.node.attrs.get("animate-group").map(String::as_str),
                legacy: true,
            }
        });
    authored.chain(legacy)
}

pub(crate) fn compile(
    root: &LayoutNode,
    slide: usize,
    diagnostics: &mut Vec<Diagnostic>,
    remaining_bytes: &mut usize,
    audio: &mut crate::audio::Validation<'_>,
) -> Timeline {
    let nodes = target_nodes(root);
    let mut named_targets = HashMap::new();
    let legacy_only = nodes
        .iter()
        .all(|(_, node)| node.style.animations.is_none());
    for &(target, node) in &nodes {
        if let Some(name) = node.node.id.as_deref() {
            named_targets
                .entry(name)
                .and_modify(|value| *value = None)
                .or_insert_with(|| targetable(node, false).then_some(target));
        }
    }
    let mut steps: Vec<_> = nodes
        .iter()
        .flat_map(|&(id, node)| pending(id, node))
        .take(MAX_SLIDE_EFFECTS + 1)
        .collect();
    if steps.len() > MAX_SLIDE_EFFECTS {
        diagnostics.push(timeline_limit(slide));
        return Timeline::default();
    }
    steps.sort_by_key(|step| {
        (
            step.authored.order.is_none(),
            step.authored.order.unwrap_or(0),
        )
    });
    let mut builder = TimelineBuilder {
        timeline: Timeline {
            legacy_only,
            ..Timeline::default()
        },
        main_chain: Chain::Entry,
        interactive_by_target: HashMap::new(),
        interactive_groups: HashMap::new(),
        legacy_clicks: HashMap::new(),
        named_targets,
        remaining_effects: MAX_SLIDE_EFFECTS,
        remaining_bytes,
    };

    let mut imported_builds = HashMap::new();
    for (index, mut item) in steps.into_iter().enumerate() {
        audio.check(
            &mut item.authored.sound,
            presentlib_ir::audio::AudioUse::Cue,
            &item.node.node,
            item.node
                .style
                .audio_sources
                .as_deref()
                .and_then(|sources| sources.animation.as_ref()),
            slide,
            diagnostics,
        );
        let build_group = item.authored.build_group.map_or(index, |id| {
            *imported_builds.entry((item.target, id)).or_insert(index)
        });
        let (node, legacy) = (&item.node.node, item.legacy);
        match builder.append(item, build_group) {
            Err(AppendEffectError::TimelineLimit) => {
                diagnostics.push(timeline_limit(slide));
                return Timeline::default();
            }
            Err(AppendEffectError::Invalid(message)) if !legacy => {
                diagnostics.push(Diagnostic {
                    level: DiagnosticLevel::Warning,
                    slide: Some(slide),
                    node_id: node.id.clone(),
                    span: node.span,
                    message,
                });
            }
            Ok(()) | Err(AppendEffectError::Invalid(_)) => {}
        }
    }
    builder.finish(nodes)
}

fn timeline_limit(slide: usize) -> Diagnostic {
    Diagnostic {
        level: DiagnosticLevel::Error,
        slide: Some(slide),
        node_id: None,
        span: None,
        message: TIMELINE_LIMIT.into(),
    }
}

fn validate(item: &Pending<'_>) -> Result<usize, String> {
    let step = &item.authored;
    let Some(preset) = animation::preset(&step.effect) else {
        return Err(format!("unknown PowerPoint animation '{}'", step.effect));
    };
    if !targetable(item.node, item.legacy) {
        return Err("animation needs a native object or an explicit group".into());
    }
    if step.order == Some(0) && !item.legacy {
        return Err("animation order must be positive".into());
    }
    if !item.legacy {
        let selected = animation::preset_for(step);
        if let Some(direction) = &step.direction
            && selected.is_none_or(|preset| {
                preset.direction.is_none()
                    && !(preset.has_independent_direction() && preset.option.is_some())
            })
        {
            return Err(format!(
                "effect '{}' has no captured direction '{}'",
                step.effect, direction,
            ));
        }
        if let Some(option) = &step.option
            && selected.is_none_or(|preset| preset.option.is_none())
        {
            return Err(format!(
                "effect '{}' has no captured option '{}'",
                step.effect, option,
            ));
        }
    }
    if !matches!(
        step.after.as_deref(),
        None | Some("hide" | "hide-on-next-click")
    ) {
        return Err(format!(
            "unknown option for animation after-effect '{}'",
            step.after.as_deref().unwrap_or("")
        ));
    }
    if let Some(options) = &step.options {
        if let Some(color) = options.color.as_deref() {
            if presentlib_ir::Color::from_hex(color).is_none() {
                return Err("animation option color must be a hexadecimal color".into());
            }
            if !preset
                .behaviors
                .iter()
                .any(|behavior| behavior.tag == "p:animClr" && behavior.child("p:to").is_some())
            {
                return Err(format!("effect '{}' does not accept a color", step.effect));
            }
        }
        if let Some(amount) = options.amount {
            let valid = match preset.name.as_str() {
                "emphasis-spin" => amount.is_finite(),
                "emphasis-grow-shrink" => amount.is_finite() && amount >= 0.0,
                "emphasis-transparency" => (0.0..=100.0).contains(&amount),
                _ => false,
            };
            if !valid {
                return Err(format!("invalid amount for effect '{}'", step.effect));
            }
        }
        if (options.locked.is_some() || options.reverse_path.is_some())
            && preset.class != PresetClass::Path
        {
            return Err("locked and reversePath apply to motion paths".into());
        }
        let a = options.smooth_start.unwrap_or(0.0);
        let d = options.smooth_end.unwrap_or(0.0);
        if !(0.0..=100.0).contains(&a) || !(0.0..=100.0).contains(&d) || a + d > 100.0 {
            return Err(
                "animation smooth-start and smooth-end must total at most 100 percent".into(),
            );
        }
    }
    match step.repeat() {
        IterationCount::Finite(n) if !n.is_finite() || n < 0.0 => {
            return Err("animation iteration count must be finite and nonnegative".into());
        }
        _ => {}
    }
    if step
        .path
        .as_deref()
        .is_some_and(|path| preset.class != PresetClass::Path || MotionPath::parse(path).is_none())
        || (step.effect == "motion-path-custom" && step.path.is_none())
    {
        return Err("motion path animation requires valid SVG path data in CSS pixels".into());
    }
    if preset.class == PresetClass::Media && !matches!(item.node.node.kind, NodeKind::Media { .. })
    {
        return Err("playback commands require an audio or video target".into());
    }

    let build = step.build.as_deref();
    if !valid_build(build, &item.node.node.kind) {
        return Err(format!(
            "animation build '{}' is invalid for this target",
            build.unwrap_or("")
        ));
    }
    let total_paragraphs = paragraph_count(&item.node.node.kind);
    if step.paragraph.is_some_and(|p| p >= total_paragraphs) {
        return Err("animation paragraph is outside the target's text".into());
    }
    if step.background == Some(true)
        && (total_paragraphs == 0
            || step.paragraph.is_some()
            || !matches!(build, Some("paragraph" | "all-at-once")))
    {
        return Err("animation background requires a text build without a paragraph index".into());
    }
    Ok(total_paragraphs)
}

enum AppendEffectError {
    Invalid(String),
    TimelineLimit,
}

struct TimelineBuilder<'a> {
    timeline: Timeline,
    main_chain: Chain,
    interactive_by_target: HashMap<u32, usize>,
    interactive_groups: HashMap<u32, usize>,
    legacy_clicks: HashMap<&'a str, usize>,
    named_targets: HashMap<&'a str, Option<u32>>,
    remaining_effects: usize,
    remaining_bytes: &'a mut usize,
}

impl<'a> TimelineBuilder<'a> {
    fn append(
        &mut self,
        mut item: Pending<'a>,
        build_group: usize,
    ) -> Result<(), AppendEffectError> {
        if matches!(item.authored.repeat(), IterationCount::Finite(0.0)) {
            return Ok(());
        }
        let paragraphs = validate(&item).map_err(AppendEffectError::Invalid)?;
        let mut chain = self
            .select_chain(&mut item)
            .map_err(AppendEffectError::Invalid)?;
        let target = item.target;
        let by_paragraph = item.authored.build.as_deref() == Some("paragraph");
        for (index, mut effect) in self
            .expand_effect(item, paragraphs, build_group)?
            .into_iter()
            .enumerate()
        {
            let separate_paragraphs = by_paragraph && !matches!(chain, Chain::Interactive(_));
            if effect.text_build.is_some()
                && if separate_paragraphs {
                    effect.authored.background == Some(true)
                } else {
                    index > 0
                }
            {
                effect.authored.sound = None;
            }
            if index > 0 {
                let trigger = if by_paragraph && !matches!(chain, Chain::Interactive(_)) {
                    chain = self.new_click();
                    "on-click"
                } else {
                    "with-previous"
                };
                effect.authored.trigger = Some(trigger.into());
            }
            let effects = match chain {
                Chain::Entry => &mut self.timeline.entry,
                Chain::Click(index) => &mut self.timeline.clicks[index],
                Chain::Interactive(index) => &mut self.timeline.interactive[index].effects,
            };
            effects.push(effect);
        }
        match chain {
            Chain::Interactive(index) => {
                self.interactive_by_target.insert(target, index);
            }
            chain => {
                self.main_chain = chain;
                self.interactive_by_target.remove(&target);
            }
        }
        Ok(())
    }

    fn expand_effect(
        &mut self,
        mut item: Pending<'_>,
        count: usize,
        build_group: usize,
    ) -> Result<Vec<Effect>, AppendEffectError> {
        let build = item.authored.build.as_deref();
        let text_build =
            (count > 0 && matches!(build, Some("paragraph" | "all-at-once"))).then(|| TextBuild {
                group: build_group,
                animate_background: item
                    .authored
                    .options
                    .as_ref()
                    .and_then(|options| options.animate_background)
                    .unwrap_or_else(|| !item.legacy && has_decoration(item.node)),
            });
        item.authored.background = (item.authored.background == Some(true)).then_some(true);
        let expanded = text_build
            .as_ref()
            .filter(|_| item.authored.paragraph.is_none() && item.authored.background.is_none());
        let copies = expanded.map_or(1, |build| count + usize::from(build.animate_background));
        let chart_parts = chart_parts(build, &item.node.node.kind);
        // A chart build is one effect here, but PowerPoint gets one effect per part plus the
        // chart background, so the parts count against the same budget.
        let charged = copies.max(chart_parts.len() + usize::from(!chart_parts.is_empty()));
        let step_bytes =
            size_of::<Effect>() - size_of::<AnimationStep>() + item.authored.storage_bytes();
        let bytes = step_bytes
            .saturating_mul(charged)
            .saturating_add(size_of::<ChartPart>().saturating_mul(chart_parts.len()));
        if charged > self.remaining_effects || bytes > *self.remaining_bytes {
            return Err(AppendEffectError::TimelineLimit);
        }
        self.remaining_effects -= charged;
        *self.remaining_bytes -= bytes;
        let expand = expanded.map(|build| build.animate_background);
        let effect = Effect {
            target: item.target,
            paragraph: item.authored.paragraph,
            authored: item.authored,
            text_build,
            chart_parts,
        };
        let Some(animate_background) = expand else {
            return Ok(vec![effect]);
        };
        let mut parts = Vec::with_capacity(copies);
        if animate_background {
            let mut background = effect.clone();
            background.authored.background = Some(true);
            parts.push(background);
        }
        parts.extend((0..count).map(|index| Effect {
            paragraph: Some(index),
            ..effect.clone()
        }));
        Ok(parts)
    }

    fn select_chain(&mut self, item: &mut Pending<'a>) -> Result<Chain, String> {
        let source = item.authored.trigger.as_deref();
        let trigger = trigger(source)
            .ok_or_else(|| format!("invalid animation trigger '{}'", source.unwrap_or("")))?;
        if let Some(name) = item.legacy_group {
            if let Some(&index) = self.legacy_clicks.get(name) {
                item.authored.trigger = Some("with-previous".into());
                return Ok(Chain::Click(index));
            }
            self.legacy_clicks.insert(name, self.timeline.clicks.len());
            return Ok(self.new_click());
        }

        let group = item.authored.interactive_group;
        Ok(match trigger {
            Trigger::Click => self.new_click(),
            Trigger::Shape(name) => {
                let Some(id) = self.named_targets.get(name).copied().flatten() else {
                    return Err(format!(
                        "animation click target '#{name}' is missing, hidden or ambiguous"
                    ));
                };
                let index = self.timeline.interactive.len();
                self.timeline.interactive.push(InteractiveGroup {
                    trigger: id,
                    effects: Vec::new(),
                });
                if let Some(group) = group {
                    self.interactive_groups.insert(group, index);
                }
                Chain::Interactive(index)
            }
            Trigger::WithPrevious | Trigger::AfterPrevious if let Some(group) = group => {
                let index = self
                    .interactive_groups
                    .get(&group)
                    .copied()
                    .ok_or_else(|| {
                        format!("interactive animation group {group} has no shape click")
                    })?;
                Chain::Interactive(index)
            }
            Trigger::WithPrevious | Trigger::AfterPrevious
                if item.legacy && matches!(self.main_chain, Chain::Entry) =>
            {
                self.new_click()
            }
            Trigger::WithPrevious | Trigger::AfterPrevious => self
                .interactive_by_target
                .get(&item.target)
                .copied()
                .map_or(self.main_chain, Chain::Interactive),
        })
    }

    fn new_click(&mut self) -> Chain {
        let index = self.timeline.clicks.len();
        self.timeline.clicks.push(Vec::new());
        Chain::Click(index)
    }

    fn finish(mut self, nodes: Vec<(u32, &LayoutNode)>) -> Timeline {
        let used: BTreeSet<_> = self
            .timeline
            .effects()
            .map(|effect| effect.target)
            .chain(self.timeline.interactive.iter().map(|group| group.trigger))
            .collect();
        self.timeline.targets.extend(
            nodes
                .into_iter()
                .filter_map(|(id, node)| used.contains(&id).then_some((id, node.rect))),
        );
        self.timeline
    }
}

fn valid_build(build: Option<&str>, kind: &NodeKind) -> bool {
    match build {
        None | Some("all-at-once") => true,
        Some("paragraph" | "word" | "character") => matches!(
            kind,
            NodeKind::Text { .. }
                | NodeKind::Bullets { .. }
                | NodeKind::Shape { label: Some(_), .. }
        ),
        Some("series" | "category" | "series-element" | "category-element") => {
            matches!(kind, NodeKind::Chart(_))
        }
        Some("one-by-one" | "level" | "branch" | "level-one-by-one") => {
            matches!(kind, NodeKind::SmartArt(_))
        }
        _ => false,
    }
}

/// The parts a chart build plays, in order: each series, each category, or each point, taken
/// series by series or category by category.
fn chart_parts(build: Option<&str>, kind: &NodeKind) -> Vec<ChartPart> {
    let NodeKind::Chart(spec) = kind else {
        return Vec::new();
    };
    let series = spec.series.len();
    let categories = spec
        .series
        .iter()
        .map(|series| series.values.len())
        .max()
        .unwrap_or(0)
        .max(spec.categories.len());
    // PowerPoint builds a line or an area by its segments, so the first category has no step
    // of its own: it appears with the second.
    let first = usize::from(
        categories > 1
            && matches!(
                spec.kind,
                ChartKind::Line | ChartKind::Area | ChartKind::StackedArea
            ),
    );
    match build {
        Some("series") => (0..series).map(ChartPart::Series).collect(),
        Some("category") => (first..categories).map(ChartPart::Category).collect(),
        Some("series-element") => (0..series)
            .flat_map(|series| {
                (0..categories).map(move |category| ChartPart::Point { series, category })
            })
            .collect(),
        Some("category-element") => (0..categories)
            .flat_map(|category| {
                (0..series).map(move |series| ChartPart::Point { series, category })
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn paragraph_count(kind: &NodeKind) -> usize {
    fn bullets(items: &[presentlib_ir::BulletItem]) -> usize {
        items.iter().map(|item| 1 + bullets(&item.children)).sum()
    }
    match kind {
        NodeKind::Text { paragraphs, .. }
        | NodeKind::Shape {
            label: Some(paragraphs),
            ..
        } => paragraphs.len(),
        NodeKind::Bullets { items, .. } => bullets(items),
        _ => 0,
    }
}
