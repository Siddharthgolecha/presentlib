//! OOXML slide and `<p:spTree>` shape-tree parser.

mod audio;
mod connector;
mod frame;
mod group;
mod notes;
mod pic;
mod scope;
mod sp;
mod style;
mod transform;
mod tree;
mod types;
pub(crate) mod zoom;

pub use scope::ParseContext;
pub use types::{ElementPayload, ElementStyle, ParsedConnector, ParsedElement, ParsedSlide};

use presentlib_style::Background;

use self::notes::extract_notes;
use self::scope::SlideScope;
use self::transform::GroupTransform;
use self::tree::parse_sp_tree_children;
use crate::animations::parse_animations;
use crate::theme::load_slide_inheritance;
use crate::transitions::parse_transition;

pub fn parse_slide(
    slide_index: usize,
    slide_path: &str,
    dimensions: (f32, f32),
    inherited_only: bool,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedSlide> {
    let slide_xml = ctx.pkg.read_xml(slide_path).ok()??;
    let rels = ctx.pkg.read_rels_for(slide_path);
    let show_master_artwork = !matches!(slide_xml.attr("showMasterSp"), Some("0" | "false"));
    let mut inheritance =
        load_slide_inheritance(ctx.pkg, slide_path, &rels, ctx.theme, show_master_artwork);
    let has_inherited_artwork = !inheritance.artwork.is_empty();
    let inherited_elements = parse_inherited_artwork(slide_index, &inheritance, ctx);
    if inherited_only {
        return Some(ParsedSlide {
            source_layout: inheritance.layout_path,
            show_master_artwork,
            has_inherited_artwork,
            index: slide_index,
            name: None,
            notes: None,
            rich_notes: None,
            background: inheritance.background,
            transition: None,
            advance: Default::default(),
            audio: Default::default(),
            inherited_elements,
            elements: Vec::new(),
            source_words: Vec::new(),
        });
    }

    let csld = slide_xml.child("cSld")?;
    let name = csld
        .attr("name")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);

    // The slide's own colour map, when it replaces its layout's, applies to its shapes.
    if let Some(mapping) = crate::theme::clr_map_override_of(&slide_xml) {
        inheritance.clr_map_override = Some(mapping);
        if let Some(bg) = &inheritance.background_xml {
            inheritance.background = crate::theme::resolve_background(
                bg,
                ctx.theme,
                inheritance.clr_map_override.as_ref(),
            )
            .or(inheritance.background.take());
        }
    }
    // Slide background: explicit slide bg -> layout/master inherited bg
    let mut background = inheritance.background.clone();
    if let Some(bg) = csld.child("bg") {
        if let Some(bg_pr) = bg.child("bgPr") {
            if let Some(fill) = ctx
                .theme
                .resolve_fill(bg_pr, inheritance.clr_map_override.as_ref())
            {
                background = Some(fill);
            }
        } else if let Some(bg_ref) = bg.child("bgRef")
            && let Some(c) = ctx
                .theme
                .resolve_color_with_map(bg_ref, inheritance.clr_map_override.as_ref())
        {
            background = Some(Background::Solid(c));
        }
    }

    let (transition, advance, transition_sound) = parse_transition(&slide_xml);
    if transition.is_some() {
        ctx.stats.transitions += 1;
    }
    let mut animations = parse_animations(&slide_xml);
    let mut timeline = crate::animations::parse_timeline(&slide_xml, dimensions);
    animations.retain(|id, _| !timeline.effects.contains_key(id));
    let media = std::mem::take(&mut timeline.media);

    // Speaker notes
    let (notes, rich_notes) = extract_notes(ctx.pkg, slide_path, &rels, ctx.theme);

    let mut audio = presentlib_ir::audio::SlideAudio::default();
    let mut elements = Vec::new();
    if let Some(sp_tree) = csld.child("spTree") {
        let mut connection_nodes = Vec::new();
        sp_tree.find_all_descendants("stCxn", &mut connection_nodes);
        sp_tree.find_all_descendants("endCxn", &mut connection_nodes);
        let connector_targets = connection_nodes
            .iter()
            .filter_map(|node| node.attr("id")?.parse::<u32>().ok())
            .collect();
        let scope = SlideScope {
            slide_index,
            slide_path,
            rels: &rels,
            inheritance: &inheritance,
            animations: &animations,
            media: &media,
            connector_targets: &connector_targets,
        };
        parse_sp_tree_children(
            sp_tree,
            &scope,
            GroupTransform::identity(),
            ctx,
            &mut elements,
        );
        audio::resolve_cues(&scope, ctx, transition_sound, &mut timeline, &mut audio);
        audio::recover_background(&slide_xml, &mut elements, &mut timeline, &mut audio);
    }

    connector::resolve_attachments(&mut elements);
    crate::animations::attach_timeline(&mut elements, timeline, ctx.stats);

    Some(ParsedSlide {
        source_layout: inheritance.layout_path,
        show_master_artwork,
        has_inherited_artwork,
        index: slide_index,
        name,
        notes,
        rich_notes,
        background,
        transition,
        advance,
        audio,
        inherited_elements,
        elements,
        source_words: slide_xml
            .child("cSld")
            .and_then(|c| c.child("spTree"))
            .map(crate::verify::source_words)
            .unwrap_or_default(),
    })
}

/// Parse inherited visual objects separately from the authored slide's IDs, animation and layout.
fn parse_inherited_artwork(
    slide_index: usize,
    inheritance: &crate::theme::LayoutInheritance,
    ctx: &mut ParseContext<'_, '_>,
) -> Vec<ParsedElement> {
    let mut output = Vec::new();
    for (part, tree) in &inheritance.artwork {
        let rels = ctx.pkg.read_rels_for(part);
        let scope = SlideScope {
            slide_index,
            slide_path: part,
            rels: &rels,
            inheritance,
            animations: &Default::default(),
            media: &Default::default(),
            connector_targets: &Default::default(),
        };
        let mut elements = Vec::new();
        parse_sp_tree_children(tree, &scope, GroupTransform::identity(), ctx, &mut elements);
        for shape in tree.children_elements() {
            let name = shape
                .find_descendant("cNvPr")
                .and_then(|nv| nv.attr("name"));
            let emitted =
                name.is_some_and(|name| elements.iter().any(|el| el.name.as_deref() == Some(name)));
            let action = if emitted {
                "flattened into slide artwork"
            } else {
                "could not recover shape"
            };
            scope.warn(
                ctx,
                name.map(str::to_owned),
                "inherited artwork",
                format!("{action} from {part}"),
            );
        }
        output.extend(elements);
    }
    output
}
