use std::collections::HashMap;

use roxmltree::{Document, Node, ParsingOptions};

use crate::TemplateZipEntry;

use super::{limits, safe_hyperlink};

const SVG: &str = "http://www.w3.org/2000/svg";
const OPC_RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const PRESENTATIONML: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const STRICT_PRESENTATIONML: &str = "http://purl.oclc.org/ooxml/presentationml/main";

fn bounded_xml(source: &str) -> Option<Document<'_>> {
    if source.len() as u64 > limits().asset_bytes {
        return None;
    }
    Document::parse_with_options(
        source,
        ParsingOptions {
            nodes_limit: u32::try_from(limits().template_nodes).unwrap_or(u32::MAX),
            ..ParsingOptions::default()
        },
    )
    .ok()
}

/// Accept passive, self-contained SVG and return false for resources that need I/O.
pub fn safe_svg(svg: &str) -> bool {
    parse_safe_svg(svg).is_ok()
}

pub const SVG_FALLBACK_ELEMENT_LIMIT: usize = 2_048;
pub const SVG_FALLBACK_PATH_BYTES: usize = 64 * 1024;

pub fn svg_fallback_notes(svg: &str) -> Vec<String> {
    let Ok(document) = parse_safe_svg(svg) else {
        return vec!["SVG could not be rendered safely".into()];
    };
    let mut effects = [false; 10];
    let mut element_count = 0;
    for node in document.descendants().filter(Node::is_element) {
        element_count += 1;
        effects[0] |= node.attribute("filter").is_some();
        effects[1] |= node.attribute("mask").is_some();
        effects[2] |= node.attribute("clip-path").is_some();
        let name = node.tag_name().name();
        effects[3] |= name == "image";
        effects[4] |= name == "tspan";
        effects[5] |= name == "use";
        effects[6] |= ["opacity", "fill-opacity", "stroke-opacity", "stop-opacity"]
            .iter()
            .any(|attribute| node.attribute(*attribute).is_some());
        effects[7] |= node.attribute("style").is_some() || name == "style";
        effects[8] |= matches!(name, "linearGradient" | "radialGradient")
            && (node
                .attributes()
                .any(|attribute| matches!(attribute.name(), "gradientTransform" | "href"))
                || node
                    .attribute("spreadMethod")
                    .is_some_and(|method| method != "pad"));
        effects[9] |= name == "path"
            && node
                .attribute("d")
                .is_some_and(|path| path.len() > SVG_FALLBACK_PATH_BYTES);
    }
    let mut notes = effects
        .into_iter()
        .zip([
            "filter effects",
            "masks",
            "clip paths",
            "embedded images",
            "tspan styling and positioning",
            "use references",
            "opacity attributes",
            "CSS styling inside SVG",
            "gradient transforms, references, or non-padding spread methods",
            "paths exceeding the fallback path budget",
        ])
        .filter(|(present, _)| *present)
        .map(|(_, effect)| {
            format!("SVG PNG fallback does not fully render {effect}; retained in SVG.")
        })
        .collect::<Vec<_>>();
    if element_count > SVG_FALLBACK_ELEMENT_LIMIT {
        notes.push("SVG PNG fallback exceeds its element budget; retained in SVG.".into());
    }
    notes
}

/// Parse a self-contained passive SVG for subsequent rendering.
pub fn parse_safe_svg(svg: &str) -> Result<Document<'_>, String> {
    let document = bounded_xml(svg).ok_or("SVG is malformed or exceeds its resource limit")?;
    if document.root_element().tag_name().name() != "svg" {
        return Err("expected a document rooted at SVG".into());
    }
    for node in document.descendants() {
        if node.is_pi() {
            return Err("SVG processing instructions are unsupported".into());
        }
        if node.is_element() {
            validate_svg_element(node)?;
        }
    }
    Ok(document)
}

fn validate_svg_element(node: Node<'_, '_>) -> Result<(), String> {
    let tag = node.tag_name();
    if !matches!(tag.namespace(), Some(SVG) | None)
        || matches!(
            tag.name(),
            "script"
                | "foreignObject"
                | "animate"
                | "animateColor"
                | "animateMotion"
                | "animateTransform"
                | "set"
                | "discard"
                | "handler"
        )
    {
        return Err(format!(
            "SVG element {} does not have a portable static rendering",
            tag.name()
        ));
    }
    if tag.name() == "style" {
        let css: String = node
            .children()
            .filter(Node::is_text)
            .filter_map(|child| child.text())
            .collect();
        if !safe_css_references(&css) {
            return Err("SVG CSS contains an external or unsupported reference".into());
        }
    }
    for attr in node.attributes() {
        let name = attr.name().to_ascii_lowercase();
        let allowed = match name.as_str() {
            "href" => {
                matches!(
                    attr.namespace(),
                    None | Some("http://www.w3.org/1999/xlink")
                ) && (local_fragment(attr.value())
                    || (matches!(tag.name(), "image" | "feImage")
                        && safe_raster_data_url(attr.value())))
            }
            "src" | "base" => false,
            _ if name.starts_with("on") => false,
            "style" | "fill" | "stroke" | "filter" | "clip-path" | "mask" | "cursor" | "marker"
            | "marker-start" | "marker-mid" | "marker-end" | "color-profile" => {
                safe_css_references(attr.value())
            }
            _ => true,
        };
        if !allowed {
            return Err(format!(
                "SVG attribute {name} contains an external or unsupported reference"
            ));
        }
    }
    Ok(())
}

