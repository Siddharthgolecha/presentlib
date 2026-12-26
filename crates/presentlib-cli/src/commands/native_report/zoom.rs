use std::collections::BTreeMap;
use std::io::{Read, Seek};

use roxmltree::Document;

use super::package::{parse_part, read_part};
use crate::pipeline::CliResult;

#[derive(Default)]
pub(super) struct PresentationTargets {
    slides: BTreeMap<String, usize>,
    sections: BTreeMap<String, String>,
}

impl PresentationTargets {
    pub(super) fn read(
        archive: &mut zip::ZipArchive<impl Read + Seek>,
        remaining: &mut u64,
    ) -> CliResult<Self> {
        let Some(bytes) = read_part(archive, "ppt/presentation.xml", remaining)? else {
            return Ok(Self::default());
        };
        let doc = parse_part(&bytes)?;
        let root = doc.root_element();
        let slides = root
            .children()
            .find(|node| node.has_tag_name("sldIdLst"))
            .into_iter()
            .flat_map(|list| list.children().filter(|n| n.has_tag_name("sldId")))
            .enumerate()
            .filter_map(|(index, node)| Some((node.attribute("id")?.into(), index + 1)))
            .collect();
        let sections = root
            .descendants()
            .find(|node| node.has_tag_name("sectionLst"))
            .into_iter()
            .flat_map(|list| list.children().filter(|n| n.has_tag_name("section")))
            .filter_map(|node| {
                Some((
                    node.attribute("id")?.to_ascii_lowercase(),
                    node.attribute("name")?.into(),
                ))
            })
            .collect();
        Ok(Self { slides, sections })
    }

    pub(super) fn signatures(&self, doc: &Document<'_>) -> Vec<String> {
        doc.descendants()
            .filter_map(|node| {
                let (kind, tile) = match (node.tag_name().namespace()?, node.tag_name().name()) {
                    ("http://schemas.microsoft.com/office/powerpoint/2016/slidezoom", "sldZm") => {
                        ("slide", "sldZmObj")
                    }
                    (
                        "http://schemas.microsoft.com/office/powerpoint/2016/sectionzoom",
                        "sectionZm",
                    ) => ("section", "sectionZmObj"),
                    (
                        "http://schemas.microsoft.com/office/powerpoint/2016/summaryzoom",
                        "summaryZm",
                    ) => ("summary", "summaryZmObj"),
                    _ => return None,
                };
                let targets: Vec<_> = node
                    .children()
                    .filter(|child| child.has_tag_name(tile))
                    .map(|entry| {
                        let dest = if kind == "slide" {
                            entry
                                .attribute("sldId")
                                .and_then(|id| self.slides.get(id))
                                .map(usize::to_string)
                        } else {
                            entry
                                .attribute("sectionId")
                                .and_then(|id| self.sections.get(&id.to_ascii_lowercase()))
                                .cloned()
                        }
                        .unwrap_or_else(|| "(unresolved)".into());
                        let returns = entry
                            .children()
                            .find(|child| child.has_tag_name("zmPr"))
                            .and_then(|props| props.attribute("returnToParent"));
                        format!(
                            "{dest:?} return={}",
                            !matches!(returns, Some("0" | "false"))
                        )
                    })
                    .collect();
                Some(format!("zoom {kind} [{}]", targets.join(", ")))
            })
            .collect()
    }
}
