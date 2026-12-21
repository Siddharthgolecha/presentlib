use std::collections::BTreeMap;
use std::io::{Read, Seek};
use std::path::Path;

use presentlib_ir::security::{limits, read_input, read_zip_part};
use presentlib_ir::{SlideAdvance, Transition};

use crate::pipeline::CliResult;

use super::Counts;
use super::audio::{self, AudioEvent};

#[derive(Default)]
pub(super) struct PackageScan {
    pub(super) combined: Counts,
    pub(super) slides: BTreeMap<usize, Counts>,
    pub(super) effective_slides: BTreeMap<usize, Counts>,
    pub(super) playback: BTreeMap<usize, (Option<Transition>, SlideAdvance)>,
    pub(super) animations: BTreeMap<usize, Vec<String>>,
    pub(super) audio: BTreeMap<usize, Vec<AudioEvent>>,
}

pub(super) fn read_part(
    archive: &mut zip::ZipArchive<impl Read + Seek>,
    part_name: &str,
    remaining: &mut u64,
) -> CliResult<Option<Vec<u8>>> {
    let part = match archive.by_name(part_name) {
        Ok(part) => part,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let size = part.size();
    Ok(Some(read_zip_part(part, size, remaining)?))
}

pub(super) fn parse_part(bytes: &[u8]) -> CliResult<roxmltree::Document<'_>> {
    Ok(roxmltree::Document::parse_with_options(
        std::str::from_utf8(bytes)?,
        roxmltree::ParsingOptions {
            nodes_limit: u32::try_from(limits().template_nodes).unwrap_or(u32::MAX),
            ..Default::default()
        },
    )?)
}

pub(super) fn effective_transition(effect: Transition) -> Transition {
    Transition {
        speed: None,
        ..effect.resolved()
    }
}

pub(super) fn scan_package(path: &Path) -> CliResult<PackageScan> {
    let bytes = read_input(path)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let limits = limits();
    let mut remaining = limits.zip_total_bytes;
    let mut scan = PackageScan::default();
    let mut media = audio::MediaCache::default();
    for index in 0..archive.len() {
        let part = archive.by_index(index)?;
        let name = part.name()?.into_owned();
        let Some(slide) = name
            .strip_prefix("ppt/slides/slide")
            .and_then(|name| name.strip_suffix(".xml"))
            .and_then(|name| name.parse::<usize>().ok())
        else {
            continue;
        };
        let size = part.size();
        let xml = read_zip_part(part, size, &mut remaining)
            .map_err(|error| format!("{name}: {error}"))?;
        let doc = roxmltree::Document::parse_with_options(
            std::str::from_utf8(&xml)?,
            roxmltree::ParsingOptions {
                nodes_limit: u32::try_from(limits.template_nodes).unwrap_or(u32::MAX),
                ..Default::default()
            },
        )?;
        let counts = scan.slides.entry(slide).or_default();
        let effective_counts = scan.effective_slides.entry(slide).or_default();
        count_slide_signatures(&doc, counts, effective_counts);
        let mut signatures =
            super::smartart::signatures(&doc, slide, &mut archive, &mut remaining)?;
        signatures.extend(super::charts::signatures(
            &doc,
            slide,
            &mut archive,
            &mut remaining,
        )?);
        signatures.extend(doc.descendants().filter_map(video_timing_signature));
        for key in signatures {
            *counts.entry(key.clone()).or_default() += 1;
            *effective_counts.entry(key).or_default() += 1;
        }
        let animations = animation_signatures(&doc);
        if !animations.is_empty() {
            scan.animations.insert(slide, animations);
        }
        let (effect, advance, sound) =
            presentlib_decompile::slide_transition_with_sound(std::str::from_utf8(&xml)?)?;
        let events = audio::scan_slide(
            &doc,
            sound.as_deref(),
            slide,
            &mut archive,
            &mut media,
            &mut remaining,
        )?;
        if !events.is_empty() {
            scan.audio.insert(slide, events);
        }
        if effect.is_some() || !advance.is_default() {
            scan.playback.insert(slide, (effect, advance));
        }
        if let Some(effect) = effect {
            let effective = effective_transition(effect);
            let key = format!("transition {}", serde_json::to_string(&effective)?);
            *counts.entry(key.clone()).or_default() += 1;
            *effective_counts.entry(key).or_default() += 1;
        }
        if !advance.is_default() {
            let key = format!("advance {}", serde_json::to_string(&advance)?);
            *counts.entry(key.clone()).or_default() += 1;
            *effective_counts.entry(key).or_default() += 1;
        }
    }
    for counts in scan.effective_slides.values() {
        for (key, count) in counts {
            *scan.combined.entry(key.clone()).or_default() += count;
        }
    }
    Ok(scan)
}

