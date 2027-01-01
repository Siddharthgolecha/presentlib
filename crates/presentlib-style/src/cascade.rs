//! The cascade: matching stylesheet rules, ordering declarations, and styling a node tree.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use presentlib_ir::{
    ContainerQuery, Declaration, Diagnostic, DiagnosticLevel, GeneratedSide, Length, Node,
    NodeKind, SlideSize, SourceSpan, Stylesheet, SupportsCondition, Theme,
};

use crate::animation::{AnimationBudget, AnimationDeclarations};
use crate::css_math::{ValueEnv, resolve_lengths};
use crate::declarations::{
    AttrContext, CascadePass, TypographyOverrides, apply_declaration, apply_html_attrs,
    apply_kind_defaults,
};
use crate::selectors::{AncestorRef, NodeSite, SiblingPos, match_selector};
use crate::smartart::{lower_css_smartart, style_explicit_smartart};
use crate::values::{VarScope, contains_var, expand_vars, resolve_custom_properties};
use crate::{ComputedStyle, Display, StyledNode};

/// Read-only inputs shared by every node of one styling pass.
#[derive(Clone, Copy)]
pub(crate) struct StyleCtx<'a> {
    pub(crate) rules: &'a RuleIndex<'a>,
    pub(crate) layers: &'a HashMap<&'a str, usize>,
    pub(crate) cascade_work: &'a Cell<usize>,
    pub(crate) vars: &'a VarScope<'a>,
    pub(crate) theme: &'a Theme,
    pub(crate) viewport: SlideSize,
    pub(crate) root_font: f32,
    pub(crate) typography: TypographyOverrides,
    pub(crate) diagnostics: &'a RefCell<Vec<Diagnostic>>,
    pub(crate) generated: Option<GeneratedSide>,
    pub(crate) has_generated: bool,
    pub(crate) generated_bytes: &'a Cell<usize>,
    pub(crate) counters: &'a RefCell<crate::counters::Counters>,
    pub(crate) container_ancestors: &'a RefCell<Vec<ContainerAncestor>>,
    pub(crate) container_sizes: &'a crate::ContainerSizes,
    pub(crate) container_scope: usize,
    pub(crate) count: bool,
    pub(crate) animation_budget: &'a AnimationBudget,
    pub(crate) source_nodes: &'a crate::native_text::SourceNodes,
    /// The corporate template and slide layout name, while styling a slide of a templated deck.
    pub(crate) template: Option<(&'a presentlib_ir::TemplatePackage, Option<&'a str>)>,
}

type RulePosition = (usize, usize);

pub(crate) struct RuleIndex<'a> {
    sheets: &'a [Stylesheet],
    ids: HashMap<&'a str, Vec<RulePosition>>,
    classes: HashMap<&'a str, Vec<RulePosition>>,
    fallback: Vec<RulePosition>,
}

impl<'a> RuleIndex<'a> {
    pub(crate) fn new(sheets: &'a [Stylesheet]) -> Self {
        let mut index = Self {
            sheets,
            ids: HashMap::new(),
            classes: HashMap::new(),
            fallback: Vec::new(),
        };
        for (sheet_idx, sheet) in sheets.iter().enumerate() {
            for (rule_idx, rule) in sheet.rules.iter().enumerate() {
                let position = (sheet_idx, rule_idx);
                for selector in &rule.selectors {
                    let subject = selector
                        .rest
                        .last()
                        .map_or(&selector.head, |(_, part)| part);
                    if let Some(id) = subject.id.as_deref() {
                        index.ids.entry(id).or_default().push(position);
                    } else if let Some(class) = subject.classes.first() {
                        index.classes.entry(class).or_default().push(position);
                    } else {
                        index.fallback.push(position);
                        break;
                    }
                }
            }
        }
        index
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ContainerAncestor {
    pub(crate) names: Vec<String>,
    pub(crate) inline_size: Option<f32>,
    pub(crate) block_size: Option<f32>,
    pub(crate) supports_block_size: bool,
}

impl ContainerAncestor {
    fn matches(&self, query: &ContainerQuery) -> bool {
        query.matches_sizes(self.inline_size, self.block_size)
    }
}

/// A stylesheet declaration that matched a node, with its cascade ordering keys.
struct MatchedDecl<'a> {
    important: bool,
    layer_order: usize,
    specificity: (u32, u32, u32),
    sheet_idx: usize,
    rule_order: usize,
    declaration_order: usize,
    layer: Option<&'a str>,
    decl: &'a Declaration,
    origin: Option<&'a str>,
    span: Option<SourceSpan>,
    reverted_components: u16,
}

impl<'a> MatchedDecl<'a> {
    fn source(&self) -> DeclarationSource<'a> {
        DeclarationSource {
            decl: self.decl,
            origin: self.origin,
            span: self.span,
            reverted_components: self.reverted_components,
        }
    }
}

/// What one cascade run applies declarations to.
#[derive(Clone, Copy)]
struct CascadeInput<'a> {
    node: &'a Node,
    vars: &'a VarScope<'a>,
    inherited_font: f32,
    parent: &'a ComputedStyle,
}

fn cascade_layer_order(
    layer: Option<&str>,
    important: bool,
    layers: &HashMap<&str, usize>,
) -> usize {
    let Some(layer) = layer else {
        return if important { 0 } else { layers.len() + 1 };
    };
    let index = layers.get(layer).copied().unwrap_or(0);
    if important {
        layers.len() - index
    } else {
        index + 1
    }
}

