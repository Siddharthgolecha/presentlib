//! Lightweight XML tree built on `quick-xml` for OOXML parsing.

use quick_xml::events::Event;
use quick_xml::name::ResolveResult;
use quick_xml::{NsReader, XmlVersion};

const DRAWINGML_MAIN_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const REL_NS: &[u8] = b"http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const STRICT_REL_NS: &[u8] = b"http://purl.oclc.org/ooxml/officeDocument/relationships";

#[derive(Debug, Clone)]
pub struct XmlNode {
    pub local_name: String,
    pub namespace: Option<&'static str>,
    pub transition_duration: Option<String>,
    pub compatible_choice: bool,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<XmlChild>,
}

#[derive(Debug, Clone)]
pub enum XmlChild {
    Element(XmlNode),
    Text(String),
}

impl XmlNode {
    pub fn attr(&self, key: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    /// Match by local name when the caller deliberately accepts any attribute prefix.
    pub fn attr_local(&self, key: &str) -> Option<&str> {
        self.attr(key).or_else(|| {
            self.attrs
                .iter()
                .find(|(name, _)| strip_ns(name) == key)
                .map(|(_, value)| value.as_str())
        })
    }

    pub fn attr_i64(&self, key: &str) -> Option<i64> {
        self.attr(key)?.trim().parse::<i64>().ok()
    }

    pub fn attr_f32(&self, key: &str) -> Option<f32> {
        self.attr(key)?.trim().parse::<f32>().ok()
    }

    pub fn children_elements(&self) -> impl Iterator<Item = &XmlNode> {
        self.children.iter().filter_map(|c| match c {
            XmlChild::Element(e) => Some(e),
            XmlChild::Text(_) => None,
        })
    }

    pub fn child(&self, local: &str) -> Option<&XmlNode> {
        self.children_elements().find(|e| e.local_name == local)
    }

    pub fn children_named<'a>(&'a self, local: &'a str) -> impl Iterator<Item = &'a XmlNode> {
        self.children_elements()
            .filter(move |e| e.local_name == local)
    }

    pub fn find_descendant(&self, local: &str) -> Option<&XmlNode> {
        for child in self.children_elements() {
            if child.local_name == local {
                return Some(child);
            }
            if let Some(found) = child.find_descendant(local) {
                return Some(found);
            }
        }
        None
    }

    pub fn find_all_descendants<'a>(&'a self, local: &str, out: &mut Vec<&'a XmlNode>) {
        for child in self.children_elements() {
            if child.local_name == local {
                out.push(child);
            }
            child.find_all_descendants(local, out);
        }
    }

    pub fn text_content(&self) -> String {
        let mut out = String::new();
        self.collect_text(&mut out);
        out
    }

    fn collect_text(&self, out: &mut String) {
        for child in &self.children {
            match child {
                XmlChild::Text(t) => out.push_str(t),
                XmlChild::Element(e) => e.collect_text(out),
            }
        }
    }

    fn push_text(&mut self, text: &str) {
        if let Some(XmlChild::Text(last)) = self.children.last_mut() {
            last.push_str(text);
        } else {
            self.children.push(XmlChild::Text(text.to_owned()));
        }
    }
}

pub fn strip_ns(name: &str) -> &str {
    name.rsplit_once(':')
        .map(|(_, local)| local)
        .unwrap_or(name)
}

pub fn parse_xml(xml: &str) -> Result<XmlNode, String> {
    let limits = presentlib_ir::security::limits();
    let max_depth = limits.html_depth.clamp(1, 256);
    let mut remaining_document_nodes = limits.template_nodes;
    let mut aggregate_exhausted = false;
    parse_xml_with_budgets(
        xml,
        &mut remaining_document_nodes,
        None,
        &mut aggregate_exhausted,
        max_depth,
    )
}