fn local_fragment(reference: &str) -> bool {
    reference.strip_prefix('#').is_some_and(|id| {
        !id.is_empty()
            && !id.contains(char::is_whitespace)
            && !id.contains(['\'', '"', '(', ')', '\\'])
    })
}

fn safe_css_references(css: &str) -> bool {
    let css = css.to_ascii_lowercase();
    let mut css = css.as_str();
    if css.contains("@import")
        || css.contains('\\')
        || css.contains("/*")
        || css.contains("image(")
        || css.contains("image-set(")
        || css.contains("src(")
        || css.contains("expression(")
    {
        return false;
    }
    while let Some((_, remainder)) = css.split_once("url") {
        css = remainder;
        let Some(argument) = remainder.trim_start().strip_prefix('(') else {
            continue;
        };
        let Some((url, tail)) = argument.split_once(')') else {
            return false;
        };
        let url = url.trim();
        let url = url
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .or_else(|| url.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')))
            .unwrap_or(url);
        if !local_fragment(url)
            && !url
                .strip_prefix("data:font/woff2;base64,")
                .is_some_and(safe_base64)
        {
            return false;
        }
        css = tail;
    }
    true
}

/// Permit only base64 raster data on a raw image reference.
pub fn safe_raster_data_url(src: &str) -> bool {
    let Some((mime, data)) = src.split_once(',') else {
        return false;
    };
    matches!(
        mime,
        "data:image/png;base64"
            | "data:image/jpeg;base64"
            | "data:image/gif;base64"
            | "data:image/webp;base64"
    ) && safe_base64(data)
}

fn safe_base64(data: &str) -> bool {
    !data.is_empty()
        && data.len() as u64 <= limits().asset_bytes
        && data
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
}

/// Validate pass-through relationship XML. Fail closed so no retained part references a removed ID.
pub fn validate_package_relationships(bytes: &[u8]) -> bool {
    let Some(doc) = std::str::from_utf8(bytes).ok().and_then(bounded_xml) else {
        return false;
    };
    let root = doc.root_element();
    root.tag_name().name() == "Relationships"
        && matches!(root.tag_name().namespace(), Some(OPC_RELATIONSHIPS) | None)
        && root.children().filter(Node::is_element).all(|node| {
            node.tag_name().name() == "Relationship"
                && node
                    .attribute("Type")
                    .zip(node.attribute("Target"))
                    .is_some_and(|(kind, target)| match node.attribute("TargetMode") {
                        Some(mode) if mode.eq_ignore_ascii_case("external") => {
                            safe_package_hyperlink(kind, target)
                        }
                        None | Some("Internal") => safe_internal_relationship(kind, target),
                        _ => false,
                    })
        })
}

fn safe_package_hyperlink(kind: &str, target: &str) -> bool {
    matches!(
        kind,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink"
            | "http://purl.oclc.org/ooxml/officeDocument/relationships/hyperlink"
    ) && !target.starts_with('#')
        && safe_hyperlink(target)
}

fn safe_internal_relationship(kind: &str, target: &str) -> bool {
    let lower = kind.to_ascii_lowercase();
    !lower.contains("vbaproject")
        && !lower.contains("vbadata")
        && !lower.contains("activex")
        && !lower.contains("/control")
        && !lower.contains("oleobject")
        && !lower.contains("attachedtoolbars")
        && !lower.contains("customxml")
        && safe_internal_target(target)
}

fn safe_internal_target(target: &str) -> bool {
    let bytes = target.as_bytes();
    let bad_percent = bytes.iter().enumerate().any(|(i, &b)| {
        b == b'%'
            && match bytes
                .get(i + 1)
                .zip(bytes.get(i + 2))
                .and_then(|(&h, &l)| (h as char).to_digit(16).zip((l as char).to_digit(16)))
            {
                Some((high, low)) => {
                    matches!((high << 4) | low, 0..=31 | 37 | 47 | 58 | 92 | 127)
                }
                None => true,
            }
    });
    !target.is_empty()
        && !target.starts_with("//")
        && !target.contains([':', '\\'])
        && !target.chars().any(char::is_control)
        && !bad_percent
}

fn is_forbidden_active_part(path: &str) -> bool {
    path.contains("vbaproject")
        || path.contains("activex")
        || path.contains("oleobject")
        || path.ends_with(".bin")
        || path.ends_with(".vba")
        || path.ends_with(".ocx")
        || path.ends_with(".exe")
        || path.ends_with(".dll")
        || path.ends_with(".js")
        || path.ends_with(".mjs")
        || path.ends_with(".html")
        || path.ends_with(".htm")
        || path.ends_with(".xhtml")
}

/// Validate package parts whose content can carry executable or external references.
pub fn validate_package_part(path: &str, bytes: &[u8]) -> bool {
    validate_package_part_with_mime(path, None, bytes)
}

/// Return the first template part rejected by its file name, bytes, or declared type.
pub fn invalid_template_part<'a>(
    parts: &'a [TemplateZipEntry],
    defaults: &[(String, String)],
    overrides: &[(String, String)],
) -> Option<&'a str> {
    fn by_key(entries: &[(String, String)]) -> HashMap<String, Option<&str>> {
        let mut types = HashMap::new();
        for (key, mime) in entries {
            let key = key.trim_start_matches('/').to_ascii_lowercase();
            let entry = types.entry(key).or_insert(Some(mime.as_str()));
            if entry.is_some_and(|first| !first.eq_ignore_ascii_case(mime)) {
                *entry = None;
            }
        }
        types
    }

    let defaults = by_key(defaults);
    let overrides = by_key(overrides);
    parts.iter().find_map(|part| {
        let path = part.zip_path.to_ascii_lowercase();
        let declared = overrides.get(&path).or_else(|| {
            let (_, extension) = path.rsplit_once('.')?;
            defaults.get(extension)
        });
        if declared == Some(&None)
            || !validate_package_part_with_mime(
                &part.zip_path,
                declared.copied().flatten(),
                &part.bytes,
            )
        {
            Some(part.zip_path.as_str())
        } else {
            None
        }
    })
}

