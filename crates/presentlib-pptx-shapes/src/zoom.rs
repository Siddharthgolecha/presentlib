use presentlib_ir::{ZoomKind, units::pt_to_emu};
use presentlib_layout::{LayoutNode, Rect, zoom_tiles};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    GROUP_CLOSE_XML, graphic_frame_with_properties, group_with_properties, object_properties,
};
use presentlib_pptx_core::parts::{add_rel, office_rel_type};
use presentlib_xml::El;

const ZOOM_NAMESPACE: &str = "http://schemas.microsoft.com/office/powerpoint/2016/6/main";

pub(super) fn emit_zoom(
    em: &mut SlideEmitter<'_>,
    node: &LayoutNode,
    kind: ZoomKind,
    targets: &[String],
    return_to_zoom: bool,
) {
    let id = em.alloc_id();
    let (prefix, ns, object_name) = match kind {
        ZoomKind::Slide => ("pslz", "slidezoom", "sldZm"),
        ZoomKind::Section => ("psez", "sectionzoom", "sectionZm"),
        ZoomKind::Summary => ("psuz", "summaryzoom", "summaryZm"),
    };
    let mut native = El::new(format!("{prefix}:{object_name}"));
    let mut fallback = String::new();
    if kind == ZoomKind::Summary {
        let [x, y, w, h] = emu_rect(node.rect);
        fallback.push_str(&group_with_properties(
            object_properties(id, "Summary Zoom", &node.node),
            x,
            y,
            w,
            h,
        ));
    }
    for (i, (target, rect)) in targets
        .iter()
        .zip(zoom_tiles(node.rect, targets.len()))
        .enumerate()
    {
        let Some(destination) = resolve(em, kind, target) else {
            continue;
        };
        let Some(image) = thumbnail(em, destination.slide) else {
            continue;
        };
        let picture_id = if kind == ZoomKind::Summary {
            em.alloc_id()
        } else {
            id
        };
        let seed = zoom_seed(em.sctx.slide_num, picture_id);
        let props = zoom_properties(prefix, rect, &image, return_to_zoom, seed);
        let mut object = El::new(format!("{prefix}:{object_name}Obj")).child(props);
        if let Some(section) = destination.section {
            object = object.attr("sectionId", section_guid(section + 1));
        } else {
            object = object.attr("sldId", 255 + destination.slide);
        }
        native = native.child(object);
        let name = if kind == ZoomKind::Summary {
            format!("Zoom {}", i + 1)
        } else {
            "Zoom".to_string()
        };
        fallback.push_str(
            &linked_picture(em, node, rect, picture_id, &name, &image, destination.slide).to_xml(),
        );
    }
    if kind == ZoomKind::Summary {
        native = native.child(El::new("psuz:fixedLayout"));
        fallback.push_str(GROUP_CLOSE_XML);
    }
    let zoom_namespace = format!("http://schemas.microsoft.com/office/powerpoint/2016/{ns}");
    let frame = graphic_frame_with_properties(
        object_properties(id, "Zoom", &node.node),
        node.rect,
        Some(El::new("a:graphicFrameLocks").attr("noChangeAspect", 1)),
        El::new("a:graphicData")
            .attr("uri", &zoom_namespace)
            .child(native),
    );
    em.out.push_str(
        &El::new("mc:AlternateContent")
            .attr(
                "xmlns:mc",
                "http://schemas.openxmlformats.org/markup-compatibility/2006",
            )
            .attr("xmlns:p166", ZOOM_NAMESPACE)
            .attr(
                format!("xmlns:{prefix}"),
                format!("http://schemas.microsoft.com/office/powerpoint/2016/{ns}"),
            )
            .child(El::new("mc:Choice").attr("Requires", prefix).raw(frame))
            .child(El::new("mc:Fallback").raw(fallback))
            .to_xml(),
    );
}

struct Destination {
    slide: usize,
    section: Option<usize>,
}

