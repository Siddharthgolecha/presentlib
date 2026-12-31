use std::collections::{BTreeMap, HashMap};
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
    pub(super) animations: BTreeMap<usize, super::animation::SlideAnimations>,
    pub(super) audio: BTreeMap<usize, Vec<AudioEvent>>,
    pub(super) hidden_slides: Vec<usize>,
    pub(super) start_slide_number: Option<i32>,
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

pub(super) fn read_slide_relationships(
    archive: &mut zip::ZipArchive<impl Read + Seek>,
    slide: usize,
    remaining: &mut u64,
) -> CliResult<Option<Vec<u8>>> {
    read_part(
        archive,
        &format!("ppt/slides/_rels/slide{slide}.xml.rels"),
        remaining,
    )
}

/// Internal relationships to XML files directly inside a sibling package directory.
pub(super) fn internal_xml_targets<'a>(
    relationships: Option<&'a roxmltree::Document<'_>>,
    target_prefix: &str,
) -> HashMap<&'a str, &'a str> {
    relationships
        .into_iter()
        .flat_map(|doc| doc.root_element().children())
        .filter(|node| node.has_tag_name("Relationship"))
        .filter(|node| {
            node.attribute("TargetMode")
                .is_none_or(|mode| mode == "Internal")
        })
        .filter_map(|node| {
            let id = node.attribute("Id")?;
            let name = node.attribute("Target")?.strip_prefix(target_prefix)?;
            (!name.contains(['/', '\\']) && name.ends_with(".xml")).then_some((id, name))
        })
        .collect()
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
    let mut models = HashMap::new();
    let presentation = read_part(&mut archive, "ppt/presentation.xml", &mut remaining)?;
    let presentation = presentation.as_deref().map(parse_part).transpose()?;
    let zoom = presentation
        .as_ref()
        .map(super::zoom::PresentationTargets::from_presentation)
        .unwrap_or_default();
    scan.start_slide_number = presentation
        .as_ref()
        .and_then(|doc| doc.root_element().attribute("firstSlideNum"))
        .map(str::parse)
        .transpose()?;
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
        let doc = parse_part(&xml)?;
        if matches!(doc.root_element().attribute("show"), Some("0" | "false")) {
            scan.hidden_slides.push(slide);
        }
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
        signatures.extend(zoom.signatures(&doc));
        signatures.extend(super::model3d::signatures(
            &doc,
            slide,
            &mut archive,
            &mut remaining,
            &mut models,
        )?);
        for key in signatures {
            *counts.entry(key.clone()).or_default() += 1;
            *effective_counts.entry(key).or_default() += 1;
        }
        if let Some(animations) = super::animation::scan(&doc) {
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
    scan.hidden_slides.sort_unstable();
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
            let text = animation_target_text(shape);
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

fn animation_target_text(shape: roxmltree::Node<'_, '_>) -> String {
    let mut bodies: Vec<String> = shape
        .descendants()
        .filter(|node| node.has_tag_name("txBody"))
        .map(|body| {
            body.descendants()
                .filter(|node| node.has_tag_name("t"))
                .filter(|node| {
                    !node
                        .ancestors()
                        .any(|parent| parent.has_tag_name("Fallback"))
                })
                .filter_map(|node| node.text())
                .collect()
        })
        .filter(|body: &String| !body.trim().is_empty())
        .collect();
    if shape.has_tag_name("grpSp") {
        bodies.sort_unstable();
    }
    bodies.join("\u{1f}")
}

fn count_slide_signatures(
    doc: &roxmltree::Document<'_>,
    counts: &mut Counts,
    effective: &mut Counts,
) {
    for element in doc.descendants().filter(roxmltree::Node::is_element) {
        let local = element.tag_name().name();
        if local == "custGeom" {
            let is_picture_mask = element
                .ancestors()
                .any(|ancestor| ancestor.has_tag_name("pic"));
            if let Some(paths) = element.children().find(|node| node.has_tag_name("pathLst")) {
                for (path_index, path) in paths
                    .children()
                    .filter(|node| node.has_tag_name("path"))
                    .enumerate()
                {
                    if is_picture_mask {
                        let key = format!(
                            "custGeom mask path[{path_index}] size={}x{}",
                            path.attribute("w").unwrap_or(""),
                            path.attribute("h").unwrap_or("")
                        );
                        *counts.entry(key.clone()).or_default() += 1;
                        *effective.entry(key).or_default() += 1;
                    }
                    for (command_index, command) in
                        path.children().filter(|n| n.is_element()).enumerate()
                    {
                        let points = command
                            .children()
                            .filter(|point| point.has_tag_name("pt"))
                            .map(|point| {
                                format!(
                                    "{},{}",
                                    point.attribute("x").unwrap_or(""),
                                    point.attribute("y").unwrap_or("")
                                )
                            })
                            .collect::<Vec<_>>()
                            .join(";");
                        let args = if command.has_tag_name("arcTo") {
                            ["wR", "hR", "stAng", "swAng"]
                                .map(|name| {
                                    format!("{name}={}", command.attribute(name).unwrap_or(""))
                                })
                                .join(" ")
                        } else {
                            points
                        };
                        let key = format!(
                            "custGeom path[{path_index}] command[{command_index}] {} {args}",
                            command.tag_name().name()
                        );
                        *counts.entry(key.clone()).or_default() += 1;
                        *effective.entry(key).or_default() += 1;
                    }
                }
            }
            if let Some(sites) = element.children().find(|node| node.has_tag_name("cxnLst")) {
                for (index, site) in sites
                    .children()
                    .filter(|node| node.has_tag_name("cxn"))
                    .enumerate()
                {
                    let position = site.children().find(|node| node.has_tag_name("pos"));
                    let angle = site.attribute("ang").unwrap_or("");
                    let x = position.and_then(|node| node.attribute("x")).unwrap_or("");
                    let y = position.and_then(|node| node.attribute("y")).unwrap_or("");
                    let key = format!("custGeom site[{index}] ang={angle} x={x} y={y}");
                    *counts.entry(key.clone()).or_default() += 1;
                    *effective.entry(key).or_default() += 1;
                }
            }
            if let Some(rect) = element.children().find(|node| node.has_tag_name("rect")) {
                let bounds = ["l", "t", "r", "b"].map(|name| rect.attribute(name).unwrap_or(""));
                if bounds != ["l", "t", "r", "b"] {
                    let key = format!(
                        "custGeom text-rect l={} t={} r={} b={}",
                        bounds[0], bounds[1], bounds[2], bounds[3]
                    );
                    *counts.entry(key.clone()).or_default() += 1;
                    *effective.entry(key).or_default() += 1;
                }
            }
        }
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
        "gd" if default_elbow_adjustment(element) => None,
        "gd" => Some(round_rect_radius(element).map_or(key, |radius| {
            format!("roundRect corner-radius={radius:.2}pt")
        })),
        _ => Some(key),
    }
}

fn default_elbow_adjustment(guide: roxmltree::Node<'_, '_>) -> bool {
    guide.attribute("name") == Some("adj1")
        && guide.attribute("fmla") == Some("val 50000")
        && guide.parent().is_some_and(|adjustments| {
            adjustments.has_tag_name("avLst")
                && adjustments.parent().is_some_and(|geometry| {
                    geometry.has_tag_name("prstGeom")
                        && geometry.attribute("prst") == Some("bentConnector3")
                })
        })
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
        "stCxn" | "endCxn" => Some(&["id", "idx"]),
        "srcRect" => Some(&["l", "t", "r", "b"]),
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

    use super::{Counts, count_slide_signatures, internal_xml_targets, scan_package};

    #[test]
    fn related_xml_targets_are_internal_files_in_the_requested_directory() {
        let doc = roxmltree::Document::parse(
            r#"<Relationships>
                <Relationship Id="default" Target="../charts/chart1.xml"/>
                <Relationship Id="internal" TargetMode="Internal" Target="../charts/chart2.xml"/>
                <Relationship Id="external" TargetMode="External" Target="../charts/chart3.xml"/>
                <Relationship Id="diagram" Target="../diagrams/data1.xml"/>
                <Relationship Id="nested" Target="../charts/sub/chart4.xml"/>
                <Relationship Id="backslash" Target="../charts/sub\chart5.xml"/>
                <Relationship Id="binary" Target="../charts/chart6.bin"/>
                <Relationship Target="../charts/chart7.xml"/>
            </Relationships>"#,
        )
        .unwrap();
        let targets = internal_xml_targets(Some(&doc), "../charts/");
        assert_eq!(targets.len(), 2);
        assert_eq!(targets["default"], "chart1.xml");
        assert_eq!(targets["internal"], "chart2.xml");
        assert!(internal_xml_targets(None, "../charts/").is_empty());
    }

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
    fn effective_elbow_signature_ignores_only_the_default_adjustment() {
        let xml = r#"<sp><prstGeom prst="bentConnector3"><avLst>
          <gd name="adj1" fmla="val 50000"/><gd name="adj1" fmla="val 30000"/>
        </avLst></prstGeom></sp>"#;
        let doc = roxmltree::Document::parse(xml).unwrap();
        let mut raw = Counts::new();
        let mut effective = Counts::new();
        count_slide_signatures(&doc, &mut raw, &mut effective);
        assert!(raw.contains_key("gd name=adj1 fmla=val 50000"));
        assert!(!effective.contains_key("gd name=adj1 fmla=val 50000"));
        assert!(effective.contains_key("gd name=adj1 fmla=val 30000"));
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

    #[test]
    fn custom_geometry_signatures_detect_site_reordering_and_text_bound_changes() {
        let count = |sites: &str, rectangle: &str| {
            let xml = format!(
                r#"<slide><custGeom><cxnLst>{sites}</cxnLst><rect {rectangle}/></custGeom></slide>"#
            );
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let mut signatures = Counts::new();
            count_slide_signatures(&doc, &mut signatures, &mut Counts::new());
            signatures
        };
        let sites =
            r#"<cxn ang="0"><pos x="0" y="vc"/></cxn><cxn ang="cd2"><pos x="r" y="vc"/></cxn>"#;
        let source = count(sites, r#"l="20" t="10" r="r-20" b="b-10""#);
        let reordered = count(
            r#"<cxn ang="cd2"><pos x="r" y="vc"/></cxn><cxn ang="0"><pos x="0" y="vc"/></cxn>"#,
            r#"l="20" t="10" r="r-20" b="b-10""#,
        );
        let changed = count(sites, r#"l="20" t="12" r="r-20" b="b-10""#);
        assert_ne!(source, reordered);
        assert_ne!(source, changed);
        assert!(source.contains_key("custGeom site[0] ang=0 x=0 y=vc"));
        assert!(source.contains_key("custGeom text-rect l=20 t=10 r=r-20 b=b-10"));
    }

    #[test]
    fn custom_geometry_signatures_detect_quadratic_command_and_control_point_loss() {
        let signatures = |command: &str| {
            let xml = format!(
                r#"<slide><custGeom><pathLst><path w="200" h="100"><moveTo><pt x="0" y="0"/></moveTo>{command}<close/></path></pathLst></custGeom></slide>"#
            );
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let mut result = Counts::new();
            count_slide_signatures(&doc, &mut result, &mut Counts::new());
            result
        };
        let quadratic =
            signatures(r#"<quadBezTo><pt x="100" y="20"/><pt x="200" y="100"/></quadBezTo>"#);
        let changed =
            signatures(r#"<quadBezTo><pt x="100" y="21"/><pt x="200" y="100"/></quadBezTo>"#);
        let cubic = signatures(
            r#"<cubicBezTo><pt x="50" y="20"/><pt x="150" y="80"/><pt x="200" y="100"/></cubicBezTo>"#,
        );
        assert_ne!(quadratic, changed);
        assert_ne!(quadratic, cubic);
        assert!(quadratic.contains_key("custGeom path[0] command[1] quadBezTo 100,20;200,100"));
        let forward = signatures(r#"<arcTo wR="75" hR="25" stAng="0" swAng="5400000"/>"#);
        let reverse = signatures(r#"<arcTo wR="75" hR="25" stAng="0" swAng="-5400000"/>"#);
        assert_ne!(forward, reverse);
        assert!(
            forward.contains_key(
                "custGeom path[0] command[1] arcTo wR=75 hR=25 stAng=0 swAng=5400000"
            )
        );
    }

    #[test]
    fn picture_crop_signatures_detect_a_changed_source_rectangle() {
        let signatures = |left: &str| {
            let xml = format!(
                r#"<slide><blipFill><srcRect l="{left}" t="5000" r="23000" b="7000"/></blipFill></slide>"#
            );
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let mut result = Counts::new();
            count_slide_signatures(&doc, &mut result, &mut Counts::new());
            result
        };
        let source = signatures("12000");
        assert_ne!(source, signatures("11000"));
        assert!(source.contains_key("srcRect l=12000 t=5000 r=23000 b=7000"));
    }

    #[test]
    fn picture_mask_signatures_include_path_dimensions() {
        let signatures = |width: &str| {
            let xml = format!(
                r#"<slide><pic><spPr><custGeom><pathLst><path w="{width}" h="100"/></pathLst></custGeom></spPr></pic></slide>"#
            );
            let doc = roxmltree::Document::parse(&xml).unwrap();
            let mut result = Counts::new();
            count_slide_signatures(&doc, &mut result, &mut Counts::new());
            result
        };
        let source = signatures("200");
        assert_ne!(source, signatures("201"));
        assert!(source.contains_key("custGeom mask path[0] size=200x100"));
    }
}