/// Validate a package part by both path and declared OPC MIME type.
pub fn validate_package_part_with_mime(path: &str, mime: Option<&str>, bytes: &[u8]) -> bool {
    let path = path.to_ascii_lowercase();
    let mime = mime.unwrap_or_default().to_ascii_lowercase();
    if is_forbidden_active_part(&path) || is_forbidden_mime(&mime) || path.ends_with(".svgz") {
        return false;
    }
    let relationships = path.ends_with(".rels")
        || mime == "application/vnd.openxmlformats-package.relationships+xml";
    let svg = path.ends_with(".svg") || mime.contains("svg");
    if relationships && svg {
        return false;
    }
    if path.ends_with(".glb") || mime == crate::model3d::CONTENT_TYPE {
        !relationships && !svg && crate::model3d::glb_document(bytes).is_some()
    } else if relationships {
        validate_package_relationships(bytes)
    } else if svg {
        std::str::from_utf8(bytes).is_ok_and(safe_svg)
    } else if path.ends_with(".vtt") || mime == "text/vtt" {
        crate::captions::valid_webvtt(bytes)
    } else if path.ends_with(".xml")
        || mime.ends_with("+xml")
        || matches!(mime.as_str(), "application/xml" | "text/xml")
    {
        safe_package_xml(bytes)
    } else {
        true
    }
}

fn safe_package_xml(bytes: &[u8]) -> bool {
    let Some(document) = std::str::from_utf8(bytes).ok().and_then(bounded_xml) else {
        return false;
    };
    document.descendants().filter(Node::is_element).all(|node| {
        let tag = node.tag_name();
        match tag.name() {
            "hlinkClick" | "hlinkMouseOver" => {
                node.attribute("action").is_none_or(safe_powerpoint_action)
            }
            // The slide element itself can expose an embeddable object or control.
            "oleObj" | "control" => !matches!(
                tag.namespace(),
                Some(PRESENTATIONML | STRICT_PRESENTATIONML)
            ),
            _ => true,
        }
    })
}

// PowerPoint actions live in DrawingML, independently of the relationships table.
fn safe_powerpoint_action(action: &str) -> bool {
    [
        "",
        "ppaction://noaction",
        "ppaction://media",
        "ppaction://hlinksldjump",
        "ppaction://hlinkshowjump?jump=firstslide",
        "ppaction://hlinkshowjump?jump=lastslide",
        "ppaction://hlinkshowjump?jump=nextslide",
        "ppaction://hlinkshowjump?jump=previousslide",
        "ppaction://hlinkshowjump?jump=lastslideviewed",
        "ppaction://hlinkshowjump?jump=endshow",
    ]
    .iter()
    .any(|allowed| action.eq_ignore_ascii_case(allowed))
        || crate::links::parse_custom_show_action(action).is_some()
}

