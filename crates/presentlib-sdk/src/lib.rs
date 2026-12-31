pub mod diag;
pub mod session;
use serde::{Deserialize, Serialize};
use session::{Request, Session};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Presentation {
    pub version: u32,
    pub title: String,
    pub slides: Vec<Slide>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slide {
    pub id: String,
    #[serde(default)]
    pub fade: bool,
    #[serde(default)]
    pub notes: String,
    pub children: Vec<Element>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    H1,
    P,
    Span,
    Row,
    Column,
    Grid,
    Box,
    Shape,
    Img,
    Table,
    Tr,
    Td,
    Chart,
    Series,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Element {
    pub kind: Kind,
    pub id: String,
    #[serde(default)]
    pub attrs: BTreeMap<String, String>,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub children: Vec<Element>,
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn register<'a>(ids: &mut BTreeSet<&'a str>, id: &'a str) -> Result<(), String> {
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        || !ids.insert(id)
    {
        return Err(format!("Invalid or duplicate ID: {id}"));
    }
    Ok(())
}

impl Element {
    fn write<'a>(
        &'a self,
        out: &mut String,
        ids: &mut BTreeSet<&'a str>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > 48 || ids.len() >= session::MAX_NODES {
            return Err("Document complexity limit exceeded".into());
        }
        register(ids, &self.id)?;
        let tag = serde_json::to_value(&self.kind).map_err(|e| e.to_string())?;
        let tag = tag.as_str().ok_or("Invalid element")?;
        out.push_str(&format!("<{tag} id=\"{}\"", self.id));
        for (key, value) in &self.attrs {
            match key.as_str() {
                "flex" | "categories" | "fill" | "gap" | "padding" | "width" | "height"
                | "align" | "color" | "font-size" | "font-weight" | "background" | "src"
                | "kind" | "values" | "name" | "animate" | "columns" | "position" | "left"
                | "top" => (),
                _ => return Err(format!("Unsupported attribute: {key}")),
            }
            out.push_str(&format!(" {key}=\"{}\"", escape(value)));
        }
        out.push('>');
        out.push_str(&escape(&self.text));
        for child in &self.children {
            child.write(out, ids, depth + 1)?;
        }
        out.push_str(&format!("</{tag}>"));
        Ok(())
    }
}

impl Presentation {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            version: 1,
            title: title.into(),
            slides: vec![],
        }
    }

    pub fn add_slide(&mut self, id: impl Into<String>) -> &mut Slide {
        self.slides.push(Slide {
            id: id.into(),
            fade: false,
            notes: String::new(),
            children: vec![],
        });
        self.slides.last_mut().expect("just inserted")
    }

    pub fn request(&self) -> Result<Request, String> {
        if self.version != 1 || self.slides.is_empty() || self.slides.len() > session::MAX_SLIDES {
            return Err("Expected version 1 and 1 to 200 slides".into());
        }
        let mut ids = BTreeSet::new();
        let mut html = format!("<deck size=\"16:9\" title=\"{}\">", escape(&self.title));
        for slide in &self.slides {
            register(&mut ids, &slide.id)?;
            let transition = if slide.fade {
                " transition=\"fade\""
            } else {
                ""
            };
            html.push_str(&format!(
                "<slide id=\"{}\" name=\"{}\"{transition}>",
                slide.id, slide.id
            ));
            for node in &slide.children {
                node.write(&mut html, &mut ids, 1)?;
            }
            if !slide.notes.is_empty() {
                html.push_str(&format!("<notes>{}</notes>", escape(&slide.notes)));
            }
            html.push_str("</slide>");
        }
        html.push_str("</deck>");
        if html.len() > session::MAX_SOURCE_BYTES || html.contains("{{") || html.contains("{%") {
            return Err("Oversized document or template expression".into());
        }
        let entry = "deck.html".to_owned();
        Ok(Request {
            files: BTreeMap::from([(entry.clone(), html)]),
            entry,
            show_boxes: false,
        })
    }
}

