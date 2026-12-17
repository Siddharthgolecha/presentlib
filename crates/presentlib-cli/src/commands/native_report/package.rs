use std::collections::BTreeMap;
use std::path::Path;

use presentlib_ir::security::{limits, read_input, read_zip_part};
use presentlib_ir::{SlideAdvance, Transition};

use crate::pipeline::CliResult;

use super::Counts;

#[derive(Default)]
pub(super) struct PackageScan {
    pub(super) combined: Counts,
    pub(super) slides: BTreeMap<usize, Counts>,
    pub(super) playback: BTreeMap<usize, (Option<Transition>, SlideAdvance)>,
    pub(super) animations: BTreeMap<usize, Vec<String>>,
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
        let counts = scan.slides.entry(slide).or_default();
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
        count_slide_signatures(&doc, counts);
        let animations = animation_signatures(&doc);
        if !animations.is_empty() {
            scan.animations.insert(slide, animations);
        }
        let (effect, advance) = presentlib_decompile::slide_transition(std::str::from_utf8(&xml)?)?;
        if effect.is_some() || !advance.is_default() {
            scan.playback.insert(slide, (effect, advance));
        }
        if let Some(effect) = effect {
            let effective = effective_transition(effect);
            *counts
                .entry(format!("transition {}", serde_json::to_string(&effective)?))
                .or_default() += 1;
        }
        if !advance.is_default() {
            *counts
                .entry(format!("advance {}", serde_json::to_string(&advance)?))
                .or_default() += 1;
        }
    }
    for counts in scan.slides.values() {
        for (key, count) in counts {
            *scan.combined.entry(key.clone()).or_default() += count;
        }
    }
    Ok(scan)
}

fn animation_signatures(doc: &roxmltree::Document<'_>) -> Vec<String> {
    use std::fmt::Write;
    let shapes: BTreeMap<_, _> = doc
        .descendants()
        .filter(|node| node.has_tag_name("cNvPr"))
        .filter_map(|node| node.attribute("id"))
        .enumerate()
        .map(|(ordinal, id)| (id, ordinal))
        .collect();
    let builds: BTreeMap<_, _> = doc
        .descendants()
        .find(|node| node.has_tag_name("bldLst"))
        .into_iter()
        .flat_map(|builds| builds.children())
        .filter_map(|build| Some(((build.attribute("spid")?, build.attribute("grpId")?), build)))
        .collect();
    doc.descendants()
        .filter(|node| node.has_tag_name("cTn") && node.attribute("presetID").is_some())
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
    shapes: &BTreeMap<&str, usize>,
) {
    use std::fmt::Write;

    let tag = node.tag_name().name();
    let _ = write!(out, "<{tag}");
    let mut attrs: Vec<_> = node.attributes().collect();
    attrs.sort_by_key(roxmltree::Attribute::name);
    for attr in attrs {
        let value = attr.value();
        match attr.name() {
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

fn count_slide_signatures(doc: &roxmltree::Document<'_>, counts: &mut Counts) {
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
                *counts.entry(format!("{local}@{name}={value}")).or_default() += 1;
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
            *counts.entry(key).or_default() += 1;
        }
    }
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
        count_slide_signatures(&doc, &mut counts);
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
