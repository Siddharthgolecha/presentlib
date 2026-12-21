//! Serialize the compiled timeline with native PowerPoint behavior records.

use std::collections::HashMap;

use presentlib_ir::Color;
use presentlib_ir::animation::{
    AnimationStep, Behavior, IterationCount, MotionPath, Preset, RepeatUntil, preset_for,
};
use presentlib_ir::units::OOXML_PCT_UNITS;
use presentlib_layout::LayoutSlide;
use presentlib_layout::animation::{ChartPart, Effect};
use presentlib_pptx_core::MediaTiming;
use presentlib_xml::El;

use super::audio::MusicTiming;
use super::{
    IdGen, cond_list, ctn, entry_conditions, media_nodes, media_plays, navigation_cond,
    target_part, target_shape,
};

pub(crate) fn timing(
    slide: &LayoutSlide,
    shapes: &HashMap<u32, u32>,
    companions: &HashMap<u32, Vec<u32>>,
    media: &[MediaTiming],
    music: Option<MusicTiming>,
    sounds: &HashMap<&str, Option<String>>,
) -> String {
    let mut writer = Writer {
        ids: IdGen(3),
        shapes,
        companions,
        sounds,
        width: slide.width_pt,
        height: slide.height_pt,
        builds: BuildList::default(),
    };
    let mut clicks = Vec::new();
    let plays = media_plays(media, music, &mut writer.ids);
    if let Some(entry) = writer.group(&slide.animations.entry, Start::Entry, plays) {
        clicks.push(entry);
    }
    clicks.extend(
        slide
            .animations
            .clicks
            .iter()
            .filter_map(|effects| writer.group(effects, Start::Click, Vec::new())),
    );
    let mut sequences = Vec::new();
    // PowerPoint omits the main sequence on trigger-only slides. An empty sequence stalls Mac movie export.
    if !clicks.is_empty() {
        sequences.push(
            El::new("p:seq")
                .attr("concurrent", 1)
                .attr("nextAc", "seek")
                .child(
                    ctn(2)
                        .attr("dur", "indefinite")
                        .attr("nodeType", "mainSeq")
                        .child(El::new("p:childTnLst").children(clicks)),
                )
                .child(navigation_cond("p:prevCondLst", "onPrev"))
                .child(navigation_cond("p:nextCondLst", "onNext")),
        );
    }
    for group in &slide.animations.interactive {
        if let Some(&shape) = shapes.get(&group.trigger) {
            let id = writer.ids.next();
            if let Some(effects) = writer.group(&group.effects, Start::Immediate, Vec::new()) {
                let click_condition = || {
                    El::new("p:cond")
                        .attr("evt", "onClick")
                        .attr("delay", "0")
                        .child(target_shape(shape, None))
                };
                sequences.push(
                    El::new("p:seq")
                        .attr("concurrent", 1)
                        .attr("nextAc", "seek")
                        .child(
                            ctn(id)
                                .attr("restart", "whenNotActive")
                                .attr("fill", "hold")
                                .attr("evtFilter", "cancelBubble")
                                .attr("nodeType", "interactiveSeq")
                                .child(El::new("p:stCondLst").child(click_condition()))
                                .child(
                                    El::new("p:endSync")
                                        .attr("evt", "end")
                                        .attr("delay", "0")
                                        .child(El::new("p:rtn").attr("val", "all")),
                                )
                                .child(El::new("p:childTnLst").child(effects)),
                        )
                        .child(El::new("p:nextCondLst").child(click_condition())),
                );
            }
        }
    }

    sequences.extend(media_nodes(media, &mut writer.ids));
    sequences.extend(music.map(|track| track.node(&mut writer.ids)));
    if sequences.is_empty() {
        return String::new();
    }
    let root = ctn(1)
        .attr("dur", "indefinite")
        .attr("restart", "never")
        .attr("nodeType", "tmRoot")
        .child(El::new("p:childTnLst").children(sequences));
    let tree = El::new("p:timing")
        .child(El::new("p:tnLst").child(El::new("p:par").child(root)))
        .child_opt(writer.builds.into_xml());
    format!("  {tree}\n")
}

