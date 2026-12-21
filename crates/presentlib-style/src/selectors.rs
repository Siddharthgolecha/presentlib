//! Selector matching against a node, its source siblings, and its ancestors.

use presentlib_ir::{
    AttributeOperator, AttributeSelector, Combinator, ComplexSelector, CompoundSelector,
    GeneratedSide, Node, NodeKind, PseudoClass, TextDir,
};

#[derive(Clone, Copy)]
pub(crate) struct SiblingPos<'a> {
    pub(crate) index: usize,
    pub(crate) siblings: &'a [Node],
}

impl SiblingPos<'_> {
    fn count(self) -> usize {
        self.siblings.len().max(1)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct AncestorRef<'a> {
    pub(crate) node: &'a Node,
    pub(crate) pos: SiblingPos<'a>,
}

const MAX_SELECTOR_STEPS: usize = 4096;

/// A node together with its ancestors and sibling position: where it sits in the tree.
#[derive(Clone, Copy)]
pub(crate) struct NodeSite<'a> {
    pub(crate) node: &'a Node,
    pub(crate) ancestors: &'a [AncestorRef<'a>],
    pub(crate) pos: SiblingPos<'a>,
}

pub(crate) fn matches_complex(sel: &ComplexSelector, site: NodeSite<'_>) -> bool {
    let mut budget = MAX_SELECTOR_STEPS;
    matches_prefix(sel, sel.rest.len(), site, None, &mut budget)
}

pub(crate) fn matches_generated(
    sel: &ComplexSelector,
    site: NodeSite<'_>,
    side: GeneratedSide,
) -> bool {
    let mut budget = MAX_SELECTOR_STEPS;
    matches_prefix(sel, sel.rest.len(), site, Some(side), &mut budget)
}

fn matches_prefix(
    sel: &ComplexSelector,
    steps: usize,
    subject: NodeSite<'_>,
    generated: Option<GeneratedSide>,
    budget: &mut usize,
) -> bool {
    let Some(next) = budget.checked_sub(1) else {
        return false;
    };
    *budget = next;
    if steps == 0 {
        return matches_compound(&sel.head, subject, generated, budget);
    }
    let (comb, target) = &sel.rest[steps - 1];
    if !matches_compound(target, subject, generated, budget) {
        return false;
    }
    matches_combinator(sel, steps - 1, *comb, subject, budget)
}

/// Whether the remaining `steps` of `sel` match a node related to `subject` by `comb`.
fn matches_combinator(
    sel: &ComplexSelector,
    steps: usize,
    comb: Combinator,
    subject: NodeSite<'_>,
    budget: &mut usize,
) -> bool {
    let NodeSite { ancestors, pos, .. } = subject;
    match comb {
        Combinator::Child => ancestors.split_last().is_some_and(|(parent, above)| {
            let parent = NodeSite {
                node: parent.node,
                ancestors: above,
                pos: parent.pos,
            };
            matches_prefix(sel, steps, parent, None, budget)
        }),
        Combinator::Descendant => ancestors.iter().enumerate().rev().any(|(i, ancestor)| {
            let ancestor = NodeSite {
                node: ancestor.node,
                ancestors: &ancestors[..i],
                pos: ancestor.pos,
            };
            matches_prefix(sel, steps, ancestor, None, budget)
        }),
        Combinator::AdjacentSibling | Combinator::GeneralSibling => {
            let Some(prior) = pos.siblings.get(..pos.index) else {
                return false;
            };
            let limit = if comb == Combinator::AdjacentSibling {
                1
            } else {
                prior.len()
            };
            prior
                .iter()
                .enumerate()
                .rev()
                .take(limit)
                .any(|(index, sibling)| {
                    let sibling = NodeSite {
                        node: sibling,
                        ancestors,
                        pos: SiblingPos { index, ..pos },
                    };
                    matches_prefix(sel, steps, sibling, None, budget)
                })
        }
    }
}