fn video_timing_signature(video: roxmltree::Node<'_, '_>) -> Option<String> {
    if !video.has_tag_name("video") {
        return None;
    }
    let media = video
        .children()
        .find(|node| node.has_tag_name("cMediaNode"))?;
    let clock = media.children().find(|node| node.has_tag_name("cTn"))?;
    let placement = match video.parent().and_then(|list| list.parent()) {
        Some(root) if root.attribute("nodeType") == Some("tmRoot") => "root",
        _ => "nested",
    };
    let looping = clock.attribute("repeatCount") == Some("indefinite");
    let muted = matches!(media.attribute("mute"), Some("1" | "true"));
    Some(format!(
        "video media timing placement={placement} loop={looping} muted={muted}"
    ))
}

pub(super) fn animation_nodes<'a>(
    doc: &'a roxmltree::Document<'a>,
) -> impl Iterator<Item = roxmltree::Node<'a, 'a>> {
    doc.descendants()
        .filter(|node| node.has_tag_name("cTn") && node.attribute("presetID").is_some())
}

/// Name animation targets by their visible content. For visually identical targets, use
/// their reading order on the slide to distinguish them across shape-tree reordering.
pub(super) fn animation_targets<'a>(
    doc: &'a roxmltree::Document<'a>,
) -> BTreeMap<&'a str, (String, usize)> {
    let mut targets: Vec<_> = doc
        .descendants()
        .filter(|node| node.has_tag_name("cNvPr"))
        .filter_map(|props| {
            let id = props.attribute("id")?;
            let shape = props.parent()?.parent()?;
            let props_frame = shape
                .children()
                .find(|node| matches!(node.tag_name().name(), "spPr" | "grpSpPr" | "xfrm"));
            let transform = props_frame.and_then(|frame| {
                if frame.has_tag_name("xfrm") {
                    Some(frame)
                } else {
                    frame.children().find(|node| node.has_tag_name("xfrm"))
                }
            });
            let origin =
                transform.and_then(|frame| frame.children().find(|node| node.has_tag_name("off")));
            let coordinate = |attr| {
                origin
                    .and_then(|off| off.attribute(attr)?.parse::<i64>().ok())
                    .unwrap_or(0)
            };
            let name = props
                .attribute("name")
                .filter(|name| name.starts_with("!!"))
                .unwrap_or("");
            let text: String = shape
                .descendants()
                .filter(|node| node.has_tag_name("t"))
                .filter_map(|node| node.text())
                .collect();
            let desc = props.attribute("descr").unwrap_or("");
            let preset = props_frame.and_then(|frame| {
                frame
                    .children()
                    .find(|node| node.has_tag_name("prstGeom"))?
                    .attribute("prst")
            });
            let key = if name.is_empty() && text.is_empty() && desc.is_empty() {
                format!("{:?} {:?}", shape.tag_name().name(), preset)
            } else {
                format!("{name:?} {text:?} {desc:?}")
            };
            Some((key, coordinate("y"), coordinate("x"), id))
        })
        .collect();
    targets.sort_by(|a, b| (&a.0, a.1, a.2).cmp(&(&b.0, b.1, b.2)));
    let mut seen = BTreeMap::new();
    targets
        .into_iter()
        .map(|(key, _, _, id)| {
            let index = seen.entry(key.clone()).or_insert(0usize);
            let target = (key, *index);
            *index += 1;
            (id, target)
        })
        .collect()
}

fn animation_signatures(doc: &roxmltree::Document<'_>) -> Vec<String> {
    use std::fmt::Write;
    let shapes = animation_targets(doc);
    let builds: BTreeMap<_, _> = doc
        .descendants()
        .find(|node| node.has_tag_name("bldLst"))
        .into_iter()
        .flat_map(|builds| builds.children())
        .filter_map(|build| Some(((build.attribute("spid")?, build.attribute("grpId")?), build)))
        .collect();
    animation_nodes(doc)
        .map(|effect| {
            let mut out = String::new();
            if let Some(sequence) = effect
                .ancestors()
                .find(|node| node.attribute("nodeType") == Some("interactiveSeq"))
            {
                let trigger = sequence
                    .children()
                    .find(|node| node.has_tag_name("stCondLst"))
                    .and_then(|conditions| {
                        conditions
                            .descendants()
                            .find(|node| node.has_tag_name("spTgt"))
                    })
                    .and_then(|target| target.attribute("spid"))
                    .and_then(|id| shapes.get(id));
                let _ = write!(out, "trigger={trigger:?} ");
            }
            write_animation_node(&mut out, effect, &shapes);
            if let Some(shape) = effect.descendants().find_map(|node| node.attribute("spid"))
                && let Some(group) = effect.attribute("grpId")
                && let Some(&build) = builds.get(&(shape, group))
            {
                write_animation_node(&mut out, build, &shapes);
            }
            out
        })
        .collect()
}

