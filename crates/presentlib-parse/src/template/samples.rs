//! Index the example slides shipped inside a corporate template.

use std::collections::{BTreeSet, HashMap, HashSet};

use presentlib_ir::{TemplateSample, TemplateSlideLayout};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::{
    RelEntry, TemplateError, ZipEntries, attr_val, entry_text, extract_trailing_num, local_name,
    parse_rels, push_template_node, rels_path_for, resolve_rel_target, resource_limit, sha256_hex,
};

/// The slides the template ships with, in `presentation.xml`'s slide order.
pub(super) fn read(
    entries: &ZipEntries,
    layouts: &[TemplateSlideLayout],
    height: f32,
) -> Result<Vec<TemplateSample>, TemplateError> {
    let rels = match entry_text(entries, "ppt/_rels/presentation.xml.rels") {
        Some(xml) => parse_rels(xml)?,
        None => Vec::new(),
    };
    let mut rels_by_id: HashMap<&str, &RelEntry> = HashMap::with_capacity(rels.len());
    for rel in &rels {
        if !rel.external {
            rels_by_id.entry(&rel.id).or_insert(rel);
        }
    }
    let layouts_by_path: HashMap<&str, &TemplateSlideLayout> = layouts
        .iter()
        .map(|layout| (layout.zip_path.as_str(), layout))
        .collect();
    let slide_ids = match entry_text(entries, "ppt/presentation.xml") {
        Some(xml) => slide_rel_ids(xml)?,
        None => Vec::new(),
    };
    let mut parts = unique_first_occurrences(
        slide_ids
            .iter()
            .filter_map(|id| rels_by_id.get(id.as_str()).copied())
            .filter_map(|r| resolve_rel_target("ppt/presentation.xml", &r.target))
            .filter(|part| entries.contains_key(part)),
    );
    if parts.is_empty() {
        let mut fallback = Vec::new();
        for part in entries
            .keys()
            .filter(|k| k.starts_with("ppt/slides/slide") && k.ends_with(".xml"))
        {
            push_template_node(&mut fallback, part.clone(), "template sample slide count")?;
        }
        fallback.sort_by_key(|p| extract_trailing_num(p).unwrap_or(usize::MAX));
        parts = fallback.into_iter().enumerate().collect();
    }
    if parts.len() > presentlib_ir::security::limits().template_nodes {
        return Err(resource_limit("template sample slide count"));
    }

    let mut samples = Vec::new();
    for (i, part) in parts {
        let Some(bytes) = entries.get(&part) else {
            continue;
        };
        let Ok(xml) = std::str::from_utf8(bytes) else {
            continue;
        };
        let layout_rels = rels_path_for(&part).and_then(|path| entry_text(entries, &path));
        let layout_path = match layout_rels {
            Some(rels) => parse_rels(rels)?
                .into_iter()
                .find(|r| r.rel_type.ends_with("/slideLayout") && !r.external)
                .and_then(|r| resolve_rel_target(&part, &r.target)),
            None => None,
        };
        let scan = scan_sample(xml)?;
        let layout = layout_path
            .as_deref()
            .and_then(|path| layouts_by_path.get(path).copied());
        let (text, guidance) =
            crate::template_guidance::sample(xml, i + 1, layout, height, &scan.contents);
        push_template_node(
            &mut samples,
            TemplateSample {
                number: i + 1,
                part,
                layout_path,
                content_sha256: sha256_hex(bytes),
                title: scan.title,
                contents: scan.contents,
                font_sizes_pt: scan.sizes.into_iter().map(float_from_key).collect(),
                text,
                guidance,
            },
            "template sample slide count",
        )?;
    }
    Ok(samples)
}

