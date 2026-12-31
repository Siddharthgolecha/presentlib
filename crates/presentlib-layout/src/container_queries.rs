use presentlib_ir::{ContainerQuery, Deck, Diagnostic, DiagnosticLevel};
use presentlib_style::{ContainerSizes, style_deck_with_container_sizes};

use crate::{
    LayoutDeck, LayoutNode, LayoutOptions, diagram::DiagramProvider,
    layout_deck_with_diagram_provider,
};

const MAX_PASSES: usize = 4;

/// Style and lay out an authored deck, resolving supported container queries against layout.
pub fn resolve_deck_layout(deck: &Deck, options: LayoutOptions<'_>) -> LayoutDeck {
    resolve_deck_layout_with(deck, options, None)
}

/// Resolve authored styles and layout with an optional external diagram provider.
pub fn resolve_deck_layout_with(
    deck: &Deck,
    options: LayoutOptions<'_>,
    diagram_provider: Option<&dyn DiagramProvider>,
) -> LayoutDeck {
    resolve_deck_layout_observed(deck, options, diagram_provider, |_| {})
}

/// Resolve layout, reporting when each styling (`true`) or layout (`false`) phase completes.
pub fn resolve_deck_layout_observed(
    deck: &Deck,
    mut options: LayoutOptions<'_>,
    diagram_provider: Option<&dyn DiagramProvider>,
    mut phase_complete: impl FnMut(bool),
) -> LayoutDeck {
    let queries: Vec<_> = deck
        .stylesheets
        .iter()
        .flat_map(|sheet| &sheet.sources)
        .flat_map(|source| &source.container_queries)
        .collect();
    let mut sizes = ContainerSizes::new();
    let mut history = Vec::new();
    for pass in 1..=MAX_PASSES {
        let styled = style_deck_with_container_sizes(deck, &sizes);
        phase_complete(true);
        let mut layout = layout_deck_with_diagram_provider(
            &styled,
            LayoutOptions {
                base_dir: options.base_dir,
                font_system: options.font_system.as_deref_mut(),
                assets: options.assets,
                font_resolver: options.font_resolver,
                image_density: options.image_density,
            },
            diagram_provider,
        );
        phase_complete(false);
        if queries.is_empty() {
            return layout;
        }
        let mut measured = ContainerSizes::new();
        let mut changes = false;
        for root in layout
            .slides
            .iter()
            .map(|slide| &slide.root)
            .chain(layout.layouts.iter().map(|template| &template.root))
        {
            collect_sizes(root, &queries, &mut measured, &mut changes);
        }
        if !changes {
            return layout;
        }
        if pass == MAX_PASSES || history.contains(&measured) {
            layout.diagnostics.push(Diagnostic {
                level: DiagnosticLevel::Warning,
                slide: None,
                node_id: None,
                span: None,
                message: format!("@container layout did not stabilize after {pass} passes; kept the last complete render"),
            });
            return layout;
        }
        history.push(std::mem::replace(&mut sizes, measured));
    }
    unreachable!()
}

fn collect_sizes(
    node: &LayoutNode,
    queries: &[&ContainerQuery],
    sizes: &mut ContainerSizes,
    changed: &mut bool,
) {
    let style = &node.style;
    if let (Some(key), Some(measured)) = (
        &style.container_query_key,
        style.container_measured_inline_size,
    ) {
        let height = style.container_measured_block_size;
        sizes.insert(key.clone(), (measured, height));
        *changed |= queries.iter().any(|query| {
            query
                .name
                .as_ref()
                .is_none_or(|name| style.container_names.contains(name))
                && query.matches_sizes(Some(measured), height)
                    != query.matches_sizes(
                        style.container_query_inline_size,
                        style.container_query_block_size,
                    )
        });
    }
    for child in &node.children {
        collect_sizes(child, queries, sizes, changed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::Color;

    #[test]
    fn height_queries_skip_inline_size_only_ancestors() {
        let source = r#"<deck><style>
          .outer { container-type: size; container-name: frame; height: 200pt; padding: 10pt; }
          .inner { container-type: inline-size; container-name: frame only-inline; height: 80pt; }
          @container frame (min-block-size: 180pt) and (max-height: 180pt) { #badge { color: #ff0000; } }
          @container only-inline (height: 80pt) { #badge { color: #00ff00; } }
          @container (height: 80pt) { #badge { color: #0000ff; } }
        </style><slide><column class="outer"><column class="inner"><p id="badge">Height</p></column>
        </column></slide></deck>"#;
        let deck = presentlib_parse::parse_deck_str(source, None).unwrap();
        let layout = resolve_deck_layout(&deck, LayoutOptions::default());
        let outer = &layout.slides[0].root.children[0];
        let inner = &outer.children[0];
        assert_eq!(outer.style.container_measured_block_size, Some(180.0));
        assert_eq!(inner.style.container_measured_block_size, None);
        assert_eq!(
            inner.children[0].style.color,
            Color::from_hex("#ff0000").unwrap()
        );
    }

    #[test]
    fn evaluates_grid_stretch_and_percentage_content_widths() {
        let source = r#"<deck><style>
          .grid { display: grid; width: 320pt; grid-template-columns: 1fr; }
          .frame { container-name: frame; container-type: inline-size; }
          .fluid { width: 50%; container-type: inline-size; padding: 10pt; }
          @container frame (min-width: 240pt) { #badge { color: #ff0000; } }
          @container (min-width: 140pt) { #fluid-badge { color: #0000ff; } }
          @container (min-width: 141pt) { #fluid-badge { color: #00ff00; } }
        </style><slide><column class="grid"><column class="frame"><p id="badge">Grid</p></column>
          <column class="fluid"><p id="fluid-badge">Percentage</p></column>
        </column></slide></deck>"#;
        let deck = presentlib_parse::parse_deck_str(source, None).unwrap();
        let layout = resolve_deck_layout(&deck, LayoutOptions::default());
        let grid = &layout.slides[0].root.children[0];
        let frame = &grid.children[0];
        let fluid = &grid.children[1];
        assert_eq!(frame.style.container_measured_inline_size, Some(320.0));
        assert_eq!(fluid.style.container_measured_inline_size, Some(140.0));
        assert_eq!(
            frame.children[0].style.color,
            Color::from_hex("#ff0000").unwrap()
        );
        assert_eq!(
            fluid.children[0].style.color,
            Color::from_hex("#0000ff").unwrap()
        );
        assert!(
            !layout
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("did not stabilize"))
        );
    }
}