fn write_animation_node(
    out: &mut String,
    node: roxmltree::Node<'_, '_>,
    shapes: &BTreeMap<&str, (String, usize)>,
) {
    use std::fmt::Write;

    let tag = node.tag_name().name();
    let _ = write!(out, "<{tag}");
    let mut attrs: Vec<_> = node.attributes().collect();
    attrs.sort_by_key(roxmltree::Attribute::name);
    for attr in attrs {
        let value = attr.value();
        match attr.name() {
            // Sound asset identity is compared separately using resolved media bytes.
            "embed" | "name" if tag == "sndTgt" => {}
            "id" | "grpId" => {}
            "spid" => {
                let _ = write!(out, " target={:?}", shapes.get(value));
            }
            name => {
                let _ = write!(out, " {name}={value:?}");
            }
        }
    }
    out.push('>');
    if let Some(text) = node.text().filter(|text| !text.trim().is_empty()) {
        out.push_str(text);
    }
    for child in node.children().filter(roxmltree::Node::is_element) {
        write_animation_node(out, child, shapes);
    }
    let _ = write!(out, "</{tag}>");
}

fn count_slide_signatures(
    doc: &roxmltree::Document<'_>,
    counts: &mut Counts,
    effective: &mut Counts,
) {
    for element in doc.descendants().filter(roxmltree::Node::is_element) {
        let local = element.tag_name().name();
        for name in match local {
            "bodyPr" => &["numCol", "spcCol", "vert"][..],
            "pPr" => &["marL", "indent"],
            "ln" => &["cap"],
            "sld" => &["showMasterSp"],
            _ => &[],
        } {
            if let Some(value) = element.attribute(*name) {
                let key = format!("{local}@{name}={value}");
                *counts.entry(key.clone()).or_default() += 1;
                *effective.entry(key).or_default() += 1;
            }
        }
        if let Some(fields) = signature_fields(local, element) {
            let mut key = local.to_owned();
            for &field in fields {
                if let Some(value) = element.attribute(field) {
                    use std::fmt::Write;
                    let _ = write!(key, " {field}={value}");
                }
            }
            *counts.entry(key.clone()).or_default() += 1;
            if let Some(key) = effective_signature(element, key) {
                *effective.entry(key).or_default() += 1;
            }
        }
    }
}

fn effective_signature(element: roxmltree::Node<'_, '_>, key: String) -> Option<String> {
    match element.tag_name().name() {
        "headEnd" | "tailEnd" if element.attribute("type").is_none_or(|kind| kind == "none") => {
            None
        }
        "gd" => Some(round_rect_radius(element).map_or(key, |radius| {
            format!("roundRect corner-radius={radius:.2}pt")
        })),
        _ => Some(key),
    }
}

/// A roundRect's adjustment scales with its shorter side, so a reflow can change the raw
/// adjustment while retaining the same visible radius. Compare at hundredth-point precision.
fn round_rect_radius(guide: roxmltree::Node<'_, '_>) -> Option<f64> {
    if guide.attribute("name") != Some("adj") {
        return None;
    }
    let list = guide.parent().filter(|node| node.has_tag_name("avLst"))?;
    let geometry = list.parent().filter(|node| {
        node.has_tag_name("prstGeom") && node.attribute("prst") == Some("roundRect")
    })?;
    let xfrm = geometry
        .parent()?
        .children()
        .find(|node| node.has_tag_name("xfrm"))?;
    let size = xfrm.children().find(|node| node.has_tag_name("ext"))?;
    let width = size.attribute("cx")?.parse::<u64>().ok()?;
    let height = size.attribute("cy")?.parse::<u64>().ok()?;
    let adjustment = guide
        .attribute("fmla")?
        .strip_prefix("val ")?
        .parse::<i32>()
        .ok()?;
    Some(
        width.min(height) as f64 * f64::from(adjustment.clamp(0, 50_000))
            / (f64::from(presentlib_ir::units::EMU_PER_PT) * 100_000.0),
    )
}