fn resolve(em: &SlideEmitter<'_>, kind: ZoomKind, target: &str) -> Option<Destination> {
    let target = target.trim();
    if kind == ZoomKind::Slide {
        let key = target.trim_start_matches('#').to_ascii_lowercase();
        let slide = *em.slide_targets.get(&key)?;
        return Some(Destination {
            slide,
            section: None,
        });
    }
    let name = normalize_section_name(target);
    let section = em
        .parts
        .zoom_sections
        .iter()
        .position(|s| s.name.trim().eq_ignore_ascii_case(name))?;
    Some(Destination {
        slide: em.parts.zoom_sections[section].start_slide + 1,
        section: Some(section),
    })
}

fn normalize_section_name(target: &str) -> &str {
    target.strip_prefix("section:").unwrap_or(target).trim()
}

fn section_guid(seed: usize) -> String {
    format!("{{{seed:08X}-0000-4000-8000-{seed:012X}}}")
}

fn zoom_seed(slide_num: usize, picture_id: u32) -> u64 {
    (slide_num as u64) << 32 | u64::from(picture_id)
}

fn zoom_guid(seed: u64) -> String {
    let hi = seed >> 48;
    let lo = seed & 0xFFFF_FFFF_FFFF;
    format!("{{5A4F0001-{hi:04X}-4000-8000-{lo:012X}}}")
}

fn thumbnail(em: &mut SlideEmitter<'_>, target: usize) -> Option<String> {
    let bytes = em.parts.zoom_previews.get(target.checked_sub(1)?)?;
    if bytes.is_empty() {
        return None;
    }
    let bytes = bytes.clone();
    let media = em.parts.embed_media_bytes("png", bytes);
    Some(add_rel(
        &mut em.rels,
        office_rel_type("image"),
        media,
        false,
    ))
}

fn zoom_properties(prefix: &str, rect: Rect, rid: &str, return_to_zoom: bool, seed: u64) -> El {
    El::new(format!("{prefix}:zmPr"))
        .attr("id", zoom_guid(seed))
        .attr("returnToParent", u8::from(return_to_zoom))
        .child(picture_fill("p166:blipFill", rid))
        .child(picture_shape("p166:spPr", rect))
}

fn linked_picture(
    em: &mut SlideEmitter<'_>,
    node: &LayoutNode,
    rect: Rect,
    id: u32,
    name: &str,
    image: &str,
    slide: usize,
) -> El {
    let link = add_rel(
        &mut em.rels,
        office_rel_type("slide"),
        format!("../slides/slide{slide}.xml"),
        false,
    );
    El::new("p:pic")
        .child(
            El::new("p:nvPicPr")
                .child(
                    object_properties(id, name, &node.node).child(
                        El::new("a:hlinkClick")
                            .attr("r:id", link)
                            .attr("action", "ppaction://hlinksldjump"),
                    ),
                )
                .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
                .child(El::new("p:nvPr")),
        )
        .child(picture_fill("p:blipFill", image))
        .child(picture_shape("p:spPr", rect))
}

fn emu_rect(rect: Rect) -> [i64; 4] {
    [
        pt_to_emu(rect.x),
        pt_to_emu(rect.y),
        pt_to_emu(rect.width.max(0.01)),
        pt_to_emu(rect.height.max(0.01)),
    ]
}

fn picture_fill(name: &'static str, rid: &str) -> El {
    El::new(name)
        .child(El::new("a:blip").attr("r:embed", rid))
        .child(El::new("a:stretch").child(El::new("a:fillRect")))
}

fn picture_shape(name: &'static str, rect: Rect) -> El {
    let [x, y, w, h] = emu_rect(rect);
    El::new(name)
        .child(
            El::new("a:xfrm")
                .child(El::new("a:off").attr("x", x).attr("y", y))
                .child(El::new("a:ext").attr("cx", w).attr("cy", h)),
        )
        .child(
            El::new("a:prstGeom")
                .attr("prst", "rect")
                .child(El::new("a:avLst")),
        )
}