enum Start {
    Entry,
    Click,
    Immediate,
}

struct Writer<'a> {
    ids: IdGen,
    shapes: &'a HashMap<u32, u32>,
    /// Extra shapes that play a target's whole-object effects with it.
    companions: &'a HashMap<u32, Vec<u32>>,
    sounds: &'a HashMap<&'a str, Option<String>>,
    width: f32,
    height: f32,
    builds: BuildList,
}

impl Writer<'_> {
    fn group(&mut self, effects: &[Effect], start: Start, mut block: Vec<El>) -> Option<El> {
        if effects.is_empty() && block.is_empty() {
            return None;
        }
        let outer_id = self.ids.next();
        let mut offsets = 0u32;
        let mut parallel_duration = 0u32;
        let mut blocks = Vec::new();
        for (index, effect) in effects.iter().enumerate() {
            let Some(spec) = preset_for(&effect.authored) else {
                continue;
            };
            let after = effect.authored.trigger.as_deref() == Some("after-previous") && index > 0;
            if after {
                blocks.push(self.block(offsets, std::mem::take(&mut block)));
                offsets = offsets.saturating_add(parallel_duration);
                parallel_duration = 0;
            }
            let node_type = if index == 0 && matches!(start, Start::Click | Start::Immediate) {
                "clickEffect"
            } else if after {
                "afterEffect"
            } else {
                "withEffect"
            };
            let effect_nodes = self.effect(effect, spec, node_type);
            if !effect_nodes.is_empty() {
                block.extend(effect_nodes);
                block.extend(self.companion_effects(effect, spec));
                parallel_duration = parallel_duration.max(effect.elapsed_ms(spec));
            }
        }
        if block.is_empty() && blocks.is_empty() {
            return None;
        }
        if !block.is_empty() {
            blocks.push(self.block(offsets, block));
        }
        let conditions = match start {
            Start::Entry => entry_conditions(),
            Start::Click => cond_list("p:stCondLst", "indefinite"),
            Start::Immediate => cond_list("p:stCondLst", "0"),
        };
        Some(
            El::new("p:par").child(
                ctn(outer_id)
                    .attr("fill", "hold")
                    .child(conditions)
                    .child(El::new("p:childTnLst").children(blocks)),
            ),
        )
    }

    fn block(&mut self, offset: u32, effects: Vec<El>) -> El {
        El::new("p:par").child(
            ctn(self.ids.next())
                .attr("fill", "hold")
                .child(cond_list("p:stCondLst", &offset.to_string()))
                .child(El::new("p:childTnLst").children(effects)),
        )
    }

    /// The effect's `<p:par>` nodes: one, or one per part of a chart build.
    fn effect(&mut self, effect: &Effect, spec: &Preset, node_type: &str) -> Vec<El> {
        let Some(&shape) = self.shapes.get(&effect.target) else {
            return Vec::new();
        };
        let group_id = self.builds.register(shape, effect);
        if effect.chart_parts.is_empty() {
            let target = if effect.authored.background == Some(true) {
                target_part(shape, Some(El::new("p:bg")))
            } else {
                target_shape(shape, effect.paragraph)
            };
            return vec![self.effect_on(
                group_id,
                &effect.authored,
                target,
                spec,
                node_type,
                effect.authored.sound.as_deref(),
            )];
        }
        // PowerPoint plays a chart build only from one effect per part. The chart background
        // (axes, gridlines and legend) enters with the first part, and each later part starts
        // when the one before it ends, as in the browser player.
        let in_category = effect.authored.build.as_deref() == Some("category-element");
        let duration = effect.authored.duration(spec);
        let start = effect.authored.delay_ms.unwrap_or(0);
        let background = chart_target(shape, -3, -3, "gridLegend");
        let mut nodes = vec![self.effect_on(
            group_id,
            &effect.authored,
            background,
            spec,
            node_type,
            effect.authored.sound.as_deref(),
        )];
        for (index, part) in effect.chart_parts.iter().enumerate() {
            // -4 stands for every series or every category, as PowerPoint writes it.
            let (series, category, step) = match *part {
                ChartPart::Series(series) => (series as i64, -4, "series"),
                ChartPart::Category(category) => (-4, category as i64, "category"),
                ChartPart::Point { series, category } => (
                    series as i64,
                    category as i64,
                    if in_category {
                        "ptInCategory"
                    } else {
                        "ptInSeries"
                    },
                ),
            };
            let mut authored = effect.authored.clone();
            authored.delay_ms = Some(start.saturating_add(duration.saturating_mul(index as u32)));
            let target = chart_target(shape, series, category, step);
            nodes.push(self.effect_on(group_id, &authored, target, spec, "withEffect", None));
        }
        nodes
    }

    /// The same effect on each of the target's companion shapes, starting with it. Paragraph,
    /// text-build, chart-build and background effects stay on the target.
    fn companion_effects(&mut self, effect: &Effect, spec: &Preset) -> Vec<El> {
        let whole_object = effect.paragraph.is_none()
            && effect.text_build.is_none()
            && effect.chart_parts.is_empty()
            && effect.authored.background != Some(true);
        let Some(companions) = self
            .shapes
            .get(&effect.target)
            .and_then(|shape| self.companions.get(shape))
            .filter(|_| whole_object)
        else {
            return Vec::new();
        };
        companions
            .clone()
            .into_iter()
            .map(|shape| {
                let group_id = self.builds.plain_group(shape);
                let target = target_shape(shape, None);
                self.effect_on(group_id, &effect.authored, target, spec, "withEffect", None)
            })
            .collect()
    }

    fn effect_on(
        &mut self,
        group_id: u32,
        step: &AnimationStep,
        target: El,
        spec: &Preset,
        node_type: &str,
        sound: Option<&str>,
    ) -> El {
        let id = self.ids.next();
        let mut writer = BehaviorWriter {
            ids: &mut self.ids,
            target,
            duration_scale: if spec.duration_ms == 0 {
                1.0
            } else {
                f64::from(step.duration(spec)) / f64::from(spec.duration_ms)
            },
            step,
            width: self.width,
            height: self.height,
        };
        let behaviors = writer.effect_behaviors(spec);
        let timing = effect_timing(id, group_id, node_type, step, spec);
        let cue = sound.and_then(|source| {
            let rid = self.sounds.get(source)?.as_deref()?;
            Some(super::audio::effect_sound(id, source, rid))
        });
        El::new("p:par").child(
            timing
                .child(El::new("p:childTnLst").children(behaviors))
                .child_opt(cue),
        )
    }
}

