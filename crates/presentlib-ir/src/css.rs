use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::theme::{Color, Weight};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    pub color: Color,
    pub pos: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientKind {
    #[default]
    Linear,
    Radial {
        cx: f32,
        cy: f32,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    #[serde(default)]
    pub kind: GradientKind,
    /// CSS angle in degrees (0 = to top, 90 = to right, 180 = to bottom).
    pub angle: f32,
    pub stops: Vec<GradientStop>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub color: Color,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PseudoClass {
    Root,
    FirstChild,
    LastChild,
    NthChild(usize),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CompoundSelector {
    pub tag: Option<String>,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub pseudos: Vec<PseudoClass>,
}

impl CompoundSelector {
    pub fn specificity(&self) -> (u32, u32, u32) {
        let a = if self.id.is_some() { 1 } else { 0 };
        let b = (self.classes.len() + self.pseudos.len()) as u32;
        let c = if self.tag.as_deref().is_some_and(|t| t != "*") {
            1
        } else {
            0
        };
        (a, b, c)
    }

    pub fn is_root(&self) -> bool {
        self.pseudos.contains(&PseudoClass::Root)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combinator {
    Descendant,
    Child,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComplexSelector {
    pub head: CompoundSelector,
    pub rest: Vec<(Combinator, CompoundSelector)>,
}

impl ComplexSelector {
    pub fn specificity(&self) -> (u32, u32, u32) {
        let (mut a, mut b, mut c) = self.head.specificity();
        for (_, sel) in &self.rest {
            let (sa, sb, sc) = sel.specificity();
            a += sa;
            b += sb;
            c += sc;
        }
        (a, b, c)
    }

    pub fn is_root(&self) -> bool {
        self.rest.is_empty() && self.head.is_root()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Declaration {
    pub name: String,
    pub value: String,
    pub important: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StyleRule {
    pub selectors: Vec<ComplexSelector>,
    pub declarations: Vec<Declaration>,
    pub order: usize,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFaceRule {
    pub family: String,
    pub src: String,
    #[serde(default)]
    pub weight: Option<Weight>,
    #[serde(default)]
    pub italic: bool,
    #[serde(default = "default_true")]
    pub embed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stylesheet {
    pub root_vars: HashMap<String, String>,
    pub rules: Vec<StyleRule>,
    #[serde(default)]
    pub font_faces: Vec<FontFaceRule>,
}
