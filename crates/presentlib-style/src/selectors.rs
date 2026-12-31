//! Selector matching against a node, its source siblings, and its ancestors.

use presentlib_ir::{
    AttributeOperator, AttributeSelector, Combinator, ComplexSelector, CompoundSelector,
    GeneratedSide, Node, NodeKind, PseudoClass, RelativeSelector, TextDir,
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

pub(crate) fn match_selector(
    sel: &ComplexSelector,
    site: NodeSite<'_>,
    generated: Option<GeneratedSide>,
    work: &mut usize,
) -> bool {
    let initial = (*work).min(MAX_SELECTOR_STEPS);
    let mut budget = initial;
    let matched = matches_prefix(sel, sel.rest.len(), site, generated, None, &mut budget);
    *work -= initial - budget;
    matched && budget != 0
}

#[cfg(test)]
fn matches_complex(sel: &ComplexSelector, site: NodeSite<'_>) -> bool {
    let mut work = MAX_SELECTOR_STEPS;
    match_selector(sel, site, None, &mut work)
}

fn matches_prefix(
    sel: &ComplexSelector,
    steps: usize,
    subject: NodeSite<'_>,
    generated: Option<GeneratedSide>,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    if boundary.is_some_and(|boundary| std::ptr::eq(boundary, subject.node)) {
        return false;
    }
    let Some(next) = budget.checked_sub(1) else {
        return false;
    };
    *budget = next;
    if steps == 0 {
        return matches_compound(&sel.head, subject, generated, boundary, budget);
    }
    let (comb, target) = &sel.rest[steps - 1];
    if !matches_compound(target, subject, generated, boundary, budget) {
        return false;
    }
    matches_combinator(sel, steps - 1, *comb, subject, boundary, budget)
}

/// Whether the remaining `steps` of `sel` match a node related to `subject` by `comb`.
fn matches_combinator(
    sel: &ComplexSelector,
    steps: usize,
    comb: Combinator,
    subject: NodeSite<'_>,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    let NodeSite { ancestors, pos, .. } = subject;
    match comb {
        Combinator::Child => ancestors.split_last().is_some_and(|(parent, above)| {
            if boundary.is_some_and(|boundary| std::ptr::eq(boundary, parent.node)) {
                return false;
            }
            let parent = NodeSite {
                node: parent.node,
                ancestors: above,
                pos: parent.pos,
            };
            matches_prefix(sel, steps, parent, None, boundary, budget)
        }),
        Combinator::Descendant => {
            for (i, ancestor) in ancestors.iter().enumerate().rev() {
                if *budget == 0 {
                    break;
                }
                if boundary.is_some_and(|boundary| std::ptr::eq(boundary, ancestor.node)) {
                    break;
                }
                let ancestor = NodeSite {
                    node: ancestor.node,
                    ancestors: &ancestors[..i],
                    pos: ancestor.pos,
                };
                if matches_prefix(sel, steps, ancestor, None, boundary, budget) {
                    return true;
                }
            }
            false
        }
        Combinator::AdjacentSibling | Combinator::GeneralSibling => {
            let Some(prior) = pos.siblings.get(..pos.index) else {
                return false;
            };
            let limit = if comb == Combinator::AdjacentSibling {
                1
            } else {
                prior.len()
            };
            let matched = prior
                .iter()
                .enumerate()
                .rev()
                .take(limit)
                .any(|(index, sibling)| {
                    if *budget == 0 {
                        return true;
                    }
                    let sibling = NodeSite {
                        node: sibling,
                        ancestors,
                        pos: SiblingPos { index, ..pos },
                    };
                    matches_prefix(sel, steps, sibling, None, boundary, budget)
                });
            matched && *budget != 0
        }
    }
}

fn matches_compound(
    sel: &CompoundSelector,
    subject: NodeSite<'_>,
    generated: Option<GeneratedSide>,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    let node = subject.node;
    let cost = sel
        .classes
        .len()
        .saturating_mul(node.classes.len().max(1))
        .saturating_add(sel.pseudos.len());
    let Some(remaining) = budget.checked_sub(cost) else {
        *budget = 0;
        return false;
    };
    *budget = remaining;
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
        .all(|pseudo| matches_pseudo(pseudo, subject, boundary, budget))
}

fn matches_pseudo(
    pseudo: &PseudoClass,
    subject: NodeSite<'_>,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    let NodeSite {
        node,
        ancestors,
        pos,
    } = subject;
    match pseudo {
        PseudoClass::Root => node.tag == "deck" && ancestors.is_empty(),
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
            .any(|s| matches_prefix(s, s.rest.len(), subject, None, boundary, budget)),
        PseudoClass::Not(selectors) => selectors
            .iter()
            .all(|s| !matches_prefix(s, s.rest.len(), subject, None, boundary, budget)),
        PseudoClass::Has(selectors) => matches_has(selectors, subject, boundary, budget),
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

fn matches_has(
    selectors: &[RelativeSelector],
    anchor: NodeSite<'_>,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    selectors
        .iter()
        .any(|relative| matches_relative(relative, anchor, boundary, budget))
}

fn matches_relative(
    relative: &RelativeSelector,
    anchor: NodeSite<'_>,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    matches_related(
        anchor,
        relative.combinator,
        &relative.selector.head,
        &relative.selector,
        0,
        boundary,
        budget,
    )
}

fn matches_related(
    current: NodeSite<'_>,
    combinator: Combinator,
    target: &CompoundSelector,
    selector: &ComplexSelector,
    next_step: usize,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    if *budget == 0 {
        return false;
    }
    match combinator {
        Combinator::Child => {
            let mut ancestors = current.ancestors.to_vec();
            ancestors.push(AncestorRef {
                node: current.node,
                pos: current.pos,
            });
            let matched = current
                .node
                .children()
                .iter()
                .enumerate()
                .any(|(index, node)| {
                    if *budget == 0 {
                        return true;
                    }
                    let site = NodeSite {
                        node,
                        ancestors: &ancestors,
                        pos: SiblingPos {
                            index,
                            siblings: current.node.children(),
                        },
                    };
                    matches_related_site(site, target, selector, next_step, boundary, budget)
                });
            matched && *budget != 0
        }
        Combinator::Descendant => {
            matches_descendant(current, target, selector, next_step, boundary, budget)
        }
        Combinator::AdjacentSibling => {
            current
                .pos
                .siblings
                .get(current.pos.index + 1)
                .is_some_and(|node| {
                    let site = NodeSite {
                        node,
                        ancestors: current.ancestors,
                        pos: SiblingPos {
                            index: current.pos.index + 1,
                            ..current.pos
                        },
                    };
                    matches_related_site(site, target, selector, next_step, boundary, budget)
                })
        }
        Combinator::GeneralSibling => {
            let matched = current
                .pos
                .siblings
                .iter()
                .enumerate()
                .skip(current.pos.index + 1)
                .any(|(index, node)| {
                    if *budget == 0 {
                        return true;
                    }
                    let site = NodeSite {
                        node,
                        ancestors: current.ancestors,
                        pos: SiblingPos {
                            index,
                            ..current.pos
                        },
                    };
                    matches_related_site(site, target, selector, next_step, boundary, budget)
                });
            matched && *budget != 0
        }
    }
}

fn matches_descendant(
    current: NodeSite<'_>,
    target: &CompoundSelector,
    selector: &ComplexSelector,
    next_step: usize,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    if *budget == 0 {
        return false;
    }
    let mut ancestors = current.ancestors.to_vec();
    ancestors.push(AncestorRef {
        node: current.node,
        pos: current.pos,
    });
    let matched = current
        .node
        .children()
        .iter()
        .enumerate()
        .any(|(index, node)| {
            if *budget == 0 {
                return true;
            }
            let site = NodeSite {
                node,
                ancestors: &ancestors,
                pos: SiblingPos {
                    index,
                    siblings: current.node.children(),
                },
            };
            matches_related_site(site, target, selector, next_step, boundary, budget)
                || matches_descendant(site, target, selector, next_step, boundary, budget)
        });
    matched && *budget != 0
}

fn matches_related_site(
    site: NodeSite<'_>,
    target: &CompoundSelector,
    selector: &ComplexSelector,
    next_step: usize,
    boundary: Option<&Node>,
    budget: &mut usize,
) -> bool {
    if boundary.is_some_and(|boundary| std::ptr::eq(boundary, site.node)) {
        return false;
    }
    let Some(next) = budget.checked_sub(1) else {
        return false;
    };
    *budget = next;
    if !matches_compound(target, site, None, boundary, budget) {
        return false;
    }
    if next_step == selector.rest.len() {
        return true;
    }
    let (combinator, target) = &selector.rest[next_step];
    matches_related(
        site,
        *combinator,
        target,
        selector,
        next_step + 1,
        boundary,
        budget,
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    fn compound(
        tag: Option<&str>,
        class: Option<&str>,
        pseudos: Vec<PseudoClass>,
    ) -> CompoundSelector {
        CompoundSelector {
            tag: tag.map(str::to_string),
            classes: class.into_iter().map(str::to_string).collect(),
            pseudos,
            ..Default::default()
        }
    }

    fn relative(
        combinator: Combinator,
        head: CompoundSelector,
        rest: Vec<(Combinator, CompoundSelector)>,
    ) -> RelativeSelector {
        RelativeSelector {
            combinator,
            selector: ComplexSelector { head, rest },
        }
    }

    fn has_selector(relative: Vec<RelativeSelector>) -> ComplexSelector {
        ComplexSelector {
            head: compound(None, None, vec![PseudoClass::Has(relative)]),
            rest: vec![],
        }
    }

    #[test]
    fn has_matches_child_descendant_and_sibling_relationships() {
        let mut figure = Node::new("img", NodeKind::Spacer);
        figure.classes.push("figure".into());
        let mut detail = Node::new("span", NodeKind::Spacer);
        detail.classes.push("detail".into());
        let mut card = Node::new(
            "div",
            NodeKind::Box {
                children: vec![figure],
            },
        );
        card.classes.push("card".into());
        let next = Node::new("div", NodeKind::Spacer);
        let mut later = Node::new(
            "div",
            NodeKind::Box {
                children: vec![detail],
            },
        );
        later.classes.push("later".into());
        let root = Node::new(
            "section",
            NodeKind::Box {
                children: vec![card, next, later],
            },
        );
        let siblings = root.children();
        let site = NodeSite {
            node: &siblings[0],
            ancestors: &[],
            pos: SiblingPos { index: 0, siblings },
        };

        let selector = has_selector(vec![
            relative(
                Combinator::Child,
                compound(Some("img"), Some("figure"), vec![]),
                vec![],
            ),
            relative(
                Combinator::Descendant,
                compound(Some("span"), Some("detail"), vec![]),
                vec![],
            ),
            relative(
                Combinator::AdjacentSibling,
                compound(Some("div"), None, vec![]),
                vec![],
            ),
            relative(
                Combinator::GeneralSibling,
                compound(Some("div"), Some("later"), vec![]),
                vec![(
                    Combinator::Descendant,
                    compound(Some("span"), Some("detail"), vec![]),
                )],
            ),
        ]);
        assert!(matches_complex(&selector, site));

        let child_only = has_selector(vec![relative(
            Combinator::Child,
            compound(Some("span"), Some("detail"), vec![]),
            vec![],
        )]);
        assert!(!matches_complex(&child_only, site));
    }

    #[test]
    fn has_does_not_match_outside_its_anchor() {
        let mut detail = Node::new("span", NodeKind::Spacer);
        detail.classes.push("detail".into());
        let mut card = Node::new(
            "div",
            NodeKind::Box {
                children: vec![detail],
            },
        );
        card.classes.push("card".into());
        let root = Node::new(
            "section",
            NodeKind::Box {
                children: vec![card],
            },
        );
        let siblings = root.children();
        let site = NodeSite {
            node: &siblings[0],
            ancestors: &[],
            pos: SiblingPos { index: 0, siblings },
        };
        let selector = has_selector(vec![relative(
            Combinator::Descendant,
            compound(Some("section"), None, vec![]),
            vec![(
                Combinator::Descendant,
                compound(Some("span"), Some("detail"), vec![]),
            )],
        )]);
        assert!(!matches_complex(&selector, site));
    }
}
