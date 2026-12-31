//! Slide and slide-layout XML assembly.

use std::collections::HashMap;

use presentlib_ir::audio::AudioUse;
use presentlib_ir::{AssetSource, NoteBlock, RichSpan, Theme};
use presentlib_layout::{LayoutNode, LayoutSlide};

use presentlib_pptx_core::drawingml::{background_xml_for_rect, embed_background_fill};
use presentlib_pptx_core::parts::{
    PackageParts, SlideCtx, SlideRel, add_rel, office_rel_type, relationships_xml,
};
use presentlib_pptx_core::{AnimatedShape, EmitterInputs, MediaTiming, SlideEmitter};
use presentlib_pptx_shapes::{
    build_notes_tx_body, emit_background_audio, emit_node, emit_root_background_layers,
    reserve_shape_ids,
};
use presentlib_xml::El;

use crate::animations;
use crate::ooxml;

/// A rendered part together with its relationships part.
pub(crate) struct RenderedPart {
    pub xml: String,
    pub rels_xml: String,
}

pub(crate) struct RenderedSlide {
    pub part: RenderedPart,
    pub notes: Option<RenderedPart>,
}

/// Result of emitting a slide's shape tree.
struct EmittedTree {
    sp_tree: String,
    rels: Vec<SlideRel>,
    animated: Vec<AnimatedShape>,
    media_timing: Vec<MediaTiming>,
    music: Option<animations::audio::MusicTiming>,
    object_ids: HashMap<*const LayoutNode, u32>,
    companion_ids: HashMap<u32, Vec<u32>>,
}

/// Emit every child and hand back the accumulated shape tree and relationships.
fn emit_tree(
    mut em: SlideEmitter<'_>,
    root: &LayoutNode,
    slide: Option<&LayoutSlide>,
) -> EmittedTree {
    reserve_shape_ids(&mut em, &root.children);
    emit_root_background_layers(&mut em, root);
    for child in LayoutNode::paint_order(&root.children) {
        emit_node(&mut em, child);
    }
    let music = slide.and_then(|slide| {
        let audio = &slide.root.style.slide_audio;
        let source = audio.background.as_deref()?;
        let slides = audio
            .range
            .count(em.sctx.slide_count.checked_sub(slide.index)?)?;
        let shape = emit_background_audio(&mut em, source, slide.width_pt, slide.height_pt)?;
        Some(animations::audio::MusicTiming {
            shape,
            slides,
            loop_playback: audio.loop_playback,
        })
    });
    EmittedTree {
        sp_tree: em.out,
        rels: em.rels,
        animated: em.animated,
        media_timing: em.media_timing,
        music,
        object_ids: em.object_ids,
        companion_ids: em.companion_ids,
    }
}

fn first_rel(rel_name: &str, target: String) -> SlideRel {
    SlideRel {
        rid: "rId1".to_string(),
        rel_type: office_rel_type(rel_name),
        target,
        external: false,
    }
}

/// Everything needed to render one custom slide layout, except the shared package parts.
pub(crate) struct LayoutRenderInputs<'a> {
    pub name: &'a str,
    pub layout_type: Option<&'a str>,
    pub root: &'a LayoutNode,
    pub slide_count: usize,
    pub theme: &'a Theme,
    pub assets: AssetSource<'a>,
    pub slide_targets: &'a HashMap<String, usize>,
    pub custom_show_targets: &'a HashMap<String, usize>,
}

/// Render a custom slide layout (`slideLayout2..N`); layout 1 is the built-in blank layout.
pub(crate) fn render_layout(
    inputs: LayoutRenderInputs<'_>,
    parts: &mut PackageParts,
) -> RenderedPart {
    let sctx = SlideCtx {
        slide_num: 1,
        display_slide_num: 1,
        slide_count: inputs.slide_count.max(1),
    };
    let master = first_rel(
        "slideMaster",
        "../slideMasters/slideMaster1.xml".to_string(),
    );
    let mut tree = emit_tree(
        SlideEmitter::new(
            EmitterInputs {
                sctx,
                theme: inputs.theme,
                assets: inputs.assets,
                slide_targets: inputs.slide_targets,
                custom_show_targets: inputs.custom_show_targets,
            },
            parts,
            master,
        ),
        inputs.root,
        None,
    );
    let bg_xml = render_background(inputs.root, inputs.assets, parts, &mut tree.rels);

    RenderedPart {
        xml: crate::layout_placeholders::hoist(&ooxml::custom_slide_layout_xml(
            inputs.name,
            inputs.layout_type.unwrap_or("cust"),
            &bg_xml,
            &tree.sp_tree,
        )),
        rels_xml: relationships_xml(&tree.rels),
    }
}

pub(crate) struct SlideRenderInputs<'a> {
    pub slide: &'a LayoutSlide,
    pub slide_count: usize,
    pub layout_rel_target: &'a str,
    pub theme: &'a Theme,
    pub assets: AssetSource<'a>,
    pub slide_targets: &'a HashMap<String, usize>,
    pub custom_show_targets: &'a HashMap<String, usize>,
}

