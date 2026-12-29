//! Compare effect fields and resolve target identity independently of shape-tree order.
use std::collections::{BTreeMap, BTreeSet};

use roxmltree::{Document, Node};
use serde::Serialize;

use super::package::{animation_nodes, animation_targets};

const MAX_TARGET_DRIFT_PT: f64 = 5.0;

#[derive(Debug, PartialEq)]
enum Value {
    Text(String),
    Target(String),
}

type Effect = BTreeMap<String, Value>;

struct Target {
    label: String,
    bounds: [f64; 4],
    source: Option<String>,
}

pub(super) struct SlideAnimations {
    effects: Vec<Effect>,
    targets: BTreeMap<String, Target>,
}

#[derive(Serialize)]
pub(super) struct Comparison {
    slide: usize,
    effect_count: usize,
    rebuilt_effect_count: Option<usize>,
    pub(super) preserved: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    differences: Vec<Difference>,
}

#[derive(Serialize)]
struct Difference {
    effect: usize,
    field: String,
    emitted: Option<String>,
    rebuilt: Option<String>,
}

impl Comparison {
    pub(super) fn print(&self) {
        let status = match self.preserved {
            Some(true) => "preserved",
            Some(false) => "changed",
            None => "rebuild unavailable",
        };
        println!("Slide {} animation timeline {status}", self.slide);
        for change in &self.differences {
            println!(
                "  Effect {} {}: {} -> {}",
                change.effect,
                change.field,
                change.emitted.as_deref().unwrap_or("(missing)"),
                change.rebuilt.as_deref().unwrap_or("(missing)")
            );
        }
    }
}

pub(super) fn scan(doc: &Document<'_>) -> Option<SlideAnimations> {
    let effects: Vec<_> = animation_nodes(doc).collect();
    if effects.is_empty() {
        return None;
    }
    let labels = animation_targets(doc);
    let mut targets = BTreeMap::new();
    for props in doc.descendants().filter(|node| node.has_tag_name("cNvPr")) {
        if let Some(id) = props.attribute("id")
            && let Some((label, _)) = labels.get(id)
            && let Some(shape) = props.parent().and_then(|parent| parent.parent())
        {
            targets.insert(
                id.into(),
                Target {
                    label: label.clone(),
                    bounds: slide_bounds(shape),
                    source: props
                        .attribute("name")
                        .and_then(|name| name.strip_prefix("shape-"))
                        .filter(|id| id.parse::<u32>().is_ok())
                        .map(str::to_owned),
                },
            );
        }
    }
    let builds: BTreeMap<_, _> = doc
        .descendants()
        .find(|node| node.has_tag_name("bldLst"))
        .into_iter()
        .flat_map(|builds| builds.children().filter(Node::is_element))
        .filter_map(|build| Some(((build.attribute("spid")?, build.attribute("grpId")?), build)))
        .collect();
    let effects = effects
        .into_iter()
        .map(|effect| {
            let mut fields = BTreeMap::new();
            if let Some(sequence) = effect
                .ancestors()
                .find(|node| node.attribute("nodeType") == Some("interactiveSeq"))
                && let Some(trigger) = child(sequence, "stCondLst").and_then(|conditions| {
                    conditions
                        .descendants()
                        .find(|tag| tag.has_tag_name("spTgt"))?
                        .attribute("spid")
                })
            {
                fields.insert("trigger".into(), Value::Target(trigger.into()));
            }
            collect_fields(effect, "/cTn", &mut fields);
            if let Some(shape) = effect.descendants().find_map(|node| node.attribute("spid"))
                && let Some(group) = effect.attribute("grpId")
                && let Some(&build) = builds.get(&(shape, group))
            {
                collect_fields(
                    build,
                    &format!("/build/{}", build.tag_name().name()),
                    &mut fields,
                );
            }
            fields
        })
        .collect();
    Some(SlideAnimations { effects, targets })
}

fn child<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    node.children().find(|child| child.has_tag_name(name))
}

fn collect_fields(node: Node<'_, '_>, path: &str, fields: &mut Effect) {
    fields.insert(path.into(), Value::Text(node.tag_name().name().into()));
    for attr in node.attributes() {
        let name = attr.name();
        if matches!(name, "id" | "grpId")
            || (node.has_tag_name("sndTgt") && matches!(name, "embed" | "name"))
        {
            continue;
        }
        let value = if name == "spid" {
            Value::Target(attr.value().into())
        } else {
            Value::Text(attr.value().into())
        };
        fields.insert(format!("{path}/@{name}"), value);
    }
    if let Some(text) = node.text().filter(|text| !text.trim().is_empty()) {
        fields.insert(format!("{path}/text()"), Value::Text(text.into()));
    }
    for (index, child) in node.children().filter(Node::is_element).enumerate() {
        collect_fields(
            child,
            &format!("{path}/{}[{index}]", child.tag_name().name()),
            fields,
        );
    }
}