fn matches_compound(
    sel: &CompoundSelector,
    subject: NodeSite<'_>,
    generated: Option<GeneratedSide>,
    budget: &mut usize,
) -> bool {
    let node = subject.node;
    if sel.pseudos.iter().find_map(|p| match p {
        PseudoClass::Generated(side) => Some(*side),
        _ => None,
    }) != generated
    {
        return false;
    }
    if sel.tag.as_deref().is_some_and(|tag| {
        let canonical = match tag {
            "col" => "column",
            "img" => "image",
            "hr" => "divider",
            _ => tag,
        };
        canonical != "*" && canonical != node.tag && tag != node.tag
    }) || sel
        .id
        .as_deref()
        .is_some_and(|id| node.id.as_deref() != Some(id))
        || !sel.classes.iter().all(|class| node.classes.contains(class))
    {
        return false;
    }
    sel.pseudos
        .iter()
        .all(|pseudo| matches_pseudo(pseudo, subject, budget))
}

fn matches_pseudo(pseudo: &PseudoClass, subject: NodeSite<'_>, budget: &mut usize) -> bool {
    let NodeSite {
        node,
        ancestors,
        pos,
    } = subject;
    match pseudo {
        // PresentLib reserves :root for deck theme variables.
        PseudoClass::Root => false,
        PseudoClass::Generated(_) => true,
        PseudoClass::FirstChild => pos.index == 0,
        PseudoClass::LastChild => pos.index + 1 == pos.count(),
        PseudoClass::NthChild(n) => pos.index + 1 == *n,
        PseudoClass::NthFormula {
            step,
            offset,
            from_end,
        } => {
            let index = if *from_end {
                pos.count() - pos.index
            } else {
                pos.index + 1
            };
            let delta = index as i64 - i64::from(*offset);
            let step = i64::from(*step);
            if step == 0 {
                delta == 0
            } else {
                delta % step == 0 && delta / step >= 0
            }
        }
        PseudoClass::Attribute(test) => matches_attribute(test, node),
        PseudoClass::Is(selectors) | PseudoClass::Where(selectors) => selectors
            .iter()
            .any(|s| matches_prefix(s, s.rest.len(), subject, None, budget)),
        PseudoClass::Not(selectors) => selectors
            .iter()
            .all(|s| !matches_prefix(s, s.rest.len(), subject, None, budget)),
        PseudoClass::Checked => matches!(node.kind, NodeKind::Checkbox { checked: true, .. }),
        PseudoClass::Link => node.href.is_some(),
        PseudoClass::Dir(expected) => {
            let resolved = node
                .dir
                .or_else(|| ancestors.iter().rev().find_map(|a| a.node.dir))
                .unwrap_or(TextDir::Ltr);
            resolved == *expected
        }
        PseudoClass::Lang(prefix) => {
            let actual = node
                .lang
                .as_deref()
                .or_else(|| ancestors.iter().rev().find_map(|a| a.node.lang.as_deref()));
            actual.is_some_and(|raw| {
                let lower = raw.trim().to_ascii_lowercase();
                lower == *prefix || lower.starts_with(&format!("{prefix}-"))
            })
        }
    }
}

fn matches_attribute(test: &AttributeSelector, node: &Node) -> bool {
    let Some(actual) = node.attrs.get(&test.name) else {
        return false;
    };
    let Some((operator, expected)) = &test.comparison else {
        return true;
    };
    if test.ascii_insensitive {
        compare_attribute(
            *operator,
            &actual.to_ascii_lowercase(),
            &expected.to_ascii_lowercase(),
        )
    } else {
        compare_attribute(*operator, actual, expected)
    }
}

fn compare_attribute(operator: AttributeOperator, actual: &str, expected: &str) -> bool {
    match operator {
        AttributeOperator::Equals => actual == expected,
        AttributeOperator::Includes => actual.split_ascii_whitespace().any(|word| word == expected),
        AttributeOperator::DashMatch => {
            actual == expected
                || actual
                    .strip_prefix(expected)
                    .is_some_and(|suffix| suffix.starts_with('-'))
        }
        AttributeOperator::Prefix => !expected.is_empty() && actual.starts_with(expected),
        AttributeOperator::Suffix => !expected.is_empty() && actual.ends_with(expected),
        AttributeOperator::Substring => !expected.is_empty() && actual.contains(expected),
    }
}
