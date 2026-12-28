//! Index the example slides shipped inside a corporate template.

use presentlib_ir::{TemplateSample, TemplateSlideLayout};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use super::{
    ZipEntries, attr_val, entry_text, extract_trailing_num, local_name, parse_rels, rels_path_for,
    resolve_rel_target, sha256_hex,
};

/// The slides the template ships with, in `presentation.xml`'s slide order.
pub(super) fn read(
    entries: &ZipEntries,
    layouts: &[TemplateSlideLayout],
    height: f32,
) -> Vec<TemplateSample> {
    let rels = entry_text(entries, "ppt/_rels/presentation.xml.rels")
        .map(parse_rels)
        .unwrap_or_default();
    let mut parts: Vec<String> = entry_text(entries, "ppt/presentation.xml")
        .map(slide_rel_ids)
        .unwrap_or_default()
        .iter()
        .filter_map(|id| rels.iter().find(|r| &r.id == id && !r.external))
        .filter_map(|r| resolve_rel_target("ppt/presentation.xml", &r.target))
        .filter(|part| entries.contains_key(part))
        .collect();
    if parts.is_empty() {
        parts = entries
            .keys()
            .filter(|k| k.starts_with("ppt/slides/slide") && k.ends_with(".xml"))
            .cloned()
            .collect();
        parts.sort_by_key(|p| extract_trailing_num(p).unwrap_or(usize::MAX));
    }
    parts
        .into_iter()
        .enumerate()
        .filter_map(|(i, part)| {
            let bytes = entries.get(&part)?;
            let xml = std::str::from_utf8(bytes).ok()?;
            let layout_path = rels_path_for(&part)
                .and_then(|rels| entry_text(entries, &rels))
                .map(parse_rels)
                .unwrap_or_default()
                .iter()
                .find(|r| r.rel_type.ends_with("/slideLayout") && !r.external)
                .and_then(|r| resolve_rel_target(&part, &r.target));
            let scan = scan_sample(xml);
            let layout = layouts
                .iter()
                .find(|layout| Some(&layout.zip_path) == layout_path.as_ref());
            let (text, guidance) =
                crate::template_guidance::sample(xml, i + 1, layout, height, &scan.contents);
            Some(TemplateSample {
                number: i + 1,
                part,
                layout_path,
                content_sha256: sha256_hex(bytes),
                title: scan.title,
                contents: scan.contents,
                font_sizes_pt: scan.sizes,
                text,
                guidance,
            })
        })
        .collect()
}

/// The `r:id` of every `<p:sldId>` in `presentation.xml`, in order.
fn slide_rel_ids(xml: &str) -> Vec<String> {
    let mut reader = Reader::from_str(xml);
    let mut out = Vec::new();
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e) | Event::Empty(e)) if local_name(e.name().as_ref()) == "sldId" => {
                if let Some(id) = r_id(&e) {
                    out.push(id);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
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
    sizes: Vec<f32>,
}

/// What a sample slide holds: a count per kind of top-level object, its title text and the
/// font sizes its runs set.
fn scan_sample(xml: &str) -> SampleScan {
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
                sample_element(&e, &name, &mut shape, &mut scan);
                in_text = name == "t";
            }
            Ok(Event::Empty(e)) => {
                sample_element(&e, &local_name(e.name().as_ref()), &mut shape, &mut scan);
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
    scan.sizes.sort_by(f32::total_cmp);
    scan.sizes.dedup();
    scan
}

fn sample_element(
    e: &BytesStart<'_>,
    name: &str,
    shape: &mut Option<SampleShape>,
    scan: &mut SampleScan,
) {
    let Some(shape) = shape.as_mut() else {
        return;
    };
    match name {
        "ph" => shape.placeholder = Some(attr_val(e, "type").unwrap_or_else(|| "obj".into())),
        "rPr" | "defRPr" | "endParaRPr" => {
            if let Some(size) = attr_val(e, "sz").and_then(|v| v.parse::<f32>().ok()) {
                let pt = size / 100.0;
                if !scan.sizes.iter().any(|s| (s - pt).abs() < 0.01) {
                    scan.sizes.push(pt);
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
