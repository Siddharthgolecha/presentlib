//! Math atom spacing for previews and DrawingML fallback text.

use crate::parser::MathNode;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Atom {
    Ordinary,
    Name,
    Binary,
    Relation,
    Open,
    Close,
    Punctuation,
    Inner,
}

fn atom(node: &MathNode) -> Atom {
    use Atom::*;
    match node {
        MathNode::Operator(op) => match op.as_str() {
            "+" | "−" | "±" | "∓" | "×" | "·" | "÷" | "⊕" | "⊗" | "∘" | "⋆" | "∧" | "∨" | "∪"
            | "∩" | "∖" => Binary,
            "=" | "<" | ">" | "≤" | "≥" | "≠" | "≈" | "≡" | "∼" | "∈" | "∉" | "⊂" | "⊆" | "⊊"
            | "⊃" | "⊇" | "→" | "←" | "↔" | "⟶" | "⟵" | "↦" | "⇒" | "⇔" | "∣" | ":" => {
                Relation
            }
            "(" | "[" | "{" | "⟨" | "⌈" | "⌊" => Open,
            ")" | "]" | "}" | "⟩" | "⌉" | "⌋" => Close,
            "," | ";" => Punctuation,
            _ => Ordinary,
        },
        MathNode::OperatorName(_) => Name,
        MathNode::Frac(..) | MathNode::Delim { .. } | MathNode::Matrix { .. } => Inner,
        MathNode::Bold(base)
        | MathNode::Sup(base, _)
        | MathNode::Sub(base, _)
        | MathNode::SubSup { base, .. } => atom(base),
        _ => Ordinary,
    }
}

pub fn can_break_before(node: &MathNode, binary: bool) -> bool {
    binary || atom(node) == Atom::Relation
}

pub const THIN: char = '\u{2009}';
pub const MEDIUM: char = '\u{205f}';
pub const THICK: char = '\u{2004}';
pub const QUAD: char = '\u{2003}';

pub fn space_em(ch: char) -> Option<f32> {
    Some(match ch {
        THIN => 3.0 / 18.0,
        MEDIUM => 4.0 / 18.0,
        THICK => 1.0 / 3.0,
        QUAD => 1.0,
        _ => return None,
    })
}

#[derive(Clone, Copy)]
pub enum Gap {
    Thin,
    Medium,
    Thick,
}

impl Gap {
    pub fn width(self) -> f32 {
        match self {
            Self::Thin => 3.0 / 18.0,
            Self::Medium => 4.0 / 18.0,
            Self::Thick => 5.0 / 18.0,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::Thin => "\u{2009}",
            Self::Medium => "\u{205f}",
            Self::Thick => "\u{2005}",
        }
    }
}

fn gap(left: Atom, right: Atom) -> Option<Gap> {
    use Atom::*;
    match (left, right) {
        (Open, _) | (_, Close | Punctuation) => None,
        (Relation, _) | (_, Relation) => Some(Gap::Thick),
        (Binary, _) | (_, Binary) => Some(Gap::Medium),
        (Punctuation, _) | (_, Name | Inner) | (Inner, _) | (Name, Ordinary) => Some(Gap::Thin),
        _ => None,
    }
}

/// Pair each item with the spacing from the preceding atom. Explicit glue has its own width.
pub fn row(items: &[MathNode]) -> impl Iterator<Item = (&MathNode, Option<Gap>, bool)> {
    use Atom::*;
    let mut atoms = items
        .iter()
        .filter(|node| !matches!(node, MathNode::Space(_)));
    let mut next = atoms.next().map(atom);
    let mut prev = None;
    items.iter().map(move |node| {
        if matches!(node, MathNode::Space(_)) {
            return (node, None, false);
        }
        let mut current = next.take().unwrap_or(Ordinary);
        next = atoms.next().map(atom);
        if current == Binary
            && (matches!(
                prev,
                None | Some(Open | Binary | Relation | Punctuation | Name)
            ) || matches!(next, None | Some(Close | Relation | Punctuation)))
        {
            current = Ordinary;
        }
        let spacing = prev.and_then(|previous| gap(previous, current));
        prev = Some(current);
        (node, spacing, current == Binary)
    })
}
