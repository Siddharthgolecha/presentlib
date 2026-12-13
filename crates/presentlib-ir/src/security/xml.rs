use roxmltree::{Document, Node, ParsingOptions};

use super::{limits, safe_hyperlink};

const SVG: &str = "http://www.w3.org/2000/svg";
const OPC_RELATIONSHIPS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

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
                        None | Some("Internal") => safe_internal_target(target),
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

fn safe_internal_target(target: &str) -> bool {
    !target.is_empty()
        && !target.starts_with("//")
        && !target.contains([':', '\\'])
        && !target.chars().any(char::is_control)
        && !target.as_bytes().windows(3).any(|bytes| {
            bytes[0] == b'%'
                && match (bytes[1] as char)
                    .to_digit(16)
                    .zip((bytes[2] as char).to_digit(16))
                {
                    Some((high, low)) => {
                        matches!((high << 4) | low, 0..=31 | 37 | 47 | 58 | 92 | 127)
                    }
                    None => true,
                }
        })
}

/// Validate package parts whose content can carry executable or external references.
pub fn validate_package_part(path: &str, bytes: &[u8]) -> bool {
    let path = path.to_ascii_lowercase();
    if path.ends_with(".rels") {
        validate_package_relationships(bytes)
    } else if path.ends_with(".svgz") {
        false
    } else if path.ends_with(".svg") {
        std::str::from_utf8(bytes).is_ok_and(safe_svg)
    } else {
        true
    }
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
    }
}
