use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use crate::pipeline::CliResult;

use super::Counts;

#[derive(Default)]
pub(super) struct PackageScan {
    pub(super) combined: Counts,
    pub(super) slides: BTreeMap<usize, Counts>,
}

pub(super) fn scan_package(path: &Path) -> CliResult<PackageScan> {
    let bytes = presentlib_ir::security::read_input(path)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut scan = PackageScan::default();
    for index in 0..archive.len() {
        let mut part = archive.by_index(index)?;
        let Some(slide) = part
            .name()
            .strip_prefix("ppt/slides/slide")
            .and_then(|name| name.strip_suffix(".xml"))
            .and_then(|name| name.parse::<usize>().ok())
        else {
            continue;
        };
        let counts = scan.slides.entry(slide).or_default();
        let mut xml = String::new();
        let limit = presentlib_ir::security::limits().input_bytes;
        (&mut part)
            .take(limit.saturating_add(1))
            .read_to_string(&mut xml)?;
        if xml.len() as u64 > limit {
            return Err(format!("slide XML exceeds byte budget: {}", part.name()).into());
        }
        let doc = roxmltree::Document::parse(&xml)?;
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
    use super::{Counts, count_slide_signatures};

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
