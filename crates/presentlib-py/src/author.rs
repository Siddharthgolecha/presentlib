//! Python ownership and conversion only. All elements are SDK authoring objects.
use presentlib_sdk::{Element, Kind, Presentation as Deck};
use pyo3::{
    exceptions::{PyRuntimeError, PyValueError},
    prelude::*,
    types::{PyBytes, PyDict},
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

type Shared = Arc<Mutex<Deck>>;
fn lock(deck: &Shared) -> PyResult<MutexGuard<'_, Deck>> {
    deck.lock()
        .map_err(|_| PyRuntimeError::new_err("Presentation unavailable"))
}

/// An ordered presentation. Slide and element references are anchored by stable IDs.
#[pyclass(module = "presentlib_rs")]
pub struct Presentation {
    deck: Shared,
}

#[pyclass(module = "presentlib_rs", subclass)]
pub struct Container {
    deck: Shared,
    slide: String,
    // Children are append-only. Moving a slide preserves all child indices.
    path: Vec<usize>,
}

#[pyclass(module="presentlib_rs",extends=Container)]
pub struct Slide;

impl Container {
    fn append(&self, child: Element) -> PyResult<Self> {
        let mut deck = lock(&self.deck)?;
        let slide = deck
            .slide_mut(&self.slide)
            .ok_or_else(|| PyValueError::new_err("Unknown slide"))?;
        let mut children = &mut slide.children;
        for &index in &self.path {
            let element = children
                .get_mut(index)
                .ok_or_else(|| PyValueError::new_err("Invalid parent"))?;
            children = &mut element.children;
        }
        let mut path = self.path.clone();
        path.push(children.len());
        children.push(child);
        Ok(Self {
            deck: self.deck.clone(),
            slide: self.slide.clone(),
            path,
        })
    }

    fn group(&self, kind: Kind, id: String, gap: Option<f64>) -> PyResult<Self> {
        let mut element = Element::new(kind, id);
        if let Some(gap) = gap {
            element = element.attr("gap", format!("{gap}pt"));
        }
        self.append(element)
    }
}

#[pymethods]
impl Container {
    fn add_title(&self, id: String, text: String) -> PyResult<()> {
        self.append(Element::new(Kind::H1, id).text(text))?;
        Ok(())
    }

    #[pyo3(signature=(id,text,*,bold=false,color=None,font_size=None))]
    fn add_text(
        &self,
        id: String,
        text: String,
        bold: bool,
        color: Option<String>,
        font_size: Option<f64>,
    ) -> PyResult<()> {
        let mut element = Element::new(Kind::P, id).text(text);
        if bold {
            element = element.attr("font-weight", "bold");
        }
        if let Some(color) = color {
            element = element.attr("color", color);
        }
        if let Some(size) = font_size {
            element = element.attr("font-size", format!("{size}pt"));
        }
        self.append(element)?;
        Ok(())
    }

    #[pyo3(signature=(id,*,gap=None))]
    fn row(&self, id: String, gap: Option<f64>) -> PyResult<Self> {
        self.group(Kind::Row, id, gap)
    }
    #[pyo3(signature=(id,*,gap=None))]
    fn column(&self, id: String, gap: Option<f64>) -> PyResult<Self> {
        self.group(Kind::Column, id, gap)
    }
    fn grid(&self, id: String, columns: u16) -> PyResult<Self> {
        self.append(Element::new(Kind::Grid, id).attr("columns", columns.to_string()))
    }
    fn add_image(&self, id: String, src: String) -> PyResult<()> {
        self.append(Element::new(Kind::Img, id).attr("src", src))?;
        Ok(())
    }

    fn add_table(&self, id: String, rows: Vec<Vec<String>>) -> PyResult<()> {
        self.append(Element::table(id, rows))?;
        Ok(())
    }
    fn add_chart(
        &self,
        id: String,
        kind: String,
        categories: Vec<String>,
        series: BTreeMap<String, Vec<f64>>,
    ) -> PyResult<()> {
        self.append(Element::chart(id, kind, categories, series).map_err(PyValueError::new_err)?)?;
        Ok(())
    }
    /// Append a complete schema subtree, returning a handle to that node.
    fn add(&self, spec: &Bound<'_, PyDict>) -> PyResult<Self> {
        let json: String = spec
            .py()
            .import("json")?
            .call_method1("dumps", (spec,))?
            .extract()?;
        let node = presentlib_sdk::parse_element(&json).map_err(PyValueError::new_err)?;
        self.append(node)
    }
}

#[pymethods]
impl Slide {
    #[getter]
    fn id(slf: PyRef<'_, Self>) -> String {
        slf.into_super().slide.clone()
    }

    #[setter]
    fn set_notes(slf: PyRefMut<'_, Self>, notes: String) -> PyResult<()> {
        let parent = slf.into_super();
        let mut deck = lock(&parent.deck)?;
        deck.slide_mut(&parent.slide)
            .ok_or_else(|| PyValueError::new_err("Unknown slide"))?
            .notes = notes;
        Ok(())
    }

    #[getter]
    fn notes(slf: PyRef<'_, Self>) -> PyResult<String> {
        let parent = slf.into_super();
        let deck = lock(&parent.deck)?;
        Ok(deck
            .slides
            .iter()
            .find(|s| s.id == parent.slide)
            .ok_or_else(|| PyValueError::new_err("Unknown slide"))?
            .notes
            .clone())
    }
}