/// The `r:id` of every `<p:sldId>` in `presentation.xml`, in order.
fn slide_rel_ids(xml: &str) -> Result<Vec<String>, TemplateError> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) if local_name(e.name().as_ref()) == "sldId" => {
                if let Some(id) = r_id(&e) {
                    push_template_node(&mut out, id, "slide reference count")?;
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(out)
}

fn unique_first_occurrences(parts: impl IntoIterator<Item = String>) -> Vec<(usize, String)> {
    let mut seen = HashSet::new();
    let mut unique = Vec::new();
    for (position, part) in parts.into_iter().enumerate() {
        if seen.insert(part.clone()) {
            unique.push((position, part));
        }
    }
    unique
}

/// The `r:id` attribute (not the plain `id`) of an element.
fn r_id(e: &BytesStart<'_>) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.as_ref() == b"r:id")?
        .normalized_value(quick_xml::XmlVersion::Implicit1_0)
        .ok()
        .map(|v| v.into_owned())
}

#[derive(Default)]
struct SampleScan {
    title: Option<String>,
    contents: std::collections::BTreeMap<String, usize>,
    sizes: BTreeSet<u32>,
}

/// What a sample slide holds: a count per kind of top-level object, its title text and the
/// font sizes its runs set.
fn scan_sample(xml: &str) -> Result<SampleScan, TemplateError> {
    let mut reader = Reader::from_str(xml);
    let mut scan = SampleScan::default();
    let mut buf = Vec::new();
    // Group depth below the slide's own shape tree, which is the first `grpSp`-like element.
    let mut tree_depth = 0usize;
    let mut in_tree = false;
    let mut shape: Option<SampleShape> = None;
    let mut shape_depth = 0usize;
    let mut depth = 0usize;
    let mut in_text = false;
    loop {
        let event = reader.read_event_into(&mut buf);
        match event {
            Ok(Event::Start(e)) => {
                depth += 1;
                let name = local_name(e.name().as_ref());
                if name == "spTree" {
                    in_tree = true;
                    tree_depth = depth;
                } else if in_tree
                    && shape.is_none()
                    && depth == tree_depth + 1
                    && matches!(
                        name.as_str(),
                        "sp" | "pic" | "graphicFrame" | "grpSp" | "cxnSp"
                    )
                {
                    shape = Some(SampleShape {
                        element: name.clone(),
                        ..SampleShape::default()
                    });
                    shape_depth = depth;
                }
                sample_element(&e, &name, &mut shape, &mut scan)?;
                in_text = name == "t";
            }
            Ok(Event::Empty(e)) => {
                sample_element(&e, &local_name(e.name().as_ref()), &mut shape, &mut scan)?;
            }
            Ok(Event::Text(t)) if in_text => {
                if let (Some(shape), Ok(raw)) = (shape.as_mut(), t.decode()) {
                    shape.text.push_str(&raw);
                }
            }
            Ok(Event::End(_)) => {
                if depth == shape_depth
                    && let Some(shape) = shape.take()
                {
                    scan.record_shape(&shape);
                }
                if in_tree && depth == tree_depth {
                    in_tree = false;
                }
                depth = depth.saturating_sub(1);
                in_text = false;
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    Ok(scan)
}

fn sample_element(
    e: &BytesStart<'_>,
    name: &str,
    shape: &mut Option<SampleShape>,
    scan: &mut SampleScan,
) -> Result<(), TemplateError> {
    let Some(shape) = shape.as_mut() else {
        return Ok(());
    };
    match name {
        "ph" => shape.placeholder = Some(attr_val(e, "type").unwrap_or_else(|| "obj".into())),
        "rPr" | "defRPr" | "endParaRPr" => {
            if let Some(size) = attr_val(e, "sz")
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|size| size.is_finite())
            {
                let pt = size / 100.0;
                let min_key = float_key(pt - 0.01);
                let max_key = float_key(pt + 0.01);
                let is_near_duplicate = scan
                    .sizes
                    .range(min_key..=max_key)
                    .any(|key| (float_from_key(*key) - pt).abs() < 0.01);
                if !is_near_duplicate {
                    if scan.sizes.len() >= presentlib_ir::security::limits().template_nodes {
                        return Err(resource_limit("sample font size count"));
                    }
                    scan.sizes.insert(float_key(pt));
                }
            }
        }
        "br" => shape.text.push(' '),
        "graphicData" => {
            let uri = attr_val(e, "uri").unwrap_or_default();
            if uri.ends_with("/table") {
                shape.placeholder = Some("tbl".into());
            } else if uri.contains("chart") {
                shape.has_chart = true;
            } else if uri.ends_with("/diagram") {
                shape.placeholder = Some("dgm".into());
            }
        }
        _ => {}
    }
    Ok(())
}

fn float_key(value: f32) -> u32 {
    let bits = value.to_bits();
    if bits & 0x8000_0000 == 0 {
        bits ^ 0x8000_0000
    } else {
        !bits
    }
}

fn float_from_key(key: u32) -> f32 {
    let bits = if key & 0x8000_0000 == 0 {
        !key
    } else {
        key ^ 0x8000_0000
    };
    f32::from_bits(bits)
}

#[derive(Default)]
struct SampleShape {
    element: String,
    placeholder: Option<String>,
    text: String,
    has_chart: bool,
}

impl SampleShape {
    fn kind(&self) -> &'static str {
        match (self.element.as_str(), self.placeholder.as_deref()) {
            (_, Some("title" | "ctrTitle")) => "title",
            (_, Some("tbl")) => "table",
            (_, Some("dgm")) => "diagram",
            (_, Some("subTitle")) => "subtitle",
            (_, Some("sldNum" | "ftr" | "dt" | "hdr")) => "footer",
            ("graphicFrame", _) if self.has_chart => "chart",
            (_, Some("chart")) => "chart",
            ("pic", _) | (_, Some("pic")) => "picture",
            ("grpSp", _) => "group",
            ("cxnSp", _) => "connector",
            ("graphicFrame", _) => "object",
            _ if !self.text.trim().is_empty() => "text",
            _ => "shape",
        }
    }
}

impl SampleScan {
    fn record_shape(&mut self, shape: &SampleShape) {
        let kind = shape.kind();
        let text = shape.text.trim();
        if kind == "title" && self.title.is_none() && !text.is_empty() {
            self.title = Some(text.to_owned());
        }
        *self.contents.entry(kind.to_owned()).or_default() += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::security::{CompileOptions, ResourceLimits};

    #[test]
    fn duplicate_slide_parts_keep_their_first_presentation_occurrence() {
        let parts = unique_first_occurrences(
            ["second", "first", "second", "third", "first"].map(str::to_owned),
        );
        assert_eq!(
            parts,
            [
                (0, "second".into()),
                (1, "first".into()),
                (3, "third".into())
            ]
        );
    }

    #[test]
    fn read_scans_each_resolved_slide_part_once_in_first_presentation_order() {
        let entries = HashMap::from([
            (
                "ppt/_rels/presentation.xml.rels".to_owned(),
                br#"<Relationships>
                    <Relationship Id="second" Target="slides/slide2.xml"/>
                    <Relationship Id="first" Target="slides/slide1.xml"/>
                </Relationships>"#
                    .to_vec(),
            ),
            (
                "ppt/presentation.xml".to_owned(),
                br#"<p:presentation xmlns:p="p" xmlns:r="r"><p:sldIdLst>
                    <p:sldId r:id="second"/>
                    <p:sldId r:id="second"/>
                    <p:sldId r:id="first"/>
                </p:sldIdLst></p:presentation>"#
                    .to_vec(),
            ),
            (
                "ppt/slides/slide1.xml".to_owned(),
                br#"<p:sld xmlns:p="p"><p:cSld><p:spTree/></p:cSld></p:sld>"#.to_vec(),
            ),
            (
                "ppt/slides/slide2.xml".to_owned(),
                br#"<p:sld xmlns:p="p"><p:cSld><p:spTree/></p:cSld></p:sld>"#.to_vec(),
            ),
        ]);

        let samples = read(&entries, &[], 540.0).unwrap();

        assert_eq!(
            samples
                .iter()
                .map(|sample| (sample.number, sample.part.as_str()))
                .collect::<Vec<_>>(),
            [(1, "ppt/slides/slide2.xml"), (3, "ppt/slides/slide1.xml")]
        );
    }

    #[test]
    fn slide_reference_count_over_template_node_budget_is_rejected() {
        let options = CompileOptions {
            limits: ResourceLimits {
                template_nodes: 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        options.run(|| {
            let result = slide_rel_ids(
                r#"<p:presentation><p:sldIdLst><p:sldId r:id="one"/><p:sldId r:id="two"/></p:sldIdLst></p:presentation>"#,
            );
            assert!(matches!(
                result,
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("slide reference count")
            ));
        });
    }

    #[test]
    fn distinct_sample_font_sizes_are_bounded_by_template_node_budget() {
        let options = CompileOptions {
            limits: ResourceLimits {
                template_nodes: 1,
                ..ResourceLimits::default()
            },
            ..CompileOptions::default()
        };
        options.run(|| {
            let result =
                scan_sample(r#"<spTree><sp><rPr sz="1000"/><rPr sz="2000"/></sp></spTree>"#);
            assert!(matches!(
                result,
                Err(TemplateError::ReadIo(error))
                    if error.to_string().contains("sample font size count")
            ));
        });
    }
}
