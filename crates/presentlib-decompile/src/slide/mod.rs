//! OOXML slide and `<p:spTree>` shape-tree parser.

mod audio;
mod connector;
mod frame;
mod freeform;
mod group;
mod model3d;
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
use crate::theme::{LayoutInheritance, PptxTheme, load_slide_inheritance};
use crate::transitions::parse_transition;
use crate::xml_util::XmlNode;

pub fn parse_slide(
    slide_index: usize,
    slide_path: &str,
    dimensions: (f32, f32),
    inherited_only: bool,
    ctx: &mut ParseContext<'_, '_>,
) -> Option<ParsedSlide> {
    let slide_xml = ctx.pkg.read_xml(slide_path).ok()??;
    let hidden = matches!(slide_xml.attr("show"), Some("0" | "false"));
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
            hidden,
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

    apply_slide_color_map(&slide_xml, &mut inheritance, ctx.theme);
    let background = slide_background(csld, &inheritance, ctx.theme);
    let sp_tree = csld.child("spTree");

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
    if let Some(sp_tree) = sp_tree {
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
        hidden,
        name,
        notes,
        rich_notes,
        background,
        transition,
        advance,
        audio,
        inherited_elements,
        elements,
        source_words: sp_tree.map(crate::verify::source_words).unwrap_or_default(),
    })
}

/// Apply a slide's color map to its shapes and inherited background.
fn apply_slide_color_map(slide: &XmlNode, inheritance: &mut LayoutInheritance, theme: &PptxTheme) {
    let Some(mapping) = crate::theme::clr_map_override_of(slide) else {
        return;
    };
    if let Some(bg) = &inheritance.background_xml {
        inheritance.background = crate::theme::resolve_background(bg, theme, Some(&mapping))
            .or(inheritance.background.take());
    }
    inheritance.clr_map_override = Some(mapping);
}

fn slide_background(
    content: &XmlNode,
    inheritance: &LayoutInheritance,
    theme: &PptxTheme,
) -> Option<Background> {
    let colors = inheritance.clr_map_override.as_ref();
    let explicit = content.child("bg").and_then(|bg| {
        if let Some(bg_pr) = bg.child("bgPr") {
            theme.resolve_fill(bg_pr, colors)
        } else {
            bg.child("bgRef")
                .and_then(|bg_ref| theme.resolve_color_with_map(bg_ref, colors))
                .map(Background::Solid)
        }
    });
    explicit.or_else(|| inheritance.background.clone())
}

/// Parse inherited visual objects separately from the authored slide's IDs, animation and layout.
fn parse_inherited_artwork(
    slide_index: usize,
    inheritance: &LayoutInheritance,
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