#[pymethods]
impl Presentation {
    #[new]
    #[pyo3(signature=(title,*, size=None, author=None, theme=None, template=None, stylesheet=None))]
    fn new(
        title: String,
        size: Option<String>,
        author: Option<String>,
        theme: Option<String>,
        template: Option<String>,
        stylesheet: Option<String>,
    ) -> Self {
        let mut deck = Deck::new(title);
        deck.size = size;
        deck.author = author;
        deck.theme = theme;
        deck.template = template;
        deck.stylesheet = stylesheet.unwrap_or_default();
        Self {
            deck: Arc::new(Mutex::new(deck)),
        }
    }

    #[pyo3(signature=(slide,*,fade=false,notes=None,layout=None))]
    fn add_slide(
        &self,
        slide: &Bound<'_, PyAny>,
        fade: bool,
        notes: Option<String>,
        layout: Option<String>,
    ) -> PyResult<Py<Slide>> {
        let parsed = if let Ok(id) = slide.extract::<String>() {
            let mut draft = Deck::new("");
            draft.add_slide(id);
            draft.slides.pop().expect("just inserted")
        } else {
            let json: String = slide
                .py()
                .import("json")?
                .call_method1("dumps", (slide.cast::<PyDict>()?,))?
                .extract()?;
            presentlib_sdk::parse_slide(&json).map_err(PyValueError::new_err)?
        };
        let id = parsed.id.clone();
        let mut deck = lock(&self.deck)?;
        if deck.slide_mut(&id).is_some() {
            return Err(PyValueError::new_err("Duplicate slide ID"));
        }
        let mut parsed = parsed;
        if layout.is_some() {
            parsed.layout = layout;
        }
        if fade {
            parsed.fade = true;
        }
        if let Some(notes) = notes {
            parsed.notes = notes;
        }
        let handle = Py::new(
            slide.py(),
            (
                Slide,
                Container {
                    deck: self.deck.clone(),
                    slide: id,
                    path: vec![],
                },
            ),
        )?;
        deck.slides.push(parsed);
        Ok(handle)
    }

    fn move_slide(&self, id: &str, index: usize) -> PyResult<()> {
        lock(&self.deck)?
            .move_slide(id, index)
            .map_err(PyValueError::new_err)
    }

    fn to_json(&self) -> PyResult<String> {
        serde_json::to_string(&*lock(&self.deck)?).map_err(|e| PyValueError::new_err(e.to_string()))
    }

    /// Load an authored v1 document, not an existing PowerPoint package.
    #[staticmethod]
    fn from_json(py: Python<'_>, json: &str) -> PyResult<Self> {
        let deck = py
            .detach(|| {
                let deck = presentlib_sdk::document_request(json)?;
                deck.validate_authored()?;
                Ok::<_, String>(deck)
            })
            .map_err(PyValueError::new_err)?;
        Ok(Self {
            deck: Arc::new(Mutex::new(deck)),
        })
    }

    fn _replace_authored(&self, json: &str) -> PyResult<()> {
        let replacement = presentlib_sdk::document_request(json).map_err(PyValueError::new_err)?;
        lock(&self.deck)?
            .replace_authored(replacement)
            .map_err(PyValueError::new_err)
    }

    /// Compile all requested artifacts from one snapshot of the presentation.
    #[pyo3(signature=(*, outputs=None, strict=false, assets=None))]
    fn compile(
        &self,
        py: Python<'_>,
        outputs: Option<Vec<String>>,
        strict: bool,
        assets: Option<BTreeMap<String, Vec<u8>>>,
    ) -> PyResult<crate::result::CompiledResult> {
        let document = lock(&self.deck)?.clone();
        crate::result::compile(
            py,
            presentlib_sdk::contract::Input::Document { document },
            outputs,
            strict,
            assets,
        )
    }

    #[pyo3(signature=(strict=false,*,assets=None))]
    fn pptx_bytes<'py>(
        &self,
        py: Python<'py>,
        strict: bool,
        assets: Option<BTreeMap<String, Vec<u8>>>,
    ) -> PyResult<Bound<'py, PyBytes>> {
        let deck = lock(&self.deck)?.clone();
        let data = py.detach(move || {
            let mut session = presentlib_sdk::CompileContext::default();
            for (path, data) in assets.unwrap_or_default() {
                session
                    .add_asset(&path, data)
                    .map_err(PyValueError::new_err)?;
            }
            let mut compiled = deck
                .compile(&mut session, strict)
                .map_err(crate::sdk_error)?;
            compiled.pptx_bytes().map_err(crate::sdk_error)
        })?;
        Ok(PyBytes::new(py, &data))
    }

    fn render_svgs(&self, py: Python<'_>) -> PyResult<Vec<String>> {
        let deck = lock(&self.deck)?.clone();
        py.detach(move || {
            let mut session = presentlib_sdk::CompileContext::default();
            let mut compiled = deck
                .compile(&mut session, false)
                .map_err(crate::sdk_error)?;
            compiled.svgs().map_err(crate::sdk_error)
        })
    }
}