fn without_reverted_layers<'a>(matched: Vec<MatchedDecl<'a>>) -> Vec<MatchedDecl<'a>> {
    if !matched
        .iter()
        .any(|entry| entry.decl.value.eq_ignore_ascii_case("revert-layer"))
    {
        return matched;
    }
    let mut reverted = vec![0u16; matched.len()];
    loop {
        let mut reverts = Vec::new();
        for property in matched
            .iter()
            .flat_map(|declaration| affected_properties(&declaration.decl.name))
        {
            for important in [false, true] {
                let winner = matched
                    .iter()
                    .enumerate()
                    .filter(|(index, declaration)| {
                        let properties = affected_properties(&declaration.decl.name);
                        declaration.important == important
                            && properties.iter().enumerate().any(|(component, candidate)| {
                                *candidate == property && reverted[*index] & (1 << component) == 0
                            })
                    })
                    .max_by_key(|(_, declaration)| cascade_rank(declaration, property));
                if let Some((index, winner)) = winner
                    && winner.decl.value.eq_ignore_ascii_case("revert-layer")
                {
                    reverts.push((index, winner.important, winner.layer, property));
                }
            }
        }
        if reverts.is_empty() {
            break;
        }
        let mut changed = false;
        for (revert_index, important, layer, property) in reverts {
            for (index, declaration) in matched.iter().enumerate() {
                let properties = affected_properties(&declaration.decl.name);
                if declaration.important != important
                    || declaration.layer != layer
                    || cascade_rank(declaration, property)
                        > cascade_rank(&matched[revert_index], property)
                {
                    continue;
                }
                if let Some(component) = properties
                    .iter()
                    .position(|candidate| *candidate == property)
                {
                    let bit = 1 << component;
                    if reverted[index] & bit == 0 {
                        reverted[index] |= bit;
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    matched
        .into_iter()
        .zip(reverted)
        .filter_map(|(mut declaration, reverted)| {
            let component_count = affected_properties(&declaration.decl.name).len();
            let all_reverted = (1u16 << component_count) - 1;
            (reverted != all_reverted).then(|| {
                declaration.reverted_components = reverted;
                declaration
            })
        })
        .collect()
}

fn cascade_rank(
    declaration: &MatchedDecl<'_>,
    property: &str,
) -> (usize, (u32, u32, u32), usize, usize, usize, usize) {
    (
        declaration.layer_order,
        declaration.specificity,
        declaration.sheet_idx,
        declaration.rule_order,
        declaration.declaration_order,
        affected_properties(&declaration.decl.name)
            .iter()
            .position(|candidate| *candidate == property)
            .unwrap_or(0),
    )
}

/// Property names directly set by a shorthand. Keep this list limited to the
/// shorthand families whose computed values have independently addressable fields.
fn affected_properties(name: &str) -> Vec<&str> {
    match name {
        "margin" => vec!["margin-top", "margin-right", "margin-bottom", "margin-left"],
        "padding" => vec![
            "padding-top",
            "padding-right",
            "padding-bottom",
            "padding-left",
        ],
        "inset" => vec!["top", "right", "bottom", "left"],
        "border" => vec![
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ],
        "border-width" => vec![
            "border-top-width",
            "border-right-width",
            "border-bottom-width",
            "border-left-width",
        ],
        "border-style" => vec![
            "border-top-style",
            "border-right-style",
            "border-bottom-style",
            "border-left-style",
        ],
        "border-color" => vec![
            "border-top-color",
            "border-right-color",
            "border-bottom-color",
            "border-left-color",
        ],
        "border-top" => vec!["border-top-width", "border-top-style", "border-top-color"],
        "border-right" => vec![
            "border-right-width",
            "border-right-style",
            "border-right-color",
        ],
        "border-bottom" => vec![
            "border-bottom-width",
            "border-bottom-style",
            "border-bottom-color",
        ],
        "border-left" => vec![
            "border-left-width",
            "border-left-style",
            "border-left-color",
        ],
        "gap" => vec!["row-gap", "column-gap"],
        "grid-column" => vec!["grid-column-start", "grid-column-end"],
        "grid-row" => vec!["grid-row-start", "grid-row-end"],
        "grid-area" => vec![
            "grid-area-name",
            "grid-row-start",
            "grid-column-start",
            "grid-row-end",
            "grid-column-end",
        ],
        "flex" => vec!["flex-grow", "flex-shrink", "flex-basis"],
        "flex-flow" => vec!["flex-direction", "flex-wrap"],
        "background" => vec![
            "background-color",
            "background-image",
            "background-position",
        ],
        _ => vec![name],
    }
}

pub(crate) fn supports_condition(condition: &SupportsCondition, theme: &Theme) -> bool {
    match condition {
        SupportsCondition::Declaration { property, value } if property.starts_with("--") => {
            property.len() > 2
                && !value.trim().is_empty()
                && !value.trim().eq_ignore_ascii_case("revert")
        }
        SupportsCondition::Declaration { property, value } => {
            crate::declarations::supports_declaration(property, value, theme)
        }
        SupportsCondition::Not(condition) => !supports_condition(condition, theme),
        SupportsCondition::And(conditions) => conditions
            .iter()
            .all(|condition| supports_condition(condition, theme)),
        SupportsCondition::Or(conditions) => conditions
            .iter()
            .any(|condition| supports_condition(condition, theme)),
    }
}

impl StyleCtx<'_> {
    fn charge_cascade_work(&self, cost: usize) -> bool {
        let remaining = self.cascade_work.get().saturating_sub(cost);
        self.cascade_work.set(remaining);
        remaining != 0
    }

    /// Collect declarations of every rule matching the node at `site`, sorted by
    /// `(important, specificity, sheet_idx, rule_order)`.
    fn matching_declarations(&self, site: NodeSite<'_>) -> Vec<MatchedDecl<'_>> {
        let mut matched = Vec::new();
        let index = self.rules;
        let candidates = std::iter::once(&index.fallback)
            .chain(site.node.id.as_deref().and_then(|id| index.ids.get(id)))
            .chain(
                site.node
                    .classes
                    .iter()
                    .filter_map(|class| index.classes.get(class.as_str())),
            );
        let mut positions = Vec::new();
        for bucket in candidates {
            if !self.charge_cascade_work(bucket.len()) {
                return matched;
            }
            positions.extend(bucket);
        }
        positions.sort_unstable();
        positions.dedup();
        if !self.charge_cascade_work(index.sheets.len()) {
            return matched;
        }
        for (sheet_idx, rule_idx) in positions {
            let sheet = &index.sheets[sheet_idx];
            let rule = &sheet.rules[rule_idx];
            let source = sheet.sources.get(rule.order);
            if source.is_some_and(|source| {
                !source.applies(self.viewport.width_pt, self.viewport.height_pt)
                    || !source.container_queries.iter().all(|query| {
                        self.container_ancestors
                            .borrow()
                            .iter()
                            .rev()
                            .find(|container| {
                                (!query.requires_height() || container.supports_block_size)
                                    && query.name.as_ref().is_none_or(|name| {
                                        container.names.iter().any(|candidate| candidate == name)
                                    })
                            })
                            .is_some_and(|container| container.matches(query))
                    })
            }) {
                continue;
            }
            let mut best_spec: Option<(u32, u32, u32)> = None;
            for sel in &rule.selectors {
                let mut work = self.cascade_work.get();
                let matches = match_selector(sel, site, self.generated, &mut work);
                self.cascade_work.set(work);
                if work == 0 {
                    return Vec::new();
                }
                if matches {
                    let spec = sel.specificity();
                    if best_spec.is_none_or(|b| spec > b) {
                        best_spec = Some(spec);
                    }
                }
            }
            if let Some(specificity) = best_spec {
                if !self.charge_cascade_work(rule.declarations.len()) {
                    return Vec::new();
                }
                if source.is_some_and(|source| {
                    !source
                        .supports
                        .iter()
                        .all(|condition| supports_condition(condition, self.theme))
                }) {
                    continue;
                }
                let mut audio_spans = source.into_iter().flat_map(|s| &s.audio_spans).peekable();
                for (index, decl) in rule.declarations.iter().enumerate() {
                    let span = audio_spans
                        .next_if(|(i, _)| *i == index)
                        .map(|(_, span)| *span)
                        .or_else(|| source.map(|s| s.span));
                    matched.push(MatchedDecl {
                        important: decl.important,
                        layer_order: cascade_layer_order(
                            rule.layer.as_deref(),
                            decl.important,
                            self.layers,
                        ),
                        specificity,
                        sheet_idx,
                        rule_order: rule.order,
                        declaration_order: index,
                        layer: rule.layer.as_deref(),
                        decl,
                        origin: sheet.origin.as_deref(),
                        span,
                        reverted_components: 0,
                    });
                }
            }
        }
        matched.sort_by_key(|m| {
            (
                m.important,
                m.layer_order,
                m.specificity,
                m.sheet_idx,
                m.rule_order,
                m.declaration_order,
            )
        });
        without_reverted_layers(matched)
    }

    // Preserve declaration processing order across var resolution, CSS-wide
    // keywords, rollback, animations, and property-specific handlers.
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    fn apply(
        &self,
        entry: DeclarationSource<'_>,
        node: &Node,
        style: &mut ComputedStyle,
        unset: &ComputedStyle,
        parent: &ComputedStyle,
        cx: AttrContext<'_>,
        animations: &mut AnimationDeclarations,
    ) -> bool {
        let decl = entry.decl;
        let animation = AnimationDeclarations::handles(&decl.name);
        if animation && self.animation_budget.charge(decl.value.len()).is_err() {
            return false;
        }
        let env = cx.env;
        let mut value = expand_vars(&decl.value, cx.vars);
        let has_vars = contains_var(&decl.value);
        if value.is_none() && contains_var(&decl.value) {
            let reset = if animation {
                animations.unset(&decl.name);
                true
            } else {
                crate::declarations::apply_unset_declaration(&decl.name, style, unset)
            };
            self.notice(
                entry,
                format!(
                    "unresolved or unsupported CSS value for `{}`: {}",
                    decl.name, decl.value
                ),
            );
            return reset;
        }
        if let Some(value) = &value
            && !["inherit", "unset", "initial", "revert", "revert-layer"]
                .iter()
                .any(|keyword| value.eq_ignore_ascii_case(keyword))
            && let Some(applied) =
                crate::layout_math::apply_layout_math(&decl.name, value, env, style, cx.theme)
        {
            if !applied {
                self.notice(
                    entry,
                    format!(
                        "unsupported CSS declaration `{}: {}`",
                        decl.name, decl.value
                    ),
                );
            }
            return if !applied && has_vars {
                crate::declarations::apply_unset_declaration(&decl.name, style, unset)
            } else {
                applied
            };
        }
        if takes_lengths(&decl.name) {
            value = value.and_then(|v| resolve_lengths(&v, env));
        }
        let Some(mut value) = value else {
            self.notice(
                entry,
                format!(
                    "unresolved or unsupported CSS value for `{}`: {}",
                    decl.name, decl.value
                ),
            );
            return has_vars
                && crate::declarations::apply_unset_declaration(&decl.name, style, unset);
        };
        let reset = if value.eq_ignore_ascii_case("inherit") {
            Some(parent)
        } else if value.eq_ignore_ascii_case("unset") {
            Some(unset)
        } else {
            None
        };
        if let Some(reset) = reset
            && !animation
        {
            let before = (entry.reverted_components != 0).then(|| style.clone());
            if crate::declarations::apply_unset_declaration(&decl.name, style, reset) {
                restore_reverted_components(
                    &decl.name,
                    style,
                    before.as_ref(),
                    entry.reverted_components,
                );
                return true;
            }
        }
        if decl.name == "font-size" {
            value = env.resolve_font_percentage(value);
        }
        if animation
            && self
                .animation_budget
                .charge(value.len().saturating_sub(decl.value.len()))
                .is_err()
        {
            return false;
        }
        if decl.name == "content"
            && self.generated.is_some()
            && let Some(content) = crate::native_text::generated_value(&value, node, |_| 0)
        {
            style.generated_content = content.map(|_| value);
            return true;
        }
        if matches!(decl.name.as_str(), "counter-reset" | "counter-increment") {
            let destination = if decl.name == "counter-reset" {
                (&mut style.counter_reset, 0)
            } else {
                (&mut style.counter_increment, 1)
            };
            if let Some(list) = crate::counters::parse_counter_list(&value, destination.1) {
                *destination.0 = list;
                return true;
            }
        }
        if decl.name == "clip-path" && !matches!(node.kind, NodeKind::Image { .. }) {
            self.notice(entry, "CSS clip-path is supported only on images".into());
            return has_vars
                && crate::declarations::apply_unset_declaration(&decl.name, style, unset);
        }
        if decl.name == "filter"
            && value
                .get(..12)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("drop-shadow("))
            && !matches!(node.kind, NodeKind::Shape { .. } | NodeKind::Image { .. })
        {
            self.notice(entry, "unsupported CSS filter: drop-shadow() supports editable shapes and images; other filters are not supported".into());
            return has_vars
                && crate::declarations::apply_unset_declaration(&decl.name, style, unset);
        }
        if node.tag == "slide"
            && let Some(valid) =
                crate::declarations::audio::apply(&decl.name, &value, &mut style.slide_audio, false)
        {
            if valid {
                if decl.name != "background-audio-loop" {
                    crate::declarations::audio::set_source(style, &decl.name, entry.audio_source());
                }
            } else {
                self.notice(entry, format!("invalid value for `{}`: {value}", decl.name));
            }
            return valid;
        }
        if let Some(applied) =
            self.apply_animation_declaration(entry, node, style, &value, has_vars, animations)
        {
            return applied;
        }
        if apply_declaration_with_reverted_components(
            &decl.name,
            &value,
            style,
            cx.theme,
            entry.reverted_components,
        ) {
            return true;
        }
        self.notice(
            entry,
            format!(
                "unsupported CSS declaration `{}: {}`",
                decl.name, decl.value
            ),
        );
        has_vars && crate::declarations::apply_unset_declaration(&decl.name, style, unset)
    }

    fn apply_animation_declaration(
        &self,
        entry: DeclarationSource<'_>,
        node: &Node,
        style: &mut ComputedStyle,
        value: &str,
        has_vars: bool,
        animations: &mut AnimationDeclarations,
    ) -> Option<bool> {
        let result = animations.apply(&entry.decl.name, value)?;
        if let Err(message) = result {
            self.notice(entry, message);
            if has_vars {
                animations.unset(&entry.decl.name);
                return Some(true);
            }
            return Some(false);
        }
        if matches!(
            entry.decl.name.as_str(),
            "animation-sound" | "-presentlib-animation-sound"
        ) && !node.attrs.contains_key("animate-sequence")
        {
            crate::declarations::audio::set_source(style, "animation-sound", entry.audio_source());
        }
        Some(true)
    }

    fn notice(&self, entry: DeclarationSource<'_>, message: String) {
        let message = if let Some(origin) = entry.origin {
            format!("{origin}: {message}")
        } else {
            message
        };
        let notice = Diagnostic {
            level: DiagnosticLevel::Advisory,
            slide: None,
            node_id: None,
            span: entry.span,
            message,
        };
        let mut diagnostics = self.diagnostics.borrow_mut();
        if !diagnostics.contains(&notice) {
            diagnostics.push(notice);
        }
    }

    /// Declarations in application order. `None` marks where presentational HTML attributes
    /// apply: after normal rules, before inline styles.
    fn ordered_declarations<'d>(
        &self,
        node: &'d Node,
        matched: &[MatchedDecl<'d>],
    ) -> Vec<Option<DeclarationSource<'d>>> {
        let inline = |(decl, reverted_components)| {
            Some(DeclarationSource {
                decl,
                origin: None,
                span: node.span,
                reverted_components,
            })
        };
        let inline_styles = if self.generated.is_some() {
            Vec::new()
        } else {
            without_reverted_inline(&node.inline_style)
        };
        let normal_rules = matched
            .iter()
            .filter(|m| !m.important)
            .map(|m| Some(m.source()));
        let important_rules = matched
            .iter()
            .filter(|m| m.important)
            .map(|m| Some(m.source()));
        normal_rules
            .chain(std::iter::once(None)) // Presentational attributes.
            .chain(
                inline_styles
                    .iter()
                    .copied()
                    .filter(|(declaration, _)| !declaration.important)
                    .map(inline),
            )
            .chain(important_rules)
            .chain(
                inline_styles
                    .iter()
                    .copied()
                    .filter(|(declaration, _)| declaration.important)
                    .map(inline),
            )
            .collect()
    }

    /// A new variable scope when any ordered declaration is a custom property.
    fn scoped_vars<'a>(
        &'a self,
        ordered: &[Option<DeclarationSource<'_>>],
    ) -> Option<VarScope<'a>> {
        let local: HashMap<_, _> = ordered
            .iter()
            .flatten()
            .filter(|entry| entry.decl.name.starts_with("--"))
            .filter(|entry| !entry.decl.value.eq_ignore_ascii_case("revert-layer"))
            .map(|entry| (entry.decl.name.clone(), entry.decl.value.clone()))
            .collect();
        (!local.is_empty()).then(|| resolve_custom_properties(self.vars, local))
    }

    /// Resolve direction before logical sides and font size before `em` lengths, then apply
    /// remaining declarations in cascade order.
    fn apply_ordered(
        &self,
        ordered: &[Option<DeclarationSource<'_>>],
        input: CascadeInput<'_>,
        style: &mut ComputedStyle,
        unset: &ComputedStyle,
        mut on_declaration: impl FnMut(&str),
    ) {
        let mut animations = AnimationDeclarations::default();
        let mut env = ValueEnv {
            font: input.inherited_font,
            root_font: self.root_font,
            viewport: self.viewport,
        };
        for pass in [
            CascadePass::Direction,
            CascadePass::FontSize,
            CascadePass::Remaining,
        ] {
            let attr_cx = AttrContext {
                vars: input.vars,
                theme: self.theme,
                env,
            };
            for item in ordered {
                if let Some(entry) = *item {
                    let name = entry.decl.name.as_str();
                    if !name.starts_with("--")
                        && pass.includes(name)
                        && self.apply(
                            entry,
                            input.node,
                            style,
                            unset,
                            input.parent,
                            attr_cx,
                            &mut animations,
                        )
                    {
                        on_declaration(name);
                    }
                } else if self.generated.is_none() {
                    apply_html_attrs(
                        input.node,
                        style,
                        unset,
                        attr_cx,
                        pass,
                        &mut on_declaration,
                        |name, value| {
                            self.diagnostics.borrow_mut().push(Diagnostic {
                                level: DiagnosticLevel::Warning,
                                slide: None,
                                node_id: input.node.id.clone(),
                                span: input.node.span,
                                message: format!("invalid value for `{name}`: {value}"),
                            });
                        },
                    );
                }
            }
            env.font = style.font_size;
        }
        if self.generated.is_none() && !self.animation_budget.exhausted() {
            match animations.resolve(
                input.node.attrs.get("animate-sequence"),
                self.animation_budget,
            ) {
                Ok(sequence) => style.animations = sequence,
                Err(message) => {
                    style.animations = Some(Vec::new());
                    if !self.animation_budget.exhausted() {
                        self.diagnostics.borrow_mut().push(Diagnostic {
                            level: DiagnosticLevel::Warning,
                            slide: None,
                            node_id: input.node.id.clone(),
                            span: input.node.span,
                            message,
                        });
                    }
                }
            }
        }
    }

    /// Cascade declarations in PresentLib precedence order. Return a new variable scope only
    /// when the node declares a custom property.
    pub(crate) fn cascade<'a>(
        &'a self,
        site: NodeSite<'_>,
        style: &mut ComputedStyle,
        inherited_style: &ComputedStyle,
        inherited_font: f32,
        on_declaration: impl FnMut(&str),
    ) -> Option<VarScope<'a>> {
        let matched = self.matching_declarations(site);
        let ordered = self.ordered_declarations(site.node, &matched);
        let scoped = self.scoped_vars(&ordered);
        let input = CascadeInput {
            node: site.node,
            vars: scoped.as_ref().unwrap_or(self.vars),
            inherited_font,
            parent: inherited_style,
        };
        let unset = ComputedStyle::inherit_from(inherited_style);
        self.apply_ordered(&ordered, input, style, &unset, on_declaration);
        scoped
    }

    pub(crate) fn initialize_deck_counters(&self, base: &ComputedStyle) {
        if !self.count {
            return;
        }
        let deck = Node::new("deck", NodeKind::Spacer);
        let site = NodeSite {
            node: &deck,
            ancestors: &[],
            pos: SiblingPos {
                index: 0,
                siblings: &[],
            },
        };
        let matched = self.matching_declarations(site);
        let ordered: Vec<_> = matched
            .iter()
            .filter(|entry| {
                matches!(
                    entry.decl.name.as_str(),
                    "counter-reset" | "counter-increment"
                )
            })
            .map(|entry| Some(entry.source()))
            .collect();
        let mut style = ComputedStyle::inherit_from(base);
        let unset = ComputedStyle::inherit_from(base);
        self.apply_ordered(
            &ordered,
            CascadeInput {
                node: &deck,
                vars: self.vars,
                inherited_font: base.font_size,
                parent: base,
            },
            &mut style,
            &unset,
            |_| {},
        );
        let mut counters = self.counters.borrow_mut();
        counters.enter();
        counters.apply(&style.counter_reset, &style.counter_increment);
        counters.enter();
    }
}