/// The target of one step of a chart build: a series, a category, a point or the background.
fn chart_target(shape: u32, series: i64, category: i64, step: &str) -> El {
    target_part(
        shape,
        Some(
            El::new("p:graphicEl").child(
                El::new("a:chart")
                    .attr("seriesIdx", series)
                    .attr("categoryIdx", category)
                    .attr("bldStep", step),
            ),
        ),
    )
}

fn effect_timing(id: u32, group: u32, node_type: &str, step: &AnimationStep, spec: &Preset) -> El {
    let preset_id = if step.effect == "motion-path-custom" {
        0
    } else {
        spec.id
    };
    let mut node = ctn(id)
        .attr("presetID", preset_id)
        .attr("presetClass", spec.class.as_str())
        .attr("presetSubtype", spec.subtype)
        .attr("grpId", group)
        .attr("nodeType", node_type);
    let options = step.options.as_ref();
    for (name, value) in &spec.timing {
        let overridden = options.is_some_and(|options| match name.as_str() {
            "fill" => options.rewind == Some(true),
            "accel" => options.smooth_start.is_some(),
            "decel" => options.smooth_end.is_some(),
            _ => false,
        });
        if !overridden {
            node = node.attr(name.clone(), value);
        }
    }
    if let Some(options) = options {
        node = node
            .attr_opt("autoRev", options.auto_reverse.map(u8::from))
            .attr_opt("fill", (options.rewind == Some(true)).then_some("remove"))
            .attr_opt("accel", options.smooth_start.map(percent))
            .attr_opt("decel", options.smooth_end.map(percent));
    }
    let repeat = step.repeat();
    match repeat {
        IterationCount::Finite(count) if count != 1.0 => {
            node = node.attr("repeatCount", (count * 1000.0).round() as u32);
        }
        IterationCount::Unbounded(_) => node = node.attr("repeatCount", "indefinite"),
        _ => {}
    }
    node = node.child(cond_list(
        "p:stCondLst",
        &step.delay_ms.unwrap_or(0).to_string(),
    ));
    if matches!(repeat, IterationCount::Unbounded(RepeatUntil::NextClick)) {
        node = node.child(navigation_cond("p:endCondLst", "onNext"));
    }
    if let Some(unit @ ("word" | "character")) = step.build.as_deref() {
        node = node.child(
            El::new("p:iterate")
                .attr("type", if unit == "word" { "wd" } else { "lt" })
                .child(El::new("p:tmPct").attr("val", 10_000)),
        );
    }
    node
}

