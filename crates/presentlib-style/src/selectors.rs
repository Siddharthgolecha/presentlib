//! Selector matching against a node and its ancestor chain.

use presentlib_ir::{Combinator, ComplexSelector, CompoundSelector, Node, PseudoClass};

#[derive(Clone, Copy)]
pub(crate) struct AncestorRef<'a> {
    pub(crate) node: &'a Node,
    pub(crate) sibling_index: usize,
    pub(crate) sibling_count: usize,
}

pub(crate) fn matches_complex(
    sel: &ComplexSelector,
    node: &Node,
    ancestors: &[AncestorRef<'_>],
    sibling_index: usize,
    sibling_count: usize,
) -> bool {
    let mut chain: Vec<(Option<Combinator>, &CompoundSelector)> = Vec::new();
    chain.push((None, &sel.head));
    for (comb, comp) in &sel.rest {
        chain.push((Some(*comb), comp));
    }

    let Some(&(last_combinator, last)) = chain.last() else {
        return false;
    };
    if !matches_compound(last, node, sibling_index, sibling_count) {
        return false;
    }
    if chain.len() == 1 {
        return true;
    }

    matches_ancestors(&chain[..chain.len() - 1], last_combinator, ancestors)
}

fn matches_ancestors(
    remaining: &[(Option<Combinator>, &CompoundSelector)],
    combinator_to_child: Option<Combinator>,
    ancestors: &[AncestorRef<'_>],
) -> bool {
    if remaining.is_empty() {
        return true;
    }
    if ancestors.is_empty() {
        return false;
    }
    let (prev_comb, target) = remaining[remaining.len() - 1];
    match combinator_to_child.unwrap_or(Combinator::Descendant) {
        Combinator::Child => {
            let parent = ancestors[ancestors.len() - 1];
            matches_compound(
                target,
                parent.node,
                parent.sibling_index,
                parent.sibling_count,
            ) && matches_ancestors(
                &remaining[..remaining.len() - 1],
                prev_comb,
                &ancestors[..ancestors.len() - 1],
            )
        }
        Combinator::Descendant => {
            for idx in (0..ancestors.len()).rev() {
                let anc = ancestors[idx];
                if matches_compound(target, anc.node, anc.sibling_index, anc.sibling_count)
                    && matches_ancestors(
                        &remaining[..remaining.len() - 1],
                        prev_comb,
                        &ancestors[..idx],
                    )
                {
                    return true;
                }
            }
            false
        }
    }
}

fn matches_compound(
    sel: &CompoundSelector,
    node: &Node,
    sibling_index: usize,
    sibling_count: usize,
) -> bool {
    if let Some(tag) = &sel.tag
        && tag != "*"
        && tag != &node.tag
    {
        return false;
    }
    if let Some(id) = &sel.id
        && node.id.as_deref() != Some(id.as_str())
    {
        return false;
    }
    for cls in &sel.classes {
        if !node.classes.iter().any(|c| c == cls) {
            return false;
        }
    }
    for pseudo in &sel.pseudos {
        match pseudo {
            PseudoClass::Root => return false,
            PseudoClass::FirstChild => {
                if sibling_index != 0 {
                    return false;
                }
            }
            PseudoClass::LastChild => {
                if sibling_index + 1 != sibling_count {
                    return false;
                }
            }
            PseudoClass::NthChild(n) => {
                if sibling_index + 1 != *n {
                    return false;
                }
            }
        }
    }
    true
}
