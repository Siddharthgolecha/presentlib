//! Minimal XML element builder used by the OOXML emitters.
//!
//! Elements are composed as a tree and serialized once with [`quick_xml::Writer`], so tag
//! structure is always well-formed and attribute values and text are always escaped.
//! Output is compact (no inserted whitespace), keeping generated parts byte-stable.
//!
//! ```
//! use presentlib_xml::El;
//!
//! let xml = El::new("a:off").attr("x", 10).attr("y", 20).to_xml();
//! assert_eq!(xml, r#"<a:off x="10" y="20"/>"#);
//! ```

use std::borrow::Cow;
use std::fmt::Display;
use std::io::Write;

use quick_xml::Writer;
use quick_xml::events::{BytesEnd, BytesStart, BytesText, Event};

/// Declaration emitted at the top of every OOXML part.
pub const XML_DECLARATION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;

/// A child of an [`El`].
#[derive(Debug, Clone)]
enum Child {
    Element(El),
    /// Character data; escaped on serialization.
    Text(String),
    /// Pre-rendered markup, inserted verbatim.
    Raw(String),
}

/// An XML element under construction.
#[derive(Debug, Clone)]
pub struct El {
    name: Cow<'static, str>,
    attrs: Vec<(Cow<'static, str>, String)>,
    children: Vec<Child>,
}

impl El {
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self {
            name: name.into(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Add an attribute. The value is escaped on serialization; order of calls is preserved.
    #[must_use]
    pub fn attr(mut self, name: impl Into<Cow<'static, str>>, value: impl Display) -> Self {
        self.attrs.push((name.into(), value.to_string()));
        self
    }

    /// Add an attribute only when `value` is `Some`.
    #[must_use]
    pub fn attr_opt(self, name: impl Into<Cow<'static, str>>, value: Option<impl Display>) -> Self {
        match value {
            Some(v) => self.attr(name, v),
            None => self,
        }
    }

    /// Append a child element.
    #[must_use]
    pub fn child(mut self, child: El) -> Self {
        self.children.push(Child::Element(child));
        self
    }

    #[must_use]
    pub fn first_child(mut self, child: El) -> Self {
        self.children.insert(0, Child::Element(child));
        self
    }

    /// Append a child element only when `child` is `Some`.
    #[must_use]
    pub fn child_opt(self, child: Option<El>) -> Self {
        match child {
            Some(c) => self.child(c),
            None => self,
        }
    }

    /// Append several child elements.
    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = El>) -> Self {
        self.children
            .extend(children.into_iter().map(Child::Element));
        self
    }

    /// Append escaped character data.
    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.children.push(Child::Text(text.into()));
        self
    }

    /// Append pre-rendered markup verbatim (empty strings are ignored).
    ///
    /// The caller is responsible for the fragment being well-formed.
    #[must_use]
    pub fn raw(mut self, fragment: impl Into<String>) -> Self {
        let fragment = fragment.into();
        if !fragment.is_empty() {
            self.children.push(Child::Raw(fragment));
        }
        self
    }

    /// Serialize to a compact XML string.
    pub fn to_xml(&self) -> String {
        let mut writer = Writer::new(Vec::new());
        self.write_to(&mut writer);
        // quick-xml only emits UTF-8 produced from `&str` inputs.
        String::from_utf8(writer.into_inner()).unwrap_or_default()
    }

    /// Serialize as a standalone UTF-8 document with the standard XML declaration.
    pub fn to_document(&self) -> String {
        format!("{XML_DECLARATION}\n{}\n", self.to_xml())
    }

    fn start_tag(&self) -> BytesStart<'_> {
        let mut start = BytesStart::new(self.name.as_ref());
        for (name, value) in &self.attrs {
            start.push_attribute((name.as_ref(), value.as_str()));
        }
        start
    }

    fn write_to(&self, writer: &mut Writer<Vec<u8>>) {
        // Writing into an in-memory Vec cannot fail.
        if self.children.is_empty() {
            let _ = writer.write_event(Event::Empty(self.start_tag()));
            return;
        }
        let _ = writer.write_event(Event::Start(self.start_tag()));
        for child in &self.children {
            match child {
                Child::Element(el) => el.write_to(writer),
                Child::Text(text) => {
                    let _ = writer.write_event(Event::Text(BytesText::new(text)));
                }
                Child::Raw(raw) => {
                    let _ = writer.get_mut().write_all(raw.as_bytes());
                }
            }
        }
        let _ = writer.write_event(Event::End(BytesEnd::new(self.name.as_ref())));
    }
}

impl Display for El {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.to_xml())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_element_is_self_closing_without_space() {
        assert_eq!(El::new("a:noFill").to_xml(), "<a:noFill/>");
    }

    #[test]
    fn attributes_keep_insertion_order_and_are_escaped() {
        let xml = El::new("p:cNvPr")
            .attr("id", 3)
            .attr("name", "a<b & \"c\" 'd'")
            .to_xml();
        assert_eq!(
            xml,
            r#"<p:cNvPr id="3" name="a&lt;b &amp; &quot;c&quot; &apos;d&apos;"/>"#
        );
    }

    #[test]
    fn nested_children_and_text() {
        let xml = El::new("a:r")
            .child(El::new("a:rPr").attr("b", 1))
            .child(El::new("a:t").text("x < y"))
            .to_xml();
        assert_eq!(xml, r#"<a:r><a:rPr b="1"/><a:t>x &lt; y</a:t></a:r>"#);
    }

    #[test]
    fn raw_fragments_are_inserted_verbatim_and_empty_raw_is_ignored() {
        let xml = El::new("a:ln").raw("<a:noFill/>").raw("").to_xml();
        assert_eq!(xml, "<a:ln><a:noFill/></a:ln>");
        assert_eq!(El::new("a:ln").raw("").to_xml(), "<a:ln/>");
    }

    #[test]
    fn document_has_declaration_and_trailing_newline() {
        let doc = El::new("a:x").to_document();
        assert_eq!(
            doc,
            "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<a:x/>\n"
        );
    }

    #[test]
    fn optional_helpers_skip_none() {
        let xml = El::new("a:x")
            .attr_opt("k", None::<i32>)
            .attr_opt("v", Some(2))
            .child_opt(None)
            .to_xml();
        assert_eq!(xml, r#"<a:x v="2"/>"#);
    }
}
