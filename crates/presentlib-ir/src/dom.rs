use std::collections::HashMap;
use std::path::PathBuf;

use crate::SourceSpan;

/// Raw HTML DOM node operated on before lowering into typed `Deck`.
#[derive(Debug, Clone)]
pub enum RawNode {
    Element(RawElement),
    Text(String),
}

#[derive(Debug, Clone)]
pub struct RawElement {
    pub tag: String,
    pub attrs: HashMap<String, String>,
    pub children: Vec<RawNode>,
    pub span: SourceSpan,
    pub source_file: Option<PathBuf>,
}