fn without_reverted_inline(declarations: &[Declaration]) -> Vec<(&Declaration, u16)> {
    let mut reverted = vec![0u16; declarations.len()];
    for (revert_index, revert) in declarations.iter().enumerate() {
        if !revert.value.eq_ignore_ascii_case("revert-layer") {
            continue;
        }
        for property in affected_properties(&revert.name) {
            for (index, declaration) in declarations.iter().enumerate() {
                if index > revert_index || declaration.important != revert.important {
                    continue;
                }
                let components = affected_properties(&declaration.name);
                if let Some(component) = components
                    .iter()
                    .position(|candidate| *candidate == property)
                {
                    reverted[index] |= 1 << component;
                }
            }
        }
    }
    declarations
        .iter()
        .enumerate()
        .filter_map(|(index, declaration)| {
            let component_count = affected_properties(&declaration.name).len();
            let all_reverted = (1u16 << component_count) - 1;
            (reverted[index] != all_reverted).then_some((declaration, reverted[index]))
        })
        .collect()
}

fn apply_declaration_with_reverted_components(
    name: &str,
    value: &str,
    style: &mut ComputedStyle,
    theme: &Theme,
    reverted_components: u16,
) -> bool {
    let before = (reverted_components != 0).then(|| style.clone());
    if !apply_declaration(name, value, style, theme) {
        return false;
    }
    restore_reverted_components(name, style, before.as_ref(), reverted_components);
    true
}

