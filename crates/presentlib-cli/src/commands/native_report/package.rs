use std::collections::BTreeMap;
use std::path::Path;

use presentlib_ir::security::{limits, read_input, read_zip_part};

use crate::pipeline::CliResult;

use super::Counts;

#[derive(Default)]
pub(super) struct PackageScan {
    pub(super) combined: Counts,
    pub(super) slides: BTreeMap<usize, Counts>,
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
    }
    for counts in scan.slides.values() {
        for (key, count) in counts {
            *scan.combined.entry(key.clone()).or_default() += count;
        }
    }
    Ok(scan)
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