pub fn document_request(json: &str) -> Result<Request, String> {
    if json.len() > session::MAX_SOURCE_BYTES {
        return Err("Document exceeds source limit".into());
    }
    serde_json::from_str::<Presentation>(json)
        .map_err(|e| e.to_string())?
        .request()
}

pub fn build_document(json: &str) -> Result<Vec<u8>, String> {
    Session::new(None)
        .compile_pptx(&document_request(json)?)
        .map_err(|errors| serde_json::to_string(&errors).unwrap_or_default())
}

#[test]
fn editable_document() {
    let source = include_str!("../../../examples/sdk/results.json");
    assert!(build_document(source).unwrap().starts_with(b"PK"));
    assert!(document_request(&source.replace("margin", "revenue")).is_err());
}

#[test]
fn shared_layout_exports() {
    let request = document_request(include_str!("../../../examples/sdk/results.json")).unwrap();
    let mut session = Session::new(None);
    let mut prepared = session.prepare(&request, false).unwrap();
    assert_eq!(prepared.svgs().unwrap().len(), 2);
    let bytes = prepared.pptx_bytes().unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let xml = std::io::read_to_string(archive.by_name("ppt/slides/slide1.xml").unwrap()).unwrap();
    assert!(xml.contains("Revenue grew") && xml.contains("<p:transition"));
    let second =
        std::io::read_to_string(archive.by_name("ppt/slides/slide2.xml").unwrap()).unwrap();
    assert!(second.contains("<a:tbl>") && second.contains("<c:chart"));
    assert!(archive.by_name("ppt/notesSlides/notesSlide1.xml").is_ok());
}

impl Element {
    pub fn new(kind: Kind, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
            attrs: BTreeMap::new(),
            text: String::new(),
            children: Vec::new(),
        }
    }

    #[must_use]
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self
    }

    #[must_use]
    pub fn attr(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.attrs.insert(name.into(), value.into());
        self
    }

    pub fn add(&mut self, child: Element) -> &mut Element {
        self.children.push(child);
        self.children.last_mut().expect("just inserted")
    }
}

impl Slide {
    pub fn add(&mut self, child: Element) -> &mut Element {
        self.children.push(child);
        self.children.last_mut().expect("just inserted")
    }
}

impl Presentation {
    pub fn compile<'a>(
        &self,
        session: &'a mut Session,
        strict: bool,
    ) -> Result<session::CompiledPresentation<'a>, Vec<diag::Diagnostic>> {
        let request = self
            .request()
            .map_err(|message| vec![diag::Diagnostic::error("invalid-document", message)])?;
        session.prepare(&request, strict)
    }
}

pub fn parse_slide(json: &str) -> Result<Slide, String> {
    if json.len() > session::MAX_SOURCE_BYTES {
        return Err("Slide exceeds source limit".into());
    }
    serde_json::from_str(json).map_err(|error| error.to_string())
}

/// Compile a static virtual project using the same limits as the worker.
pub fn project_request(json: &str) -> Result<Request, String> {
    if json.len() > session::MAX_SOURCE_BYTES * 6 {
        return Err("Project exceeds encoded request limit".into());
    }
    serde_json::from_str(json).map_err(|error| error.to_string())
}

pub fn export_project(json: &str, strict: bool) -> Result<Vec<u8>, String> {
    let request = project_request(json)?;
    let mut session = Session::new(None);
    let mut compiled = session.prepare(&request, strict).map_err(diagnostic_json)?;
    compiled.pptx_bytes().map_err(diagnostic_json)
}

pub fn preview_project(json: &str, strict: bool) -> Result<Vec<String>, String> {
    let request = project_request(json)?;
    let mut session = Session::new(None);
    let mut compiled = session.prepare(&request, strict).map_err(diagnostic_json)?;
    compiled.svgs().map_err(diagnostic_json)
}

fn diagnostic_json(errors: Vec<diag::Diagnostic>) -> String {
    serde_json::to_string(&errors).unwrap_or_else(|e| e.to_string())
}
