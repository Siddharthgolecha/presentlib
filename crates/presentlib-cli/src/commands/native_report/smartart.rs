//! Semantic SmartArt signatures associated with the slide that references each part.

use std::collections::HashMap;
use std::io::{Read, Seek};

use roxmltree::Document;
use zip::ZipArchive;

use crate::pipeline::CliResult;

use super::package::{parse_part, read_part};

const DIAGRAM: &str = "http://schemas.openxmlformats.org/drawingml/2006/diagram";
const RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(super) fn signatures(
    slide_doc: &Document<'_>,
    slide: usize,
    archive: &mut ZipArchive<impl Read + Seek>,
    remaining: &mut u64,
) -> CliResult<Vec<String>> {
    let diagrams: Vec<_> = slide_doc
        .descendants()
        .filter(|node| node.has_tag_name((DIAGRAM, "relIds")))
        .collect();
    if diagrams.is_empty() {
        return Ok(Vec::new());
    }

    let rels = read_part(
        archive,
        &format!("ppt/slides/_rels/slide{slide}.xml.rels"),
        remaining,
    )?;
    let rels = rels.as_deref().map(parse_part).transpose()?;
    let targets: HashMap<_, _> = rels
        .iter()
        .flat_map(|doc| doc.root_element().children())
        .filter(|node| node.has_tag_name("Relationship"))
        .filter(|node| {
            node.attribute("TargetMode")
                .is_none_or(|mode| mode == "Internal")
        })
        .filter_map(|node| {
            let id = node.attribute("Id")?;
            let target = node.attribute("Target")?.strip_prefix("../diagrams/")?;
            (!target.contains(['/', '\\']) && target.ends_with(".xml")).then_some((id, target))
        })
        .collect();

    let mut out = Vec::new();
    for diagram in diagrams {
        out.push("smartArt frame".into());
        if let Some(data) = diagram
            .attribute((RELATIONSHIPS, "dm"))
            .and_then(|id| targets.get(id))
            && let Some(xml) = read_part(archive, &format!("ppt/diagrams/{data}"), remaining)?
        {
            push_data_signatures(&parse_part(&xml)?, &mut out);
        }
        if let Some(colors) = diagram
            .attribute((RELATIONSHIPS, "cs"))
            .and_then(|id| targets.get(id))
            && let Some(xml) = read_part(archive, &format!("ppt/diagrams/{colors}"), remaining)?
        {
            let doc = parse_part(&xml)?;
            if let Some(palette) = doc
                .root_element()
                .children()
                .find(|node| {
                    node.has_tag_name((DIAGRAM, "styleLbl"))
                        && node.attribute("name") == Some("node0")
                })
                .and_then(|node| {
                    node.children()
                        .find(|child| child.has_tag_name((DIAGRAM, "fillClrLst")))
                })
            {
                let colors = palette
                    .children()
                    .filter_map(|node| node.attribute("val"))
                    .collect::<Vec<_>>();
                if !colors.is_empty() {
                    out.push(format!("smartArt palette={}", colors.join(",")));
                }
            }
        }
    }
    Ok(out)
}

fn push_data_signatures(doc: &Document<'_>, out: &mut Vec<String>) {
    for point in doc
        .descendants()
        .filter(|node| node.has_tag_name((DIAGRAM, "pt")))
    {
        let props = point
            .children()
            .find(|node| node.has_tag_name((DIAGRAM, "prSet")));
        match point.attribute("type").unwrap_or("node") {
            "doc" => {
                for (attribute, label) in [
                    ("loTypeId", "layout"),
                    ("qsTypeId", "quick-style"),
                    ("csTypeId", "color-scheme"),
                ] {
                    if let Some(value) = props.and_then(|node| node.attribute(attribute)) {
                        out.push(format!("smartArt {label}={value}"));
                    }
                }
            }
            "node" | "asst" => {
                let role = point.attribute("type").unwrap_or("node");
                if let Some(name) =
                    props
                        .and_then(|node| node.attribute("presName"))
                        .and_then(|name| {
                            name.strip_prefix(presentlib_ir::smartart::SMARTART_LAYOUT_TEXT_PREFIX)
                        })
                {
                    if name == "Picture" {
                        out.push("smartArt picture".into());
                    } else {
                        out.push(format!("smartArt layout-text={name}"));
                    }
                } else {
                    out.push(format!("smartArt item={role}"));
                }
            }
            _ => {}
        }
    }
}