fn percent(n: f32) -> u32 {
    (n.clamp(0.0, 100.0) * 1000.0).round() as u32
}

#[derive(Default)]
struct BuildList {
    entries: Vec<El>,
    next_group: HashMap<u32, u32>,
    text_groups: HashMap<(u32, usize), u32>,
}

impl BuildList {
    fn register(&mut self, shape: u32, effect: &Effect) -> u32 {
        let text_key = effect.text_build.as_ref().map(|build| (shape, build.group));
        if let Some(group) = text_key.and_then(|key| self.text_groups.get(&key)) {
            return *group;
        }
        let next = self.next_group.entry(shape).or_default();
        let group = *next;
        *next += 1;
        if let Some(key) = text_key {
            self.text_groups.insert(key, group);
        }
        if let Some(build) = build_entry(effect, shape, group) {
            self.entries.push(build);
        }
        group
    }

    /// The next build group of a shape that needs no build entry.
    fn plain_group(&mut self, shape: u32) -> u32 {
        let next = self.next_group.entry(shape).or_default();
        let group = *next;
        *next += 1;
        group
    }

    fn into_xml(self) -> Option<El> {
        (!self.entries.is_empty()).then(|| El::new("p:bldLst").children(self.entries))
    }
}

fn build_entry(effect: &Effect, shape: u32, group: u32) -> Option<El> {
    let build = effect.authored.build.as_deref()?;
    let e = |tag: &'static str| El::new(tag).attr("spid", shape).attr("grpId", group);
    Some(match build {
        "series" | "category" | "series-element" | "category-element" => {
            let mode = match build {
                "series" => "series",
                "category" => "category",
                "series-element" => "seriesEl",
                _ => "categoryEl",
            };
            e("p:bldGraphic")
                .child(El::new("p:bldSub").child(El::new("a:bldChart").attr("bld", mode)))
        }
        "one-by-one" | "level" | "level-one-by-one" => {
            let mode = match build {
                "one-by-one" => "one",
                "level" => "lvlAtOnce",
                _ => "lvlOne",
            };
            e("p:bldGraphic")
                .child(El::new("p:bldSub").child(El::new("a:bldDgm").attr("bld", mode)))
        }
        "branch" => e("p:bldDgm").attr("bld", "depthByBranch"),
        "paragraph" | "all-at-once" => {
            let text = effect.text_build.as_ref()?;
            e("p:bldP")
                .attr(
                    "build",
                    if build == "paragraph" {
                        "p"
                    } else {
                        "allAtOnce"
                    },
                )
                .attr_opt("animBg", text.animate_background.then_some(1))
        }
        "word" | "character" => e("p:bldP").attr("animBg", 0),
        _ => return None,
    })
}

struct BehaviorWriter<'a> {
    ids: &'a mut IdGen,
    target: El,
    duration_scale: f64,
    step: &'a AnimationStep,
    width: f32,
    height: f32,
}

