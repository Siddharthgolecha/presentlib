use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::document::{Diagnostic, SourceSpan, TextDir};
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

/// A CSS `to <side> [<side>]` linear-gradient direction, retained until export knows the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradientCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    #[serde(default)]
    pub kind: GradientKind,
    /// CSS angle in degrees (0 = to top, 90 = to right, 180 = to bottom).
    pub angle: f32,
    /// A keyword corner direction resolved against the painted box at export time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<GradientCorner>,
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
    NthFormula {
        step: i32,
        offset: i32,
        from_end: bool,
    },
    Attribute(AttributeSelector),
    Is(Vec<ComplexSelector>),
    Not(Vec<ComplexSelector>),
    Where(Vec<ComplexSelector>),
    Has(Vec<RelativeSelector>),
    Generated(GeneratedSide),
    Checked,
    Link,
    Dir(TextDir),
    Lang(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeneratedSide {
    Before,
    After,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributeSelector {
    pub name: String,
    pub comparison: Option<(AttributeOperator, String)>,
    pub ascii_insensitive: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttributeOperator {
    Equals,
    Includes,
    DashMatch,
    Prefix,
    Suffix,
    Substring,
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
        let mut a = if self.id.is_some() { 1 } else { 0 };
        let mut b = self.classes.len() as u32;
        let mut c = if self.tag.as_deref().is_some_and(|t| t != "*") {
            1
        } else {
            0
        };
        for pseudo in &self.pseudos {
            let (ids, classes, tags) = match pseudo {
                PseudoClass::Where(_) => (0, 0, 0),
                PseudoClass::Generated(_) => (0, 0, 1),
                PseudoClass::Is(selectors) | PseudoClass::Not(selectors) => selectors
                    .iter()
                    .map(ComplexSelector::specificity)
                    .max()
                    .unwrap_or_default(),
                PseudoClass::Has(selectors) => selectors
                    .iter()
                    .map(|selector| selector.selector.specificity())
                    .max()
                    .unwrap_or_default(),
                _ => (0, 1, 0),
            };
            a += ids;
            b += classes;
            c += tags;
        }
        (a, b, c)
    }

    pub fn is_root(&self) -> bool {
        self.tag.is_none()
            && self.id.is_none()
            && self.classes.is_empty()
            && self.pseudos == [PseudoClass::Root]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Combinator {
    Descendant,
    Child,
    AdjacentSibling,
    GeneralSibling,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComplexSelector {
    pub head: CompoundSelector,
    pub rest: Vec<(Combinator, CompoundSelector)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelativeSelector {
    pub combinator: Combinator,
    pub selector: ComplexSelector,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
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

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaTest {
    MinWidth(f32),
    MaxWidth(f32),
    Width(f32),
    MinHeight(f32),
    MaxHeight(f32),
    Height(f32),
    Portrait(bool),
}

impl MediaTest {
    pub fn matches(self, width: f32, height: f32) -> bool {
        match self {
            Self::MinWidth(v) => width >= v,
            Self::MaxWidth(v) => width <= v,
            Self::Width(v) => width == v,
            Self::MinHeight(v) => height >= v,
            Self::MaxHeight(v) => height <= v,
            Self::Height(v) => height == v,
            Self::Portrait(v) => (height >= width) == v,
        }
    }
}

/// A fixed content-size test in the supported subset of CSS container queries.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerSizeTest {
    MinWidth(f32),
    MaxWidth(f32),
    Width(f32),
    MinHeight(f32),
    MaxHeight(f32),
    Height(f32),
}

impl ContainerSizeTest {
    pub fn matches(self, width: f32) -> bool {
        self.matches_sizes(Some(width), None)
    }

    pub fn requires_height(self) -> bool {
        matches!(
            self,
            Self::MinHeight(_) | Self::MaxHeight(_) | Self::Height(_)
        )
    }

    pub fn matches_sizes(self, width: Option<f32>, height: Option<f32>) -> bool {
        match self {
            Self::MinWidth(value) => width.is_some_and(|width| width >= value),
            Self::MaxWidth(value) => width.is_some_and(|width| width <= value),
            Self::Width(value) => width.is_some_and(|width| width == value),
            Self::MinHeight(value) => height.is_some_and(|height| height >= value),
            Self::MaxHeight(value) => height.is_some_and(|height| height <= value),
            Self::Height(value) => height.is_some_and(|height| height == value),
        }
    }
}

/// One `@container` condition. Multiple tests are combined with AND.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContainerQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub tests: Vec<ContainerSizeTest>,
}

/// A declaration feature test in an `@supports` rule.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "condition")]
pub enum SupportsCondition {
    Declaration { property: String, value: String },
    Not(Box<SupportsCondition>),
    And(Vec<SupportsCondition>),
    Or(Vec<SupportsCondition>),
}

impl ContainerQuery {
    pub fn matches(&self, width: f32) -> bool {
        self.matches_sizes(Some(width), None)
    }

    pub fn requires_height(&self) -> bool {
        self.tests.iter().any(|test| test.requires_height())
    }

    pub fn matches_sizes(&self, width: Option<f32>, height: Option<f32>) -> bool {
        self.tests
            .iter()
            .all(|test| test.matches_sizes(width, height))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StyleRuleSource {
    pub span: SourceSpan,
    /// Declaration indices and positions for presentation audio diagnostics.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub audio_spans: Vec<(usize, SourceSpan)>,
    /// Each nested media query must match. Within a query, any comma-separated branch may match.
    pub media: Vec<Vec<Vec<MediaTest>>>,
    /// Nested `@container` conditions; every condition must match its nearest eligible ancestor.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub container_queries: Vec<ContainerQuery>,
    /// Nested declaration feature tests; each condition must be supported.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supports: Vec<SupportsCondition>,
}

impl StyleRuleSource {
    pub fn applies(&self, width: f32, height: f32) -> bool {
        self.media.iter().all(|query| {
            query
                .iter()
                .any(|branch| branch.iter().all(|test| test.matches(width, height)))
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stylesheet {
    pub root_vars: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub root_rules: Vec<StyleRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<StyleRuleSource>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imports: Vec<CssImport>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layer_order: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub diagnostics: Vec<Diagnostic>,
    pub rules: Vec<StyleRule>,
    #[serde(default)]
    pub font_faces: Vec<FontFaceRule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CssImport {
    pub path: String,
    pub span: SourceSpan,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub preceding_layers: usize,
    /// Named cascade layer applied to the imported stylesheet subtree.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layer: Option<String>,
}

fn is_zero(value: &usize) -> bool {
    *value == 0
}