fn restore_reverted_components(
    name: &str,
    style: &mut ComputedStyle,
    before: Option<&ComputedStyle>,
    reverted_components: u16,
) {
    if let Some(before) = before {
        for (component, property) in affected_properties(name).iter().enumerate() {
            if reverted_components & (1 << component) != 0 {
                crate::declarations::apply_unset_declaration(property, style, before);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct DeclarationSource<'a> {
    decl: &'a Declaration,
    origin: Option<&'a str>,
    span: Option<SourceSpan>,
    reverted_components: u16,
}

impl DeclarationSource<'_> {
    fn audio_source(self) -> Option<crate::AudioSource> {
        let span = self.span?;
        Some(crate::AudioSource {
            origin: self.origin.map(str::to_owned),
            span,
        })
    }
}
fn takes_lengths(name: &str) -> bool {
    name.starts_with("grid-template-") && name != "grid-template-areas"
        || matches!(
            name,
            "grid-auto-rows"
                | "grid-auto-columns"
                | "border"
                | "border-radius"
                | "border-width"
                | "font-size"
                | "line-height"
                | "text-indent"
                | "letter-spacing"
                | "transform"
                | "transform-origin"
                | "box-shadow"
                | "filter"
                | "flex"
                | "flex-basis"
                | "gap"
                | "row-gap"
                | "column-gap"
                | "width"
                | "height"
                | "min-width"
                | "max-width"
                | "min-height"
                | "max-height"
                | "inset"
                | "top"
                | "right"
                | "bottom"
                | "left"
                | "padding"
                | "margin"
                | "background-size"
                | "background-position"
                | "object-position"
                | "clip-path"
        )
        || name.starts_with("padding-")
        || name.starts_with("margin-")
        || name.ends_with("-width")
        || name.ends_with("-radius")
        || matches!(
            name,
            "border-top" | "border-right" | "border-bottom" | "border-left"
        )
}

// Node styling intentionally keeps the ordered cascade and recursive tree
// construction together so inherited and generated state stays synchronized.
#[allow(clippy::too_many_lines)]
pub(crate) fn style_node(
    node: &Node,
    ancestors: &[AncestorRef<'_>],
    pos: SiblingPos<'_>,
    parent_style: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> StyledNode {
    let mut style = ComputedStyle::inherit_from(parent_style);

    // Tag / node-kind defaults come first, then the cascade. Text bound to a template
    // placeholder starts from the layout's text style instead of the tag's.
    apply_kind_defaults(node, &mut style, cx.theme, cx.typography);
    if let Some(text) = crate::deck::placeholder_text_style(node, cx.template) {
        crate::deck::apply_placeholder_text_base(&mut style, text);
    }
    let site = NodeSite {
        node,
        ancestors,
        pos,
    };
    let mut typography = cx.typography;
    let mut flex_size_authored = false;
    let mut authored_text = crate::AuthoredText::default();
    let mut border_authored = false;
    let scoped = cx.cascade(
        site,
        &mut style,
        parent_style,
        parent_style.font_size,
        |name| {
            typography.record(name);
            authored_text.record(name);
            border_authored |= matches!(node.kind, NodeKind::CodeBlock { .. })
                && matches!(
                    name,
                    "border" | "border-width" | "border-color" | "border-style"
                );
            flex_size_authored |=
                matches!(name, "flex" | "flex-grow" | "flex-shrink" | "flex-basis");
        },
    );
    style.authored_text = authored_text;
    style.border_authored = border_authored;
    let warp_advisory = if style.text_warp.is_some() {
        Some("text-warp is written as editable PowerPoint text; SVG previews do not warp text")
    } else if !style.text_warp_adjustments.is_empty() {
        Some("unsupported text-warp-adjustment without a text-warp preset")
    } else {
        None
    };
    if let Some(message) = warp_advisory {
        cx.diagnostics.borrow_mut().push(Diagnostic {
            level: DiagnosticLevel::Advisory,
            slide: None,
            node_id: node.id.clone(),
            span: node.span,
            message: message.into(),
        });
    }
    if let Some((mut shadow, uses_current_color)) = style.filter_shadow.take() {
        let image = matches!(node.kind, NodeKind::Image { .. });
        if uses_current_color {
            shadow.color = style.color;
        }
        if image && style.box_shadow.is_none() {
            style.picture_drop_shadow = Some(shadow);
        } else {
            let opaque = !image
                && style.opacity == 1.0
                && matches!(style.background, Some(crate::Background::Solid(color)) if color.a == 1.0)
                && style.background_image.is_none();
            if opaque && style.box_shadow.is_none() && style.inner_shadow.is_none() {
                style.box_shadow = Some(shadow);
            } else {
                let message = if image {
                    "unsupported CSS filter: drop-shadow() on an image cannot be combined with an outer box-shadow"
                } else {
                    "unsupported CSS filter: drop-shadow() requires an opaque solid shape without box-shadow"
                };
                let notice = Diagnostic {
                    level: DiagnosticLevel::Advisory,
                    slide: None,
                    node_id: node.id.clone(),
                    span: node.span,
                    message: message.into(),
                };
                let mut diagnostics = cx.diagnostics.borrow_mut();
                if !diagnostics.contains(&notice) {
                    diagnostics.push(notice);
                }
            }
        }
    }
    // Nested items of a list bound to a placeholder take the layout's deeper paragraph levels,
    // unless the list sets its own size.
    if matches!(node.kind, NodeKind::Bullets { .. })
        && !authored_text.has(crate::AuthoredText::SIZE)
        && let Some(levels) = crate::deck::placeholder_levels(node, cx.template)
    {
        style.list_level_font_sizes = levels
            .iter()
            .map(|level| level.font_size_pt.unwrap_or(style.font_size))
            .collect();
    }
    resolve_text_alignment(&mut style, parent_style, typography);
    if matches!(node.kind, NodeKind::Spacer)
        && (style.width != Length::Auto || style.height != Length::Auto)
        && !flex_size_authored
    {
        style.flex_grow = 0.0;
        style.flex_shrink = 0.0;
    }
    let cx = StyleCtx {
        vars: scoped.as_ref().unwrap_or(cx.vars),
        typography,
        count: cx.count && style.display != Display::None,
        ..cx
    };

    let mut next_ancestors = ancestors.to_vec();
    next_ancestors.push(AncestorRef { node, pos });
    let container_stack_start = cx.container_ancestors.borrow().len();
    push_query_container(&mut style, ancestors, pos, cx);
    let mut out_node = node.clone();
    style_own_content(&mut out_node.kind, &next_ancestors, &style, cx);
    let mut styled_children = Vec::new();
    if cx.count {
        let mut counters = cx.counters.borrow_mut();
        counters.apply(&style.counter_reset, &style.counter_increment);
        counters.enter();
    }
    if cx.has_generated {
        crate::native_text::insert_generated_text(
            site,
            &style,
            cx,
            GeneratedSide::Before,
            &mut out_node.kind,
            &mut styled_children,
        );
    }
    styled_children.extend(style_children(node, &next_ancestors, &style, cx));
    if cx.has_generated {
        crate::native_text::insert_generated_text(
            site,
            &style,
            cx,
            GeneratedSide::After,
            &mut out_node.kind,
            &mut styled_children,
        );
    }
    if cx.count {
        cx.counters.borrow_mut().leave();
    }
    // Explicit <smartart> / smartart="..." nodes: resolve per-item classes & inline styles.
    if let NodeKind::SmartArt(ref mut spec) = out_node.kind {
        style_explicit_smartart(spec, &style, &next_ancestors, cx);
        cx.container_ancestors
            .borrow_mut()
            .truncate(container_stack_start);
        return childless(out_node, style);
    }

    // CSS-driven SmartArt lowering (e.g. `.pipeline { smartart: chevron; }`)
    if let Some(kind) = lower_css_smartart(&out_node, &style, &styled_children) {
        out_node.kind = kind;
        cx.container_ancestors
            .borrow_mut()
            .truncate(container_stack_start);
        return childless(out_node, style);
    }

    cx.container_ancestors
        .borrow_mut()
        .truncate(container_stack_start);
    StyledNode {
        node: out_node,
        style,
        children: styled_children,
    }
}

fn push_query_container(
    style: &mut ComputedStyle,
    ancestors: &[AncestorRef<'_>],
    pos: SiblingPos<'_>,
    cx: StyleCtx<'_>,
) {
    if !style.container_inline_size || style.display == Display::None {
        return;
    }
    let path = ancestors
        .iter()
        .skip(2)
        .map(|ancestor| ancestor.pos.index)
        .chain((ancestors.len() > 1).then_some(pos.index))
        .collect();
    let key = (cx.container_scope, path);
    let measured = cx.container_sizes.get(&key).copied();
    style.container_query_inline_size = measured
        .map(|(width, _)| width)
        .or_else(|| fixed_container_size(style, false));
    style.container_query_block_size = if style.container_block_size {
        measured
            .and_then(|(_, height)| height)
            .or_else(|| fixed_container_size(style, true))
    } else {
        None
    };
    style.container_query_key = Some(key);
    cx.container_ancestors.borrow_mut().push(ContainerAncestor {
        names: style.container_names.clone(),
        inline_size: style.container_query_inline_size,
        block_size: style.container_query_block_size,
        supports_block_size: style.container_block_size,
    });
}

fn resolve_text_alignment(
    style: &mut ComputedStyle,
    parent_style: &ComputedStyle,
    typography: TypographyOverrides,
) {
    if style.dir != parent_style.dir
        && !typography.contains("text-align")
        && matches!(
            style.text_align,
            presentlib_ir::HAlign::Left | presentlib_ir::HAlign::Right
        )
    {
        style.text_align = if style.dir == presentlib_ir::TextDir::Rtl {
            presentlib_ir::HAlign::Right
        } else {
            presentlib_ir::HAlign::Left
        };
    }
}

fn fixed_container_size(style: &ComputedStyle, block: bool) -> Option<f32> {
    let property = if block {
        crate::LayoutMathProperty::Height
    } else {
        crate::LayoutMathProperty::Width
    };
    if style.layout_length_expression(property).is_some() {
        return None;
    }
    if style
        .padding_lengths
        .iter()
        .flatten()
        .any(|length| matches!(length, Length::Percent(_)))
    {
        return None;
    }
    let Length::Pt(size) = (if block { style.height } else { style.width }) else {
        return None;
    };
    if !size.is_finite() {
        return None;
    }
    let border = style.resolved_borders();
    let edges = if block {
        style.padding.vertical()
            + border.top.map_or(0.0, |side| side.width)
            + border.bottom.map_or(0.0, |side| side.width)
    } else {
        style.padding.horizontal()
            + border.left.map_or(0.0, |side| side.width)
            + border.right.map_or(0.0, |side| side.width)
    };
    let content_size = if style.content_box {
        size
    } else {
        size - edges
    };
    (content_size.is_finite() && content_size >= 0.0).then_some(content_size)
}

fn childless(node: Node, style: ComputedStyle) -> StyledNode {
    StyledNode {
        node,
        style,
        children: Vec::new(),
    }
}

/// Style every child of `node`; `ancestors` already ends with `node`.
fn style_children(
    node: &Node,
    ancestors: &[AncestorRef<'_>],
    style: &ComputedStyle,
    cx: StyleCtx<'_>,
) -> Vec<StyledNode> {
    let raw_children = node.children();
    raw_children
        .iter()
        .enumerate()
        .map(|(index, child)| {
            let pos = SiblingPos {
                index,
                siblings: raw_children,
            };
            style_node(child, ancestors, pos, style, cx)
        })
        .collect()
}

/// Style the content a node carries itself: chart axes and native text runs.
fn style_own_content(
    kind: &mut NodeKind,
    ancestors: &[AncestorRef<'_>],
    style: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    if let NodeKind::Chart(spec) = kind {
        spec.rtl = style.dir == presentlib_ir::TextDir::Rtl;
        spec.lang.clone_from(&style.lang);
        if style.font_family != cx.theme.body_font {
            spec.font_family = Some(style.font_family.clone());
        }
        apply_css_gridline_vars(spec, cx.vars);
        style_chart_axes(spec, ancestors, style.font_size, cx);
        style_chart_typography(spec, ancestors, style, cx);
    }
    crate::native_text::style_native_text(kind, ancestors, style, cx);
}

fn style_chart_typography(
    spec: &mut presentlib_ir::ChartSpec,
    ancestors: &[AncestorRef<'_>],
    style: &ComputedStyle,
    cx: StyleCtx<'_>,
) {
    use presentlib_ir::{AxisPos, chart::ChartTypography};
    spec.typography.scale = cx.viewport.width_pt / SlideSize::WIDESCREEN_16_9.width_pt;
    if style.authored_text.has(crate::AuthoredText::SIZE) {
        spec.typography.chart_pt = Some(style.font_size);
    }
    let resolve =
        |tag: &str, position: Option<&str>, source: Option<&presentlib_ir::SourceElement>| {
            let mut node = Node::new(tag, NodeKind::Spacer);
            if let Some(source) = source {
                node.attrs.clone_from(&source.attrs);
                node.inline_style.clone_from(&source.inline_style);
                node.id = source.attrs.get("id").cloned();
                node.classes = source
                    .attrs
                    .get("class")
                    .into_iter()
                    .flat_map(|classes| classes.split_ascii_whitespace())
                    .map(str::to_owned)
                    .collect();
            }
            if let Some(position) = position {
                node.attrs
                    .entry("pos".into())
                    .or_insert_with(|| position.to_owned());
            }
            let mut child = ComputedStyle::inherit_from(style);
            let mut authored = crate::AuthoredText::default();
            let siblings = std::slice::from_ref(&node);
            let site = NodeSite {
                node: &node,
                ancestors,
                pos: SiblingPos { index: 0, siblings },
            };
            let matched = cx.matching_declarations(site);
            let ordered = cx.ordered_declarations(&node, &matched);
            let scoped = cx.scoped_vars(&ordered);
            let unset = ComputedStyle::inherit_from(style);
            let font_only: Vec<_> = ordered
                .into_iter()
                .filter(|entry| entry.is_none_or(|entry| entry.decl.name == "font-size"))
                .collect();
            cx.apply_ordered(
                &font_only,
                CascadeInput {
                    node: &node,
                    vars: scoped.as_ref().unwrap_or(cx.vars),
                    inherited_font: style.font_size,
                    parent: style,
                },
                &mut child,
                &unset,
                |name| authored.record(name),
            );
            authored
                .has(crate::AuthoredText::SIZE)
                .then_some(child.font_size.clamp(1.0, 4000.0))
        };
    for (pos, name) in [
        (AxisPos::Left, "left"),
        (AxisPos::Right, "right"),
        (AxisPos::Bottom, "bottom"),
        (AxisPos::Top, "top"),
    ] {
        let source = spec
            .axes
            .iter()
            .find(|axis| axis.pos == pos)
            .and_then(|axis| axis.source.as_ref());
        spec.typography.axes_pt[ChartTypography::axis_index(pos)] =
            resolve("axis", Some(name), source);
    }
    let sources = std::mem::take(&mut spec.typography.children);
    let legend = sources.iter().rev().find(|entry| entry.tag == "legend");
    let labels = sources.iter().rev().find(|entry| entry.tag != "legend");
    spec.typography.legend_pt = resolve("legend", None, legend);
    spec.typography.labels_pt = resolve(
        labels.map_or("data-labels", |entry| entry.tag.as_str()),
        None,
        labels,
    );
}

fn apply_css_gridline_vars(spec: &mut presentlib_ir::ChartSpec, vars: &VarScope<'_>) {
    let mut major = presentlib_ir::GridlineStyle::default();
    let mut minor = presentlib_ir::GridlineStyle::default();
    if let Some(c) = vars.get("--gridline-color") {
        major.color = Some(c.trim().to_string());
    }
    if let Some(w) = vars
        .get("--gridline-width")
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
    {
        major.width_pt = Some(w);
    }
    if let Some(d) = vars
        .get("--gridline-dash")
        .and_then(presentlib_ir::GridlineDash::parse)
    {
        major.dash = Some(d);
    }
    if let Some(c) = vars.get("--minor-gridline-color") {
        minor.color = Some(c.trim().to_string());
    }
    if let Some(w) = vars
        .get("--minor-gridline-width")
        .and_then(|s| presentlib_ir::units::parse_pt(s).ok())
    {
        minor.width_pt = Some(w);
    }
    if let Some(d) = vars
        .get("--minor-gridline-dash")
        .and_then(presentlib_ir::GridlineDash::parse)
    {
        minor.dash = Some(d);
    }
    if major == presentlib_ir::GridlineStyle::default()
        && minor == presentlib_ir::GridlineStyle::default()
    {
        return;
    }
    if spec.axes.is_empty() {
        spec.axes.push(presentlib_ir::ChartAxis::default());
    }
    for axis in &mut spec.axes {
        merge_gridline_style(&mut axis.gridline_style, &major);
        merge_gridline_style(&mut axis.minor_gridline_style, &minor);
    }
}

fn merge_gridline_style(
    slot: &mut Option<presentlib_ir::GridlineStyle>,
    incoming: &presentlib_ir::GridlineStyle,
) {
    if *incoming == presentlib_ir::GridlineStyle::default() {
        return;
    }
    let target = slot.get_or_insert_with(Default::default);
    if target.color.is_none() {
        target.color.clone_from(&incoming.color);
    }
    if target.width_pt.is_none() {
        target.width_pt = incoming.width_pt;
    }
    if target.dash.is_none() {
        target.dash = incoming.dash;
    }
}

fn style_chart_axes(
    spec: &mut presentlib_ir::ChartSpec,
    ancestors: &[AncestorRef<'_>],
    inherited_font: f32,
    cx: StyleCtx<'_>,
) {
    let env = ValueEnv {
        font: inherited_font,
        root_font: cx.root_font,
        viewport: cx.viewport,
    };
    if spec.axes.is_empty() {
        let mut syn = Node::new("axis", NodeKind::Spacer);
        syn.attrs.insert("pos".into(), "left".into());
        let (major, minor) = resolve_axis_rule_styles(&syn, ancestors, env, cx);
        if major != presentlib_ir::GridlineStyle::default()
            || minor != presentlib_ir::GridlineStyle::default()
        {
            let mut ax = presentlib_ir::ChartAxis::default();
            merge_gridline_style(&mut ax.gridline_style, &major);
            merge_gridline_style(&mut ax.minor_gridline_style, &minor);
            spec.axes.push(ax);
        }
        return;
    }
    for axis in &mut spec.axes {
        let mut syn = Node::new("axis", NodeKind::Spacer);
        if let Some(src) = &axis.source {
            syn.attrs = src.attrs.clone();
            syn.id = src.attrs.get("id").cloned();
            if let Some(classes) = src.attrs.get("class") {
                syn.classes = classes
                    .split_ascii_whitespace()
                    .map(str::to_owned)
                    .collect();
            }
            syn.span = Some(src.span);
        } else {
            let pos = match axis.pos {
                presentlib_ir::AxisPos::Left => "left",
                presentlib_ir::AxisPos::Right => "right",
                presentlib_ir::AxisPos::Bottom => "bottom",
                presentlib_ir::AxisPos::Top => "top",
            };
            syn.attrs.insert("pos".into(), pos.into());
        }
        let (major, minor) = resolve_axis_rule_styles(&syn, ancestors, env, cx);
        merge_gridline_style(&mut axis.gridline_style, &major);
        merge_gridline_style(&mut axis.minor_gridline_style, &minor);
    }
}

fn resolve_axis_rule_styles(
    syn_axis: &Node,
    ancestors: &[AncestorRef<'_>],
    env: ValueEnv,
    cx: StyleCtx<'_>,
) -> (presentlib_ir::GridlineStyle, presentlib_ir::GridlineStyle) {
    let pos = SiblingPos {
        index: 0,
        siblings: std::slice::from_ref(syn_axis),
    };
    let site = NodeSite {
        node: syn_axis,
        ancestors,
        pos,
    };
    let matched = cx.matching_declarations(site);
    let mut major = presentlib_ir::GridlineStyle::default();
    let mut minor = presentlib_ir::GridlineStyle::default();
    for entry in matched {
        let name = entry.decl.name.as_str();
        let Some(val) = expand_vars(&entry.decl.value, cx.vars) else {
            continue;
        };
        let resolved = resolve_lengths(&val, env).unwrap_or(val);
        match name {
            "gridline-color" => major.color = Some(resolved.trim().to_string()),
            "gridline-width" => {
                if let Ok(pt) = presentlib_ir::units::parse_pt(&resolved) {
                    major.width_pt = Some(pt);
                }
            }
            "gridline-dash" => {
                if let Some(d) = presentlib_ir::GridlineDash::parse(&resolved) {
                    major.dash = Some(d);
                }
            }
            "minor-gridline-color" => minor.color = Some(resolved.trim().to_string()),
            "minor-gridline-width" => {
                if let Ok(pt) = presentlib_ir::units::parse_pt(&resolved) {
                    minor.width_pt = Some(pt);
                }
            }
            "minor-gridline-dash" => {
                if let Some(d) = presentlib_ir::GridlineDash::parse(&resolved) {
                    minor.dash = Some(d);
                }
            }
            _ => {}
        }
    }
    (major, minor)
}