fn slide_bounds(shape: Node<'_, '_>) -> [f64; 4] {
    fn pair(node: Option<Node<'_, '_>>, fields: [&str; 2], default: [f64; 2]) -> [f64; 2] {
        let Some(node) = node else { return default };
        std::array::from_fn(|i| {
            node.attribute(fields[i])
                .and_then(|value| value.parse().ok())
                .unwrap_or(default[i])
        })
    }
    let transform = child(shape, "xfrm").or_else(|| {
        child(shape, "spPr")
            .or_else(|| child(shape, "grpSpPr"))
            .and_then(|props| child(props, "xfrm"))
    });
    let [mut x, mut y] = pair(
        transform.and_then(|t| child(t, "off")),
        ["x", "y"],
        [0.0; 2],
    );
    let [mut w, mut h] = pair(
        transform.and_then(|t| child(t, "ext")),
        ["cx", "cy"],
        [0.0; 2],
    );
    for group in shape
        .ancestors()
        .skip(1)
        .filter(|node| node.has_tag_name("grpSp"))
    {
        let Some(t) = child(group, "grpSpPr").and_then(|props| child(props, "xfrm")) else {
            continue;
        };
        let [ox, oy] = pair(child(t, "off"), ["x", "y"], [0.0; 2]);
        let [cx, cy] = pair(child(t, "chOff"), ["x", "y"], [0.0; 2]);
        let [ew, eh] = pair(child(t, "ext"), ["cx", "cy"], [1.0; 2]);
        let [cw, ch] = pair(child(t, "chExt"), ["cx", "cy"], [ew, eh]);
        let sx = if cw == 0.0 { 1.0 } else { ew / cw };
        let sy = if ch == 0.0 { 1.0 } else { eh / ch };
        x = ox + (x - cx) * sx;
        y = oy + (y - cy) * sy;
        w *= sx;
        h *= sy;
    }
    [x, y, w, h].map(|value| value / f64::from(presentlib_ir::units::EMU_PER_PT))
}

fn nearest<'a>(target: &Target, candidates: &[(&'a String, &Target)]) -> Option<&'a str> {
    let distance = |candidate: &Target| {
        target
            .bounds
            .iter()
            .zip(candidate.bounds)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max)
    };
    let mut best = None;
    let mut minimum = MAX_TARGET_DRIFT_PT;
    for (id, candidate) in candidates {
        let delta = distance(candidate);
        if delta < minimum - 0.0001 {
            best = Some(id.as_str());
            minimum = delta;
        } else if (delta - minimum).abs() <= 0.0001 {
            best = None;
        }
    }
    best
}

fn correspond<'a>(
    before: &'a SlideAnimations,
    after: &'a SlideAnimations,
) -> BTreeMap<&'a str, &'a str> {
    type Groups<'a> = BTreeMap<&'a str, Vec<(&'a String, &'a Target)>>;
    fn groups(animations: &SlideAnimations) -> Groups<'_> {
        let mut groups = Groups::new();
        for (id, target) in &animations.targets {
            groups.entry(&target.label).or_default().push((id, target));
        }
        groups
    }
    let before_groups = groups(before);
    let after_groups = groups(after);
    let mut source_ids = BTreeMap::<&str, Vec<&str>>::new();
    for (id, target) in &after.targets {
        if let Some(source) = target.source.as_deref()
            && before
                .targets
                .get(source)
                .is_some_and(|original| original.label == target.label)
        {
            source_ids.entry(source).or_default().push(id);
        }
    }
    let mut matched: BTreeMap<_, _> = source_ids
        .into_iter()
        .filter_map(|(source, ids)| {
            let [id] = ids.as_slice() else { return None };
            Some((source, *id))
        })
        .collect();
    let mut used: BTreeSet<_> = matched.values().copied().collect();
    for (label, source) in before_groups {
        let Some(dest) = after_groups.get(label) else {
            continue;
        };
        let source: Vec<_> = source
            .into_iter()
            .filter(|(id, _)| !matched.contains_key(id.as_str()))
            .collect();
        let dest: Vec<_> = dest
            .iter()
            .copied()
            .filter(|(id, _)| !used.contains(id.as_str()))
            .collect();
        if let ([(a, _)], [(b, _)]) = (source.as_slice(), dest.as_slice()) {
            matched.insert(a.as_str(), b.as_str());
            used.insert(b.as_str());
            continue;
        }
        for (id, target) in &source {
            if let Some(best) = nearest(target, &dest)
                && let Some(rebuilt) = after.targets.get(best)
                && nearest(rebuilt, &source) == Some(id.as_str())
            {
                matched.insert(id.as_str(), best);
                used.insert(best);
            }
        }
    }
    matched
}

fn describe(value: Option<&Value>, slide: &SlideAnimations) -> Option<String> {
    match value? {
        Value::Text(value) => Some(value.clone()),
        Value::Target(id) => Some(slide.targets.get(id).map_or_else(
            || format!("unresolved shape {id}"),
            |target| format!("{} at {:.2?} pt (shape {id})", target.label, target.bounds),
        )),
    }
}

