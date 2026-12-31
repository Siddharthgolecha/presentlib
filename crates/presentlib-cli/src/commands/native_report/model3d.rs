use std::collections::HashMap;
use std::io::{Read, Seek};
use std::path::Path;

use presentlib_ir::model3d::{NAMESPACE, RELATIONSHIP};
use presentlib_ir::{AssetSource, NodeKind};
use presentlib_layout::{LayoutDeck, LayoutNode};
use roxmltree::{Document, Node};
use serde::Serialize;
use sha2::{Digest, Sha256};
use zip::ZipArchive;

use super::package::{parse_part, read_part};
use crate::pipeline::CliResult;

const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const IMAGE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";

#[derive(Serialize)]
pub(in crate::commands) struct AuthoredModel {
    slide: usize,
    id: Option<String>,
    src: String,
    poster: String,
    rotation: presentlib_ir::model3d::ModelRotation,
    view: Option<presentlib_ir::model3d::ModelView>,
    bytes: Option<usize>,
    sha256: Option<String>,
}

pub(in crate::commands) fn authored(
    layout: &LayoutDeck,
    base_dir: Option<&Path>,
) -> Vec<AuthoredModel> {
    let mut out = Vec::new();
    for (slide, item) in layout.slides.iter().enumerate() {
        collect(&item.root, slide + 1, AssetSource::Dir(base_dir), &mut out);
    }
    out
}

fn collect(node: &LayoutNode, slide: usize, assets: AssetSource<'_>, out: &mut Vec<AuthoredModel>) {
    if let NodeKind::Model3d {
        src,
        poster,
        rotation,
        view,
    } = &node.node.kind
    {
        let bytes = assets.read(src);
        out.push(AuthoredModel {
            slide,
            id: node.node.id.clone(),
            src: src.clone(),
            poster: poster.clone(),
            rotation: *rotation,
            view: view.clone(),
            bytes: bytes.as_ref().map(Vec::len),
            sha256: bytes.map(|bytes| format!("{:x}", Sha256::digest(bytes))),
        });
    }
    for child in &node.children {
        collect(child, slide, assets, out);
    }
}

pub(super) fn signatures(
    doc: &Document<'_>,
    slide: usize,
    archive: &mut ZipArchive<impl Read + Seek>,
    remaining: &mut u64,
    cache: &mut HashMap<String, String>,
) -> CliResult<Vec<String>> {
    let models: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name((NAMESPACE, "model3d")))
        .collect();
    if models.is_empty() {
        return Ok(Vec::new());
    }
    let rel_xml = read_part(
        archive,
        &format!("ppt/slides/_rels/slide{slide}.xml.rels"),
        remaining,
    )?;
    let rels = rel_xml.as_deref().map(parse_part).transpose()?;
    let mut signatures = Vec::new();
    for (index, model) in models.into_iter().enumerate() {
        let ordinal = index + 1;
        let poster = child(model, "raster").and_then(|raster| child(raster, "blip"));
        let asset = asset_signature(
            model.attribute((REL, "embed")),
            RELATIONSHIP,
            rels.as_ref(),
            archive,
            remaining,
            cache,
        )?;
        let poster = asset_signature(
            poster.and_then(|node| node.attribute((REL, "embed"))),
            IMAGE,
            rels.as_ref(),
            archive,
            remaining,
            cache,
        )?;
        let transform = child(model, "trans");
        let rotation = transform.and_then(|node| child(node, "rot"));
        let angle = |axis| {
            rotation
                .and_then(|node| node.attribute(axis))
                .unwrap_or("0")
        };
        let [pitch, yaw, roll] = [angle("ax"), angle("ay"), angle("az")];
        let mut view = String::new();
        for part in model.children().filter(|node| {
            node.is_element()
                && node.tag_name().namespace() == Some(NAMESPACE)
                && matches!(
                    node.tag_name().name(),
                    "camera"
                        | "trans"
                        | "objViewport"
                        | "winViewport"
                        | "ambientLight"
                        | "ptLight"
                        | "spotLight"
                        | "dirLight"
                        | "unkLight"
                        | "extLst"
                )
        }) {
            canonical(part, &mut view);
        }
        signatures.push(format!(
            "model3d {ordinal} asset={asset} poster={poster} pitch={pitch} yaw={yaw} roll={roll} view={:x}",
            Sha256::digest(&view),
        ));
    }
    Ok(signatures)
}

fn child<'a, 'input>(parent: Node<'a, 'input>, name: &str) -> Option<Node<'a, 'input>> {
    parent
        .children()
        .find(|node| node.has_tag_name((NAMESPACE, name)))
}