pub(crate) fn render_slide(
    inputs: SlideRenderInputs<'_>,
    parts: &mut PackageParts,
) -> RenderedSlide {
    let slide = inputs.slide;
    let slide_num = slide.index + 1;
    let sctx = SlideCtx {
        slide_num,
        display_slide_num: slide.slide_number,
        slide_count: inputs.slide_count,
    };
    let layout_rel = first_rel("slideLayout", inputs.layout_rel_target.to_string());
    let mut tree = emit_tree(
        SlideEmitter::new(
            EmitterInputs {
                sctx,
                theme: inputs.theme,
                assets: inputs.assets,
                slide_targets: inputs.slide_targets,
                custom_show_targets: inputs.custom_show_targets,
            },
            parts,
            layout_rel,
        ),
        &slide.root,
        Some(slide),
    );

    let note_blocks: Option<Vec<NoteBlock>> = slide.rich_notes.clone().or_else(|| {
        slide.notes.as_ref().map(|n| {
            n.lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| {
                    NoteBlock::Paragraph(vec![RichSpan {
                        text: l.to_string(),
                        ..Default::default()
                    }])
                })
                .collect()
        })
    });

    let rendered_notes = note_blocks.filter(|b| !b.is_empty()).map(|blocks| {
        add_rel(
            &mut tree.rels,
            office_rel_type("notesSlide"),
            format!("../notesSlides/notesSlide{slide_num}.xml"),
            false,
        );
        let mut notes_rels = vec![first_rel(
            "slide",
            format!("../slides/slide{slide_num}.xml"),
        )];
        let tx_body = build_notes_tx_body(&blocks, inputs.theme, &mut notes_rels);
        RenderedPart {
            xml: ooxml::notes_slide_xml(&tx_body),
            rels_xml: relationships_xml(&notes_rels),
        }
    });

    let bg_xml = render_background(&slide.root, inputs.assets, parts, &mut tree.rels);

    let transition_source = slide.root.style.slide_audio.transition.as_deref();
    let mut sounds = HashMap::new();
    for source in transition_source.into_iter().chain(
        slide
            .animations
            .effects()
            .filter_map(|effect| effect.authored.sound.as_deref()),
    ) {
        sounds.entry(source).or_insert_with(|| {
            let target = parts.embed_sound(inputs.assets, source, AudioUse::Cue)?;
            Some(add_rel(
                &mut tree.rels,
                office_rel_type("audio"),
                target,
                false,
            ))
        });
    }
    let sound = |source| sounds.get(source).and_then(Option::as_deref);
    let transition_sound = transition_source.and_then(|source| {
        sound(source).map(|rid| {
            El::new("p:sndAc").child(
                El::new("p:stSnd").child(animations::audio::sound_target("p:snd", source, rid)),
            )
        })
    });
    let xml = ooxml::slide_document_xml(
        slide.name.as_deref(),
        slide.hidden,
        &bg_xml,
        &tree.sp_tree,
        &crate::transition::transition_xml(slide.transition, slide.advance, transition_sound),
        &slide_timing(slide, &tree, &sounds),
        match slide
            .root
            .node
            .attrs
            .get("show-master-artwork")
            .map(String::as_str)
        {
            Some("true") => Some(true),
            Some("false") => Some(false),
            _ => None,
        },
    );

    RenderedSlide {
        part: RenderedPart {
            xml,
            rels_xml: relationships_xml(&tree.rels),
        },
        notes: rendered_notes,
    }
}

fn slide_timing(
    slide: &LayoutSlide,
    tree: &EmittedTree,
    sounds: &HashMap<&str, Option<String>>,
) -> String {
    if slide.animations.legacy_only || slide.animations.is_empty() {
        return animations::timing_xml(
            &tree.animated,
            &tree.companion_ids,
            &tree.media_timing,
            tree.music,
        );
    }
    let shapes = presentlib_layout::animation::target_nodes(&slide.root)
        .into_iter()
        .filter_map(|(key, node)| {
            tree.object_ids
                .get(&(node as *const LayoutNode))
                .map(|&id| (key, id))
        })
        .collect();
    animations::timeline::timing(
        slide,
        &shapes,
        &tree.companion_ids,
        &tree.media_timing,
        tree.music,
        sounds,
    )
}

fn render_background(
    root: &LayoutNode,
    assets: AssetSource<'_>,
    parts: &mut PackageParts,
    rels: &mut Vec<SlideRel>,
) -> String {
    let layered = root
        .style
        .background_image
        .as_ref()
        .is_some_and(|b| b.overlay.is_some());
    if layered {
        // The shape tree already paints every layer. Leaving p:bg out also preserves
        // the master's background underneath a transparent painted slide.
        return String::new();
    }
    if let Some(fill) = embed_background_fill(root, 1.0, assets, parts, rels) {
        let bg_pr = El::new("p:bgPr").raw(fill).child(El::new("a:effectLst"));
        format!("    {}\n", El::new("p:bg").child(bg_pr))
    } else {
        background_xml_for_rect(&root.style, Some(root.rect))
    }
}