fn signature_fields(
    local: &str,
    element: roxmltree::Node<'_, '_>,
) -> Option<&'static [&'static str]> {
    match local {
        "cTn" if element.attribute("presetID").is_some() => {
            Some(&["presetID", "presetClass", "nodeType"])
        }
        "tab" => Some(&["pos", "algn"]),
        "buAutoNum" => Some(&["type", "startAt"]),
        "buChar" => Some(&["char"]),
        "gd" => Some(&["name", "fmla"]),
        "animEffect" => Some(&["transition", "filter"]),
        "headEnd" | "tailEnd" => Some(&["type", "w", "len"]),
        "ph" => Some(&["type", "idx"]),
        "blipFill"
            if element
                .parent()
                .is_some_and(|parent| parent.has_tag_name("spPr")) =>
        {
            Some(&[])
        }
        "pRg" => Some(&["st", "end"]),
        "tabLst" | "buNone" | "bldP" | "miter" | "round" | "bevel" => Some(&[]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use presentlib_ir::security::{CompileOptions, ResourceLimits};

    use super::{Counts, count_slide_signatures, scan_package};

    #[test]
    fn reports_effective_round_radius_and_ignores_inactive_arrowheads() {
        let measure = |height: u32, adjustment: u32| {
            let xml = format!(
                r#"<sp><spPr><xfrm><ext cx="3556000" cy="{height}"/></xfrm>
                    <prstGeom prst="roundRect"><avLst><gd name="adj" fmla="val {adjustment}"/></avLst></prstGeom>
                    <ln><headEnd type="none"/><tailEnd type="triangle"/></ln>
                </spPr></sp>"#
            );
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let mut raw = Counts::new();
            let mut effective = Counts::new();
            count_slide_signatures(&doc, &mut raw, &mut effective);
            (raw, effective)
        };
        let (raw, original) = measure(508_000, 20_000);
        let (_, rebuilt) = measure(2_374_900, 4278);
        let (_, changed) = measure(508_000, 10_000);
        assert!(raw.contains_key("headEnd type=none"));
        assert!(original.contains_key("tailEnd type=triangle"));
        assert!(!original.contains_key("headEnd type=none"));
        assert_eq!(original, rebuilt);
        assert_ne!(original, changed);
    }

    #[test]
    fn slide_parts_share_the_report_archive_budget() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("deck.pptx");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for index in 1..=2 {
            zip.start_file(
                format!("ppt/slides/slide{index}.xml"),
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            zip.write_all(b"<slide/>").unwrap();
        }
        zip.finish().unwrap();

        let compile = CompileOptions {
            limits: ResourceLimits {
                zip_total_bytes: 15,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        assert!(compile.run(|| scan_package(&path)).is_err());
        assert!(scan_package(&path).is_ok());
    }

    #[test]
    fn exact_and_legacy_timing_compare_by_effective_duration() {
        let dir = tempfile::tempdir().unwrap();
        let scan = |name, timing: &str| {
            let path = dir.path().join(name);
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            zip.start_file(
                "ppt/slides/slide1.xml",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
            write!(
                zip,
                r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main"><p:transition {timing}><p:push/></p:transition></p:sld>"#
            )
            .unwrap();
            zip.finish().unwrap();
            scan_package(&path).unwrap()
        };
        let exact = scan("exact.pptx", r#"p14:dur="1000""#);
        let legacy = scan("legacy.pptx", r#"spd="slow""#);
        assert_eq!(exact.combined, legacy.combined);
        assert_eq!(
            super::super::compare_transitions(&exact, &legacy, true)[0].preserved,
            Some(true)
        );
    }

    #[test]
    fn slide_signatures_ignore_non_effect_timing_nodes_and_keep_field_order() {
        let doc = roxmltree::Document::parse(
            r#"<slide><cTn id="1"/><cTn nodeType="withEffect" presetClass="entr" presetID="10"/><buAutoNum startAt="2" type="arabicPeriod"/><bodyPr numCol="2"/></slide>"#,
        )
        .unwrap();
        let mut counts = Counts::new();
        count_slide_signatures(&doc, &mut counts, &mut Counts::new());
        assert_eq!(
            counts,
            Counts::from([
                ("bodyPr@numCol=2".into(), 1),
                ("buAutoNum type=arabicPeriod startAt=2".into(), 1),
                (
                    "cTn presetID=10 presetClass=entr nodeType=withEffect".into(),
                    1
                ),
            ])
        );
    }
}
