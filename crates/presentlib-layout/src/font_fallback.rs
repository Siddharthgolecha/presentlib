//! Resolve CSS font lists once, before shaping and native export see the text runs.

use std::borrow::Cow;
use std::collections::HashMap;

use cosmic_text::{Family, FontSystem, Style, Weight, fontdb};
use presentlib_ir::{BulletItem, FontChoice, FontResolver, NodeKind, ResolutionKind, RichSpan};
use presentlib_style::{ComputedStyle, StyledNode};
use unicode_segmentation::UnicodeSegmentation;

pub(crate) fn resolve_tree<'a>(
    mut root: Cow<'a, StyledNode>,
    fonts: &mut FontSystem,
    resolver: &dyn FontResolver,
    budget: &mut SplitBudget,
) -> Cow<'a, StyledNode> {
    if has_font_lists(&root) {
        let mut pass = FallbackPass {
            fonts,
            resolver,
            faces: HashMap::new(),
            budget,
        };
        pass.resolve_node(root.to_mut());
    }
    root
}

fn has_font_lists(root: &StyledNode) -> bool {
    let listed = |span: &RichSpan| !span.font_fallbacks.is_empty();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if !node.style.font_fallbacks.is_empty() {
            return true;
        }
        let found = match &node.node.kind {
            NodeKind::Text { paragraphs, .. }
            | NodeKind::Shape {
                label: Some(paragraphs),
                ..
            } => paragraphs.iter().flatten().any(listed),
            NodeKind::Bullets { items, .. } => bullets_have_font_lists(items),
            NodeKind::Table { rows, caption, .. } => {
                rows.iter().flatten().any(|cell| {
                    if cell.paragraphs.is_empty() {
                        cell.spans.iter().any(listed)
                    } else {
                        cell.paragraphs.iter().flatten().any(listed)
                    }
                }) || caption.iter().flatten().flatten().any(listed)
            }
            NodeKind::Checkbox { label, .. }
            | NodeKind::Fieldset {
                legend: Some(label),
                ..
            } => label.iter().any(listed),
            _ => false,
        };
        if found {
            return true;
        }
        stack.extend(&node.children);
    }
    false
}

fn bullets_have_font_lists(items: &[BulletItem]) -> bool {
    items.iter().any(|item| {
        item.spans
            .iter()
            .any(|span| !span.font_fallbacks.is_empty())
            || bullets_have_font_lists(&item.children)
    })
}

/// Splits can amplify one text node into many runs, so bound their total across the deck.
pub(crate) struct SplitBudget {
    remaining: usize,
    pub(crate) exhausted: bool,
}

impl SplitBudget {
    pub(crate) fn new() -> Self {
        Self {
            remaining: presentlib_ir::security::limits().html_nodes,
            exhausted: false,
        }
    }

    fn take(&mut self) -> bool {
        if self.remaining == 0 {
            self.exhausted = true;
            return false;
        }
        self.remaining -= 1;
        true
    }
}

struct FallbackPass<'a> {
    fonts: &'a mut FontSystem,
    resolver: &'a dyn FontResolver,
    faces: HashMap<(String, u16, bool), Option<fontdb::ID>>,
    budget: &'a mut SplitBudget,
}

#[derive(Clone, Copy)]
struct FaceStyle {
    weight: u16,
    italic: bool,
}

impl FaceStyle {
    fn with_span(self, span: &RichSpan) -> Self {
        Self {
            weight: span
                .bold
                .map_or(self.weight, |bold| if bold { 700 } else { 400 }),
            italic: span.italic.unwrap_or(self.italic),
        }
    }
}