fn effect_differences(before: &SlideAnimations, after: &SlideAnimations) -> Vec<Difference> {
    let targets = correspond(before, after);
    let mut changes = Vec::new();
    for index in 0..before.effects.len().max(after.effects.len()) {
        let effect = index + 1;
        let (Some(a), Some(b)) = (before.effects.get(index), after.effects.get(index)) else {
            changes.push(Difference {
                effect,
                field: "effect".into(),
                emitted: before.effects.get(index).map(|_| "present".into()),
                rebuilt: after.effects.get(index).map(|_| "present".into()),
            });
            continue;
        };
        for field in a.keys().chain(b.keys()).collect::<BTreeSet<_>>() {
            let (left, right) = (a.get(field), b.get(field));
            let mut ambiguous = false;
            let equal = match (left, right) {
                (Some(Value::Target(x)), Some(Value::Target(y))) => {
                    ambiguous = !targets.contains_key(x.as_str());
                    targets.get(x.as_str()).is_some_and(|id| *id == y)
                }
                _ => left == right,
            };
            if !equal {
                let field = if ambiguous {
                    format!("{field} (no unique target correspondence)")
                } else {
                    field.clone()
                };
                changes.push(Difference {
                    effect,
                    field,
                    emitted: describe(left, before),
                    rebuilt: describe(right, after),
                });
            }
        }
    }
    changes
}

pub(super) fn compare(
    before: &BTreeMap<usize, SlideAnimations>,
    after: &BTreeMap<usize, SlideAnimations>,
    can_compare: bool,
) -> Vec<Comparison> {
    let empty = SlideAnimations {
        effects: Vec::new(),
        targets: BTreeMap::new(),
    };
    before
        .keys()
        .chain(after.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|slide| {
            let a = before.get(&slide).unwrap_or(&empty);
            let b = after.get(&slide).unwrap_or(&empty);
            let differences = if can_compare {
                effect_differences(a, b)
            } else {
                Vec::new()
            };
            Comparison {
                slide,
                effect_count: a.effects.len(),
                rebuilt_effect_count: can_compare.then_some(b.effects.len()),
                preserved: can_compare.then_some(differences.is_empty()),
                differences,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grouped_math_targets_ignore_fallback_text_and_child_order() {
        let equation = r#"<sp><txBody><AlternateContent><Choice><t>x</t></Choice><Fallback><t>x</t></Fallback></AlternateContent></txBody></sp>"#;
        let prose = r#"<sp><txBody><t>caption</t></txBody></sp>"#;
        let scan_group = |children: &str| {
            let xml = format!(
                r#"<sld><grpSp><nvGrpSpPr><cNvPr id="4" name="shape-4"/></nvGrpSpPr><grpSpPr><xfrm/></grpSpPr>{children}</grpSp><cTn presetID="10"><spTgt spid="4"/></cTn></sld>"#
            );
            scan(&Document::parse(&xml).unwrap()).unwrap()
        };
        let original = scan_group(&format!("{equation}{prose}<sp><txBody/></sp>"));
        let reordered = scan_group(&format!(r#"{prose}<sp><txBody><t>x</t></txBody></sp>"#));
        assert!(effect_differences(&original, &reordered).is_empty());
        let changed = scan_group(&format!(r#"{prose}<sp><txBody><t>y</t></txBody></sp>"#));
        assert!(!effect_differences(&original, &changed).is_empty());
    }

    #[test]
    fn animation_targets_compare_by_slide_bounds_and_reject_redirection() {
        fn slide(ids: [&str; 2], target_id: &str, grouped: bool) -> SlideAnimations {
            let shape = |id: &str, x: i32| {
                format!(
                    r#"<sp><nvSpPr><cNvPr id="{id}" name="shape"/></nvSpPr>
                <spPr><xfrm><off x="{x}" y="0"/><ext cx="127000" cy="127000"/></xfrm>
                <prstGeom prst="rect"/></spPr></sp>"#
                )
            };
            let elements = if grouped {
                format!(
                    r#"<grpSp><grpSpPr><xfrm><off x="127000" y="0"/>
                    <chOff x="0" y="0"/><ext cx="508000" cy="127000"/>
                    <chExt cx="508000" cy="127000"/></xfrm></grpSpPr>{}{}</grpSp>"#,
                    shape(ids[1], 254000),
                    shape(ids[0], 0)
                )
            } else {
                format!("{}{}", shape(ids[0], 127000), shape(ids[1], 381000))
            };
            let xml = format!(
                r#"<sld>{elements}<cTn presetID="10">
                <cBhvr><cTn dur="100"/><tgtEl><spTgt spid="{target_id}"/></tgtEl></cBhvr>
                </cTn></sld>"#
            );
            scan(&Document::parse(&xml).unwrap()).unwrap()
        }

        let before = slide(["2", "3"], "2", false);
        let reordered = slide(["4", "5"], "4", true);
        assert!(effect_differences(&before, &reordered).is_empty());
        let wrong = slide(["4", "5"], "5", true);
        let diff = effect_differences(&before, &wrong);
        assert_eq!(diff.len(), 1);
        assert!(diff[0].field.ends_with("@spid"));
    }
}
