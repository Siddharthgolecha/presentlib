//! The cascade: matching stylesheet rules, ordering declarations, and styling a node tree.

use std::collections::HashMap;

use presentlib_ir::{Declaration, Node, NodeKind, Stylesheet, Theme};

use crate::declarations::{apply_declaration, apply_html_attrs, apply_kind_defaults};
use crate::selectors::{AncestorRef, matches_complex};
use crate::smartart::{lower_css_smartart, style_explicit_smartart};
use crate::values::expand_vars;
use crate::{ComputedStyle, StyledNode};

/// Read-only inputs shared by every node of one styling pass.
#[derive(Clone, Copy)]
pub(crate) struct StyleCtx<'a> {
    pub(crate) stylesheets: &'a [Stylesheet],
    pub(crate) vars: &'a HashMap<String, String>,
    pub(crate) theme: &'a Theme,
}

/// A stylesheet declaration that matched a node, with its cascade ordering keys.
struct MatchedDecl<'a> {
    important: bool,
    specificity: (u32, u32, u32),
    sheet_idx: usize,
    rule_order: usize,
    decl: &'a Declaration,
}

/// Position of a node among its siblings, needed for structural pseudo-classes.
#[derive(Clone, Copy)]
pub(crate) struct SiblingPos {
    pub(crate) index: usize,
    pub(crate) count: usize,
}

impl StyleCtx<'_> {
    /// Collect declarations of every rule matching `node`, sorted by
    /// `(important, specificity, sheet_idx, rule_order)`.
    fn matching_declarations(
        &self,
        node: &Node,
        ancestors: &[AncestorRef<'_>],
        pos: SiblingPos,
    ) -> Vec<MatchedDecl<'_>> {
        let mut matched = Vec::new();
        for (sheet_idx, sheet) in self.stylesheets.iter().enumerate() {
            for rule in &sheet.rules {
                let mut best_spec: Option<(u32, u32, u32)> = None;
                for sel in &rule.selectors {
                    if matches_complex(sel, node, ancestors, pos.index, pos.count) {
                        let spec = sel.specificity();
                        if best_spec.is_none_or(|b| spec > b) {
                            best_spec = Some(spec);
                        }
                    }
                }
                if let Some(specificity) = best_spec {
                    for decl in &rule.declarations {
                        matched.push(MatchedDecl {
                            important: decl.important,
                            specificity,
                            sheet_idx,
                            rule_order: rule.order,
                            decl,
                        });
                    }
                }
            }
        }
        matched.sort_by_key(|m| (m.important, m.specificity, m.sheet_idx, m.rule_order));
        matched
    }

    fn apply(&self, decl: &Declaration, style: &mut ComputedStyle) {
        let expanded = expand_vars(&decl.value, self.vars);
        apply_declaration(&decl.name, &expanded, style, self.theme);
    }

    /// Run the full cascade for `node` onto `style`, in CSS precedence order:
    /// stylesheet rules, HTML presentational attributes, inline style, `!important` stylesheet
    /// rules, then `!important` inline style. `on_declaration` observes every applied declaration.
    pub(crate) fn cascade(
        &self,
        node: &Node,
        ancestors: &[AncestorRef<'_>],
        pos: SiblingPos,
        style: &mut ComputedStyle,
        mut on_declaration: impl FnMut(&Declaration),
    ) {
        let matched = self.matching_declarations(node, ancestors, pos);

        for m in matched.iter().filter(|m| !m.important) {
            on_declaration(m.decl);
            self.apply(m.decl, style);
        }

        // HTML presentational attributes (e.g. gap="16pt", flex="1", align="center", bg="surface")
        apply_html_attrs(node, style, self.vars, self.theme);

        for decl in node.inline_style.iter().filter(|d| !d.important) {
            on_declaration(decl);
            self.apply(decl, style);
        }
        for m in matched.iter().filter(|m| m.important) {
            on_declaration(m.decl);
            self.apply(m.decl, style);
        }
        for decl in node.inline_style.iter().filter(|d| d.important) {
            on_declaration(decl);
            self.apply(decl, style);
        }
    }
}

pub(crate) fn style_node(
    node: &Node,
    ancestors: &[AncestorRef<'_>],
    pos: SiblingPos,
    parent_style: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> StyledNode {
    let mut style = ComputedStyle::inherit_from(parent_style);

    // Tag / node-kind defaults come first, then the cascade.
    apply_kind_defaults(node, &mut style, cx.theme);
    cx.cascade(node, ancestors, pos, &mut style, |_| {});

    // Recurse on children
    let mut next_ancestors = ancestors.to_vec();
    next_ancestors.push(AncestorRef {
        node,
        sibling_index: pos.index,
        sibling_count: pos.count,
    });
    let raw_children = node.children();
    let count = raw_children.len();
    let styled_children: Vec<StyledNode> = raw_children
        .iter()
        .enumerate()
        .map(|(index, child)| {
            style_node(
                child,
                &next_ancestors,
                SiblingPos { index, count },
                &style,
                cx,
            )
        })
        .collect();

    let mut out_node = node.clone();

    // Explicit <smartart> / smartart="..." nodes: resolve per-item classes & inline styles.
    if let NodeKind::SmartArt(ref mut spec) = out_node.kind {
        style_explicit_smartart(spec, &style, &next_ancestors, cx);
        return StyledNode {
            node: out_node,
            style,
            children: Vec::new(),
        };
    }

    // CSS-driven SmartArt lowering (e.g. `.pipeline { smartart: chevron; }`)
    if let Some(kind) = lower_css_smartart(&out_node, &style, &styled_children) {
        out_node.kind = kind;
        return StyledNode {
            node: out_node,
            style,
            children: Vec::new(),
        };
    }

    StyledNode {
        node: out_node,
        style,
        children: styled_children,
    }
}