impl FallbackPass<'_> {
    /// Repeated clusters share the database's coverage cache and the same queried face.
    fn face(&mut self, family: &str, style: FaceStyle) -> Option<fontdb::ID> {
        *self
            .faces
            .entry((family.to_owned(), style.weight, style.italic))
            .or_insert_with(|| {
                self.fonts.db().query(&fontdb::Query {
                    families: &[Family::Name(family)],
                    weight: Weight(style.weight),
                    style: if style.italic {
                        Style::Italic
                    } else {
                        Style::Normal
                    },
                    ..Default::default()
                })
            })
    }

    fn choices(
        &self,
        family: &str,
        style: Option<presentlib_ir::ThemeFont>,
        rest: &[FontChoice],
    ) -> Vec<FontChoice> {
        let candidates = std::iter::once(FontChoice {
            family: family.to_owned(),
            theme: style,
        })
        .chain(rest.iter().cloned());
        let mut resolved = Vec::new();
        for candidate in candidates {
            let resolution = self.resolver.resolve(&candidate.family);
            if resolution.kind != ResolutionKind::Fallback
                && !resolved
                    .iter()
                    .any(|chosen: &FontChoice| chosen.family == resolution.actual)
            {
                resolved.push(FontChoice {
                    family: resolution.actual,
                    theme: candidate.theme,
                });
            }
        }
        if resolved.is_empty() {
            resolved.push(FontChoice {
                family: family.to_owned(),
                theme: style,
            });
        }
        resolved
    }

    fn resolve_node(&mut self, node: &mut StyledNode) {
        let style = &mut node.style;
        let defaults = if style.font_fallbacks.is_empty() {
            Vec::new()
        } else {
            let choices = self.choices(&style.font_family, style.font_theme, &style.font_fallbacks);
            style.font_family.clone_from(&choices[0].family);
            style.font_theme = choices[0].theme;
            style.font_fallbacks.clear();
            choices
        };
        self.resolve_node_text(&mut node.node.kind, style, &defaults);
        for child in &mut node.children {
            self.resolve_node(child);
        }
    }

    fn resolve_node_text(
        &mut self,
        kind: &mut NodeKind,
        style: &ComputedStyle,
        defaults: &[FontChoice],
    ) {
        let face = FaceStyle {
            weight: style.font_weight.native_numeric(),
            italic: style.italic,
        };
        let paragraphs = |pass: &mut Self, paragraphs: &mut [Vec<RichSpan>]| {
            for spans in paragraphs {
                pass.resolve_spans(spans, face, defaults);
            }
        };
        match kind {
            NodeKind::Text {
                paragraphs: text, ..
            }
            | NodeKind::Shape {
                label: Some(text), ..
            } => paragraphs(self, text),
            NodeKind::Bullets { items, .. } => self.resolve_bullets(items, face, defaults),
            NodeKind::Table { rows, caption, .. } => {
                for cell in rows.iter_mut().flatten() {
                    if cell.paragraphs.is_empty() {
                        self.resolve_spans(&mut cell.spans, face, defaults);
                    } else {
                        paragraphs(self, &mut cell.paragraphs);
                        cell.spans = cell.paragraphs.iter().flatten().cloned().collect();
                    }
                }
                if let Some(text) = caption {
                    paragraphs(self, text);
                }
            }
            NodeKind::Checkbox { label, .. }
            | NodeKind::Fieldset {
                legend: Some(label),
                ..
            } => {
                self.resolve_spans(label, face, defaults);
            }
            NodeKind::Chart(spec) if !defaults.is_empty() => {
                spec.font_family = Some(style.font_family.clone());
            }
            _ => {}
        }
    }

    fn resolve_bullets(
        &mut self,
        items: &mut [BulletItem],
        face: FaceStyle,
        defaults: &[FontChoice],
    ) {
        for item in items {
            self.resolve_spans(&mut item.spans, face, defaults);
            self.resolve_bullets(&mut item.children, face, defaults);
        }
    }

    fn resolve_spans(
        &mut self,
        spans: &mut Vec<RichSpan>,
        face: FaceStyle,
        defaults: &[FontChoice],
    ) {
        if defaults.is_empty() && !spans.iter().any(|span| !span.font_fallbacks.is_empty()) {
            return;
        }
        let source = std::mem::take(spans);
        for mut span in source {
            let override_choices;
            let explicit = span.font_family.is_some();
            let choices = if let Some(family) = &span.font_family {
                if span.font_fallbacks.is_empty() {
                    spans.push(span);
                    continue;
                }
                override_choices = self.choices(family, span.font_theme, &span.font_fallbacks);
                &override_choices
            } else {
                defaults
            };
            span.font_fallbacks.clear();
            let Some(first) = choices.first() else {
                spans.push(span);
                continue;
            };
            if span.code || span.field.is_some() || span.math.is_some() || span.text.is_empty() {
                if explicit && !span.code {
                    set_span_face(&mut span, first);
                }
                spans.push(span);
            } else {
                self.split_span(spans, span, choices, face, explicit);
            }
        }
    }

    fn split_span(
        &mut self,
        out: &mut Vec<RichSpan>,
        span: RichSpan,
        choices: &[FontChoice],
        style: FaceStyle,
        explicit: bool,
    ) {
        if self.budget.exhausted || choices.len() == 1 {
            let mut span = span;
            if explicit {
                set_span_face(&mut span, &choices[0]);
            }
            out.push(span);
            return;
        }
        let style = style.with_span(&span);
        let faces: Vec<_> = choices
            .iter()
            .map(|choice| self.face(&choice.family, style))
            .collect();
        let pick = |this: &mut Self, cluster: &str| {
            faces
                .iter()
                .position(|face| face.is_some_and(|id| covers_cluster(this.fonts, id, cluster)))
                .unwrap_or(0)
        };
        let mut start = 0;
        let mut prev = 0;
        for (index, cluster) in span.text.grapheme_indices(true) {
            // Keep line breaks and whitespace with the surrounding text.
            let next = if cluster.chars().all(char::is_whitespace) {
                prev
            } else {
                pick(self, cluster)
            };
            if index > 0 && next != prev {
                if !self.budget.take() {
                    // The rest of the text cannot be split safely; keep it on the first
                    // candidate, as the run-limit diagnostic promises.
                    prev = 0;
                    break;
                }
                push_run(
                    out,
                    &span,
                    &span.text[start..index],
                    &choices[prev],
                    explicit || prev != 0,
                );
                start = index;
            }
            prev = next;
        }
        if start == 0 && !explicit && prev == 0 {
            out.push(span);
        } else {
            push_run(
                out,
                &span,
                &span.text[start..],
                &choices[prev],
                explicit || prev != 0,
            );
        }
    }
}