fn is_forbidden_mime(mime: &str) -> bool {
    mime.contains("vba")
        || mime.contains("activex")
        || mime.contains("oleobject")
        || mime.contains("macroenabled")
        || mime.contains("javascript")
        || mime.contains("ecmascript")
        || mime.contains("text/html")
        || mime.contains("application/xhtml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_references_are_self_contained() {
        assert!(safe_svg(
            r##"<svg xmlns="http://www.w3.org/2000/svg"><style>.mark { fill: url(#gradient) }</style><path class="mark"/></svg>"##
        ));
        assert!(!safe_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="illustration.png"/></svg>"#
        ));
        assert!(!safe_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg"><style>.mark { fill: url(https://example.invalid/gradient.svg) }</style></svg>"#
        ));
        assert!(!safe_svg(
            r#"<svg xmlns="http://www.w3.org/2000/svg"><image href="data:image/svg+xml;base64,AAAA"/></svg>"#
        ));
    }

    #[test]
    fn reports_svg_fallback_gradient_opacity_and_spread() {
        let svg = r##"<svg><defs><linearGradient id="paint" spreadMethod="repeat"><stop offset="0" stop-color="#123456" stop-opacity="0.25"/></linearGradient></defs><rect width="10" height="10" fill="url(#paint)"/></svg>"##;
        let notes = svg_fallback_notes(svg);
        assert!(
            notes.iter().any(|note| note.contains("opacity attributes")),
            "{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|note| note.contains("non-padding spread methods")),
            "{notes:?}"
        );
    }

    #[test]
    fn imported_relationships_keep_user_links_and_reject_linked_resources() {
        let hyperlink =
            "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
        let image = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
        let relationship = |kind, target, mode| {
            format!(
                r#"<Relationships xmlns="{OPC_RELATIONSHIPS}"><Relationship Id="rId1" Type="{kind}" Target="{target}" TargetMode="{mode}"/></Relationships>"#
            )
        };
        assert!(validate_package_relationships(
            relationship(hyperlink, "https://example.invalid/handbook", "External").as_bytes()
        ));
        assert!(validate_package_relationships(
            relationship(image, "../media/local.png", "Internal").as_bytes()
        ));
        assert!(!validate_package_relationships(
            relationship(image, "https://example.invalid/logo.png", "External").as_bytes()
        ));
        let vba = "http://schemas.microsoft.com/office/2006/relationships/vbaProject";
        assert!(!validate_package_relationships(
            relationship(vba, "../vbaProject.bin", "Internal").as_bytes()
        ));
        assert!(!validate_package_relationships(
            relationship(image, "../media/pic.png%", "Internal").as_bytes()
        ));
        assert!(!validate_package_part("ppt/vbaProject.bin", b"MZ"));
        assert!(!validate_package_part("ppt/activeX/activeX1.xml", b"<x/>"));
        assert!(!validate_package_part(
            "ppt/embeddings/oleObject1.bin",
            b"OLE"
        ));
    }

    #[test]
    fn imported_drawingml_accepts_only_approved_actions() {
        let drawing = |action| {
            format!(
                r#"<a:hlinkClick xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" action="{action}"/>"#
            )
        };
        assert!(validate_package_part(
            "ppt/slides/slide1.xml",
            drawing("ppaction://hlinksldjump").as_bytes()
        ));
        assert!(validate_package_part(
            "ppt/slides/slide1.xml",
            drawing("ppaction://customshow?id=8&amp;return=true").as_bytes()
        ));
        assert!(!validate_package_part(
            "ppt/slides/slide1.xml",
            drawing("ppaction://customshow?id=8&amp;macro=run").as_bytes()
        ));
        assert!(!validate_package_part(
            "ppt/slides/slide1.xml",
            drawing("urn:unsupported").as_bytes()
        ));
    }

    #[test]
    fn copied_slides_allow_static_shapes_and_reject_active_objects() {
        let slide =
            |namespace, element| format!(r#"<p:sld xmlns:p="{namespace}"><p:{element}/></p:sld>"#);
        for namespace in [PRESENTATIONML, STRICT_PRESENTATIONML] {
            assert!(validate_package_part(
                "ppt/slides/slide1.xml",
                slide(namespace, "sp").as_bytes()
            ));
            for element in ["oleObj", "control"] {
                assert!(!validate_package_part(
                    "ppt/slides/slide1.xml",
                    slide(namespace, element).as_bytes()
                ));
            }
        }
    }
}