impl BehaviorWriter<'_> {
    fn effect_behaviors(&mut self, spec: &Preset) -> Vec<El> {
        let mut behaviors: Vec<_> = spec.behaviors.iter().map(|node| self.write(node)).collect();
        let hide = match self.step.after.as_deref() {
            Some("hide") => Some(cond_list(
                "p:stCondLst",
                &self.step.duration(spec).to_string(),
            )),
            Some("hide-on-next-click") => Some(navigation_cond("p:stCondLst", "onNext")),
            _ => None,
        };
        if let Some(condition) = hide {
            behaviors.push(super::visibility_change(
                self.target.clone(),
                self.ids.next(),
                false,
                condition,
            ));
        }
        behaviors
    }

    fn write(&mut self, node: &Behavior) -> El {
        if node.tag == "p:tgtEl" {
            return self.target.clone();
        }

        let mut xml = if node.tag == "p:cTn" {
            ctn(self.ids.next())
        } else {
            El::new(node.tag.clone())
        };
        for (key, value) in &node.attributes {
            xml = xml.attr(key.clone(), self.attribute(node, key, value));
        }
        if let Some(text) = &node.text {
            xml = xml.text(text);
        }
        let needs_target = node.tag == "p:cBhvr" && node.child("p:tgtEl").is_none();
        for child in &node.children {
            xml = xml.child(self.write_child(&node.tag, child));
            if needs_target && child.tag == "p:cTn" {
                xml = xml.child(self.target.clone());
            }
        }
        xml
    }

    fn write_child(&mut self, parent: &str, child: &Behavior) -> El {
        if let Some(options) = &self.step.options {
            if self.step.effect == "emphasis-transparency"
                && child.tag == "p:to"
                && let Some(amount) = options.amount
            {
                return El::new("p:to").child(El::new("p:strVal").attr("val", amount / 100.0));
            }
            if parent == "p:to"
                && child.tag.starts_with("a:")
                && let Some(color) = options.color.as_deref().and_then(Color::from_hex)
            {
                return El::new("a:srgbClr").attr(
                    "val",
                    format!("{:02X}{:02X}{:02X}", color.r, color.g, color.b),
                );
            }
        }
        self.write(child)
    }

    fn attribute(&self, node: &Behavior, key: &str, value: &str) -> String {
        let scale_time = matches!(
            (node.tag.as_str(), key),
            ("p:cTn", "dur") | ("p:cond", "delay")
        );
        if scale_time && let Ok(ms) = value.parse::<u32>() {
            return if ms < 2 {
                ms
            } else {
                (f64::from(ms) * self.duration_scale).round().max(1.0) as u32
            }
            .to_string();
        }
        let opts = self.step.options.as_ref();
        match (node.tag.as_str(), key) {
            ("p:animMotion", "path") => {
                let reversed = opts.is_some_and(|options| options.reverse_path == Some(true));
                let path = self
                    .step
                    .path
                    .as_deref()
                    .and_then(MotionPath::parse)
                    .or_else(|| {
                        reversed
                            .then(|| MotionPath::from_native(value, self.width, self.height))
                            .flatten()
                    });
                match path {
                    Some(path) if reversed => path.reversed().native(self.width, self.height),
                    Some(path) => path.native(self.width, self.height),
                    None => value.to_owned(),
                }
            }
            ("p:animMotion", "pathEditMode") => opts
                .and_then(|o| o.locked)
                .map_or(value, |locked| if locked { "fixed" } else { "relative" })
                .into(),
            ("p:animRot", "by") if self.step.effect == "emphasis-spin" => {
                let degrees = value.parse::<f64>().unwrap_or_default() / 60000.0;
                (self.step.rotation_amount(degrees) * 60000.0)
                    .round()
                    .clamp(i32::MIN as f64, i32::MAX as f64)
                    .to_string()
            }
            ("p:by" | "p:to", "x" | "y")
                if matches!(
                    self.step.effect.as_str(),
                    "emphasis-grow-shrink" | "emphasis-grow"
                ) =>
            {
                let units = f64::from(OOXML_PCT_UNITS) / 100.0;
                let captured = value.parse::<f64>().unwrap_or_default() / units;
                (self.step.scale_amount(key, captured) * units)
                    .round()
                    .to_string()
            }
            ("p:animEffect", "prLst") if self.step.effect == "emphasis-transparency" => {
                opts.and_then(|o| o.amount).map_or_else(
                    || value.to_owned(),
                    |amount| format!("opacity: {}", amount / 100.0),
                )
            }
            _ => value.to_owned(),
        }
    }
}