fn covers_cluster(fonts: &mut FontSystem, id: fontdb::ID, cluster: &str) -> bool {
    let Some(font) = fonts.get_font(id) else {
        return false;
    };
    cluster
        .chars()
        .filter(|&ch| !matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe0e}' | '\u{fe0f}'))
        .all(|ch| font.rustybuzz().glyph_index(ch).is_some())
}

fn set_span_face(span: &mut RichSpan, choice: &FontChoice) {
    span.font_family = Some(choice.family.clone());
    span.font_theme = choice.theme;
}

fn push_run(
    out: &mut Vec<RichSpan>,
    source: &RichSpan,
    text: &str,
    choice: &FontChoice,
    write_face: bool,
) {
    let mut span = RichSpan {
        text: text.to_owned(),
        ..source.clone()
    };
    if write_face {
        set_span_face(&mut span, choice);
    }
    out.push(span);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhausted_run_budget_uses_first_face_for_the_unsplit_remainder() {
        let mut fonts = presentlib_fonts::bundled_font_system();
        let resolver = presentlib_fonts::FontCatalog::from_font_system(&fonts);
        let choices = [
            FontChoice {
                family: "Caladea".into(),
                theme: None,
            },
            FontChoice {
                family: "Liberation Sans".into(),
                theme: None,
            },
        ];
        let mut budget = SplitBudget {
            remaining: 1,
            exhausted: false,
        };
        let mut pass = FallbackPass {
            fonts: &mut fonts,
            resolver: &resolver,
            faces: HashMap::new(),
            budget: &mut budget,
        };
        let mut out = Vec::new();
        pass.split_span(
            &mut out,
            RichSpan::plain("Latin Ω Latin"),
            &choices,
            FaceStyle {
                weight: 400,
                italic: false,
            },
            true,
        );

        assert!(budget.exhausted);
        assert_eq!(
            out.iter()
                .map(|span| (span.text.as_str(), span.font_family.as_deref()))
                .collect::<Vec<_>>(),
            [("Latin ", Some("Caladea")), ("Ω Latin", Some("Caladea"))]
        );
    }
}