pub(crate) fn parse_xml_with_budgets(
    xml: &str,
    remaining_document_nodes: &mut usize,
    mut remaining_aggregate_nodes: Option<&mut usize>,
    aggregate_exhausted: &mut bool,
    max_depth: usize,
) -> Result<XmlNode, String> {
    let mut reader = NsReader::from_str(xml);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<XmlNode> = Vec::new();
    let mut root: Option<XmlNode> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                if let Some(remaining) = remaining_aggregate_nodes.as_deref_mut()
                    && *remaining == 0
                {
                    *aggregate_exhausted = true;
                    return Err("XML package node count limit exceeded".into());
                }
                if *remaining_document_nodes == 0 {
                    return Err("XML node count limit exceeded".into());
                }
                *remaining_document_nodes -= 1;
                if let Some(remaining) = remaining_aggregate_nodes.as_deref_mut() {
                    *remaining -= 1;
                }
                if stack.len() >= max_depth {
                    return Err("XML nesting depth limit exceeded".into());
                }
                let node = element_from_bytes(&e, &reader)?;
                stack.push(node);
            }
            Ok(Event::Empty(e)) => {
                if let Some(remaining) = remaining_aggregate_nodes.as_deref_mut()
                    && *remaining == 0
                {
                    *aggregate_exhausted = true;
                    return Err("XML package node count limit exceeded".into());
                }
                if *remaining_document_nodes == 0 {
                    return Err("XML node count limit exceeded".into());
                }
                *remaining_document_nodes -= 1;
                if let Some(remaining) = remaining_aggregate_nodes.as_deref_mut() {
                    *remaining -= 1;
                }
                let node = element_from_bytes(&e, &reader)?;
                if let Some(parent) = stack.last_mut() {
                    parent.children.push(XmlChild::Element(node));
                } else {
                    root = Some(node);
                }
            }
            Ok(Event::Text(e)) => {
                if let Some(parent) = stack.last_mut() {
                    parent.push_text(&String::from_utf8_lossy(e.as_ref()));
                }
            }
            Ok(Event::GeneralRef(e)) => {
                if let Some(parent) = stack.last_mut() {
                    let literal = format!("&{};", String::from_utf8_lossy(e.as_ref()));
                    let text = quick_xml::escape::unescape(&literal)
                        .unwrap_or(std::borrow::Cow::Borrowed(&literal));
                    parent.push_text(&text);
                }
            }
            Ok(Event::CData(e)) => {
                if let Some(parent) = stack.last_mut() {
                    parent.push_text(&String::from_utf8_lossy(e.as_ref()));
                }
            }
            Ok(Event::End(_)) => {
                if let Some(finished) = stack.pop() {
                    if let Some(parent) = stack.last_mut() {
                        parent.children.push(XmlChild::Element(finished));
                    } else {
                        root = Some(finished);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(e) => return Err(format!("XML parse error: {e}")),
        }
    }

    root.ok_or_else(|| "empty XML document".to_string())
}