fn canonical(node: Node<'_, '_>, output: &mut String) {
    use std::fmt::Write;
    let _ = write!(
        output,
        "<{}|{}",
        node.tag_name().namespace().unwrap_or_default(),
        node.tag_name().name()
    );
    let mut attrs: Vec<_> = node
        .attributes()
        .map(|attr| {
            (
                attr.namespace().unwrap_or_default(),
                attr.name(),
                attr.value(),
            )
        })
        .collect();
    attrs.sort_unstable();
    for (namespace, name, value) in attrs {
        let value = canonical_value(node.tag_name().name(), name, value);
        let _ = write!(output, " {{{namespace}}}{name}={value}");
    }
    output.push('>');
    for child in node.children().filter(Node::is_element) {
        canonical(child, output);
    }
    output.push_str("</>");
}

fn canonical_value(element: &str, attribute: &str, value: &str) -> String {
    if element == "srgbClr" && attribute == "val" {
        return value.to_ascii_uppercase();
    }
    if attribute == "enabled" {
        return match value {
            "true" | "1" => "1".into(),
            "false" | "0" => "0".into(),
            _ => value.into(),
        };
    }
    if matches!(
        attribute,
        "n" | "d"
            | "x"
            | "y"
            | "z"
            | "dx"
            | "dy"
            | "dz"
            | "rad"
            | "spotAng"
            | "angularRad"
            | "fov"
            | "viewportSz"
            | "ax"
            | "ay"
            | "az"
    ) {
        return value
            .parse::<i64>()
            .map(|value| value.to_string())
            .or_else(|_| value.parse::<u64>().map(|value| value.to_string()))
            .unwrap_or_else(|_| value.into());
    }
    value.into()
}

fn asset_signature(
    rid: Option<&str>,
    kind: &str,
    rels: Option<&Document<'_>>,
    archive: &mut ZipArchive<impl Read + Seek>,
    remaining: &mut u64,
    cache: &mut HashMap<String, String>,
) -> CliResult<String> {
    let Some(path) = rid.and_then(|id| {
        rels?
            .root_element()
            .children()
            .find(|node| {
                node.has_tag_name("Relationship")
                    && node.attribute("Id") == Some(id)
                    && node.attribute("Type") == Some(kind)
                    && node
                        .attribute("TargetMode")
                        .is_none_or(|mode| mode == "Internal")
            })
            .and_then(|node| node.attribute("Target"))
            .and_then(|target| target.strip_prefix("../media/"))
            .filter(|name| !name.is_empty() && !name.contains(['/', '\\']))
            .map(|name| format!("ppt/media/{name}"))
    }) else {
        return Ok("missing".into());
    };
    if let Some(hash) = cache.get(&path) {
        return Ok(hash.clone());
    }
    let Some(bytes) = read_part(archive, &path, remaining)? else {
        return Ok("missing".into());
    };
    let signature = format!("{}B:{:x}", bytes.len(), Sha256::digest(&bytes));
    cache.insert(path, signature.clone());
    Ok(signature)
}

#[cfg(test)]
mod tests {
    use super::canonical;
    use roxmltree::Document;

    #[test]
    fn lighting_signature_normalizes_equivalent_xml_number_and_color_spellings() {
        let first = Document::parse(
            r#"<am3d:ptLight xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" enabled="true" rad="001"><am3d:clr><a:srgbClr val="ffaabb"/></am3d:clr><am3d:intensity n="000875" d="000250"/><am3d:pos x="+12" y="-7" z="0"/></am3d:ptLight>"#,
        )
        .unwrap();
        let second = Document::parse(
            r#"<am3d:ptLight xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" enabled="1" rad="1"><am3d:clr><a:srgbClr val="FFAABB"/></am3d:clr><am3d:intensity n="875" d="250"/><am3d:pos x="12" y="-7" z="0"/></am3d:ptLight>"#,
        )
        .unwrap();
        let mut first_canonical = String::new();
        let mut second_canonical = String::new();
        canonical(first.root_element(), &mut first_canonical);
        canonical(second.root_element(), &mut second_canonical);
        assert_eq!(first_canonical, second_canonical);

        let wrong_namespace = Document::parse(
            r#"<am3d:ptLight xmlns:am3d="urn:unexpected" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" enabled="1" rad="1"><am3d:clr><a:srgbClr val="FFAABB"/></am3d:clr><am3d:intensity n="875" d="250"/><am3d:pos x="12" y="-7" z="0"/></am3d:ptLight>"#,
        )
        .unwrap();
        let mut wrong_namespace_canonical = String::new();
        canonical(
            wrong_namespace.root_element(),
            &mut wrong_namespace_canonical,
        );
        assert_ne!(first_canonical, wrong_namespace_canonical);

        let wrong_attribute_namespace = Document::parse(
            r#"<am3d:ptLight xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:x="urn:unexpected" x:enabled="true" rad="1"><am3d:clr><a:srgbClr val="FFAABB"/></am3d:clr><am3d:intensity n="875" d="250"/><am3d:pos x="12" y="-7" z="0"/></am3d:ptLight>"#,
        )
        .unwrap();
        let mut wrong_attribute_canonical = String::new();
        canonical(
            wrong_attribute_namespace.root_element(),
            &mut wrong_attribute_canonical,
        );
        assert_ne!(first_canonical, wrong_attribute_canonical);
    }
}