fn element_from_bytes(
    e: &quick_xml::events::BytesStart<'_>,
    reader: &NsReader<&[u8]>,
) -> Result<XmlNode, String> {
    let raw_name = String::from_utf8_lossy(e.name().as_ref()).into_owned();
    let local_name = strip_ns(&raw_name).to_string();
    let (namespace, _) = reader.resolver().resolve_element(e.name());
    let namespace = match namespace {
        ResolveResult::Bound(uri) if uri.as_ref() == crate::math::OMML_NS.as_bytes() => {
            Some(crate::math::OMML_NS)
        }
        ResolveResult::Bound(uri)
            if uri.as_ref() == presentlib_ir::model3d::NAMESPACE.as_bytes() =>
        {
            Some(presentlib_ir::model3d::NAMESPACE)
        }
        ResolveResult::Bound(uri) if uri.as_ref() == DRAWINGML_MAIN_NS.as_bytes() => {
            Some(DRAWINGML_MAIN_NS)
        }
        ResolveResult::Bound(uri) => crate::slide::zoom::known_namespace(uri.as_ref())
            .or_else(|| crate::transitions::known_namespace(uri.as_ref())),
        _ => None,
    };
    let mut transition_duration = None;
    let mut compatible_choice = false;
    let mut attrs = Vec::new();
    for attr in e.attributes().flatten() {
        let (namespace, local) = reader.resolver().resolve_attribute(attr.key);
        let key = if matches!(namespace, ResolveResult::Bound(uri) if matches!(uri.as_ref(), REL_NS | STRICT_REL_NS))
        {
            format!("r:{}", String::from_utf8_lossy(local.as_ref()))
        } else {
            String::from_utf8_lossy(attr.key.as_ref()).into_owned()
        };
        let val = attr
            .decoded_and_normalized_value(XmlVersion::Implicit1_0, reader.decoder())
            .map(|c| c.into_owned())
            .unwrap_or_else(|_| String::from_utf8_lossy(&attr.value).into_owned());
        if local_name == "transition" {
            let (ns, local) = reader.resolver().resolve_attribute(attr.key);
            if local.as_ref() == b"dur"
                && matches!(
                    ns, ResolveResult::Bound(uri)
                        if uri.as_ref() == presentlib_ir::transition::OFFICE_2010_NS.as_bytes()
                )
            {
                transition_duration = Some(val.clone());
            }
        }
        if local_name == "Choice" && key == "Requires" && !val.trim().is_empty() {
            compatible_choice = val.split_ascii_whitespace().all(|prefix| {
                let mut name = prefix.as_bytes().to_vec();
                name.extend_from_slice(b":_");
                let (resolved, _) = reader.resolver().resolve_element(quick_xml::name::QName(&name));
                matches!(resolved, ResolveResult::Bound(uri) if crate::transitions::compatible_namespace(uri.as_ref()))
            });
        }
        attrs.push((key, val));
    }
    Ok(XmlNode {
        local_name,
        namespace,
        transition_duration,
        compatible_choice,
        attrs,
        children: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::{parse_xml, parse_xml_with_budgets};

    #[test]
    fn unqualified_attribute_lookup_does_not_consume_prefixed_attributes() {
        let node = parse_xml(r#"<ptLight xmlns:x="urn:foreign" x:rad="22000"/>"#).unwrap();
        assert_eq!(node.attr("rad"), None);
        assert_eq!(node.attr_i64("rad"), None);
        assert_eq!(node.attr_local("rad"), Some("22000"));
    }

    #[test]
    fn smartart_relationship_attributes_accept_alternate_prefixes() {
        let node = parse_xml(r#"<relIds xmlns:q="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:x="urn:foreign" x:dm="wrong" q:dm="rId2" q:cs="rId3"/>"#).unwrap();
        assert_eq!(node.attr("r:dm"), Some("rId2"));
        assert_eq!(node.attr("r:cs"), Some("rId3"));
        assert_eq!(node.attr("dm"), None);
    }

    #[test]
    fn text_preserves_named_and_numeric_xml_references() {
        let xml = "<t>Tea &amp; coffee &#x2615; &#38; milk<![CDATA[ & biscuits]]></t>";
        assert_eq!(
            parse_xml(xml).unwrap().text_content(),
            "Tea & coffee ☕ & milk & biscuits"
        );
    }

    #[test]
    fn per_document_budget_is_enforced_while_nodes_charge_the_aggregate() {
        let mut aggregate_remaining = 8;
        let mut document_remaining = 2;
        let mut aggregate_exhausted = false;
        assert!(
            parse_xml_with_budgets(
                "<r><a/><b/></r>",
                &mut document_remaining,
                Some(&mut aggregate_remaining),
                &mut aggregate_exhausted,
                8,
            )
            .is_err()
        );
        assert_eq!(document_remaining, 0);
        assert_eq!(aggregate_remaining, 6);
        assert!(!aggregate_exhausted);

        let mut next_document_remaining = 2;
        assert!(
            parse_xml_with_budgets(
                "<r><a/></r>",
                &mut next_document_remaining,
                Some(&mut aggregate_remaining),
                &mut aggregate_exhausted,
                8,
            )
            .is_ok()
        );
        assert_eq!(aggregate_remaining, 4);
    }
}
