use presentlib_ir::{ZoomKind, units::pt_to_emu};
use presentlib_layout::{LayoutNode, Rect, zoom_tiles};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    GROUP_CLOSE_XML, graphic_frame_with_properties, group_with_properties, object_properties,
};
use presentlib_pptx_core::parts::{add_rel, office_rel_type, section_guid};
use presentlib_xml::El;

const ZOOM_NAMESPACE: &str = "http://schemas.microsoft.com/office/powerpoint/2016/6/main";
/// Offset added to a 1-based slide number to form its `sldId` (PowerPoint slide ids start at 256).
const SLIDE_ID_OFFSET: usize = 255;
/// Smallest frame extent (pt) of a zoom picture, so it never collapses to zero EMU.
const MIN_EXTENT_PT: f32 = 0.01;
/// The slide number occupies the bits above the picture id in a zoom seed.
const SEED_SLIDE_SHIFT: u32 = 32;
/// The GUID's 16-bit group comes from the top of the seed, the 48-bit tail from the rest.
const GUID_TAIL_BITS: u32 = 48;
const GUID_TAIL_MASK: u64 = (1 << GUID_TAIL_BITS) - 1;

/// Element prefix, namespace suffix and object element name of one zoom flavour.
struct ZoomNames {
    prefix: &'static str,
    namespace: &'static str,
    object_name: &'static str,
}

impl ZoomNames {
    fn of(kind: ZoomKind) -> Self {
        let (prefix, namespace, object_name) = match kind {
            ZoomKind::Slide => ("pslz", "slidezoom", "sldZm"),
            ZoomKind::Section => ("psez", "sectionzoom", "sectionZm"),
            ZoomKind::Summary => ("psuz", "summaryzoom", "summaryZm"),
        };
        Self {
            prefix,
            namespace,
            object_name,
        }
    }

    fn namespace_uri(&self) -> String {
        format!(
            "http://schemas.microsoft.com/office/powerpoint/2016/{}",
            self.namespace
        )
    }
}

/// One zoom node being emitted.
struct ZoomObject<'a> {
    node: &'a LayoutNode,
    kind: ZoomKind,
    names: ZoomNames,
    id: u32,
    return_to_zoom: bool,
}

impl ZoomObject<'_> {
    fn is_summary(&self) -> bool {
        self.kind == ZoomKind::Summary
    }

    /// Opens the fallback group that wraps all tiles of a summary zoom.
    fn summary_group_open(&self) -> String {
        let [x, y, w, h] = emu_rect(self.node.rect);
        group_with_properties(
            object_properties(self.id, "Summary Zoom", &self.node.node),
            x,
            y,
            w,
            h,
        )
    }

    /// The native zoom object and the fallback picture for one target, or `None` when the
    /// target or its thumbnail cannot be resolved.
    fn tile(
        &self,
        em: &mut SlideEmitter<'_>,
        index: usize,
        target: &str,
        rect: Rect,
    ) -> Option<(El, String)> {
        let destination = resolve(em, self.kind, target)?;
        let image = thumbnail(em, destination.slide)?;
        let picture_id = if self.is_summary() {
            em.alloc_id()
        } else {
            self.id
        };
        let seed = zoom_seed(em.sctx.slide_num, picture_id);
        // PowerPoint applies the graphic frame's offset to native Zoom tiles.
        // Fallback pictures below still need the original slide coordinates.
        let local = Rect {
            x: rect.x - self.node.rect.x,
            y: rect.y - self.node.rect.y,
            ..rect
        };
        let props = zoom_properties(self.names.prefix, local, &image, self.return_to_zoom, seed);
        let object = El::new(format!(
            "{}:{}Obj",
            self.names.prefix, self.names.object_name
        ))
        .child(props);
        let object = match destination.section {
            Some(section) => object.attr("sectionId", section_guid(section + 1)),
            None => object.attr("sldId", SLIDE_ID_OFFSET + destination.slide),
        };
        let name = if self.is_summary() {
            format!("Zoom {}", index + 1)
        } else {
            "Zoom".to_string()
        };
        let picture = LinkedPicture {
            node: self.node,
            rect,
            id: picture_id,
            name: &name,
            image: &image,
            slide: destination.slide,
        };
        Some((object, linked_picture(em, &picture).to_xml()))
    }

    /// `<p:graphicFrame>` holding the native zoom element.
    fn frame(&self, native: El) -> String {
        graphic_frame_with_properties(
            object_properties(self.id, "Zoom", &self.node.node),
            self.node.rect,
            Some(El::new("a:graphicFrameLocks").attr("noChangeAspect", 1)),
            El::new("a:graphicData")
                .attr("uri", self.names.namespace_uri())
                .child(native),
        )
    }

    /// `<mc:AlternateContent>` choosing the native zoom, with pictures as fallback.
    fn alternate_content(&self, native: El, fallback: String) -> String {
        let prefix = self.names.prefix;
        El::new("mc:AlternateContent")
            .attr(
                "xmlns:mc",
                "http://schemas.openxmlformats.org/markup-compatibility/2006",
            )
            .attr("xmlns:p166", ZOOM_NAMESPACE)
            .attr(format!("xmlns:{prefix}"), self.names.namespace_uri())
            .child(
                El::new("mc:Choice")
                    .attr("Requires", prefix)
                    .raw(self.frame(native)),
            )
            .child(El::new("mc:Fallback").raw(fallback))
            .to_xml()
    }
}

pub(super) fn emit_zoom(
    em: &mut SlideEmitter<'_>,
    node: &LayoutNode,
    kind: ZoomKind,
    targets: &[String],
    return_to_zoom: bool,
) {
    let zoom = ZoomObject {
        node,
        kind,
        names: ZoomNames::of(kind),
        id: em.alloc_id(),
        return_to_zoom,
    };
    let mut native = El::new(format!("{}:{}", zoom.names.prefix, zoom.names.object_name));
    let mut fallback = String::new();
    if zoom.is_summary() {
        fallback.push_str(&zoom.summary_group_open());
    }
    for (index, (target, rect)) in targets
        .iter()
        .zip(zoom_tiles(node.rect, targets.len()))
        .enumerate()
    {
        if let Some((object, picture)) = zoom.tile(em, index, target, rect) {
            native = native.child(object);
            fallback.push_str(&picture);
        }
    }
    if zoom.is_summary() {
        native = native.child(El::new("psuz:fixedLayout"));
        fallback.push_str(GROUP_CLOSE_XML);
    }
    em.out.push_str(&zoom.alternate_content(native, fallback));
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

fn zoom_seed(slide_num: usize, picture_id: u32) -> u64 {
    (slide_num as u64) << SEED_SLIDE_SHIFT | u64::from(picture_id)
}

fn zoom_guid(seed: u64) -> String {
    let hi = seed >> GUID_TAIL_BITS;
    let lo = seed & GUID_TAIL_MASK;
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

/// A picture of a slide thumbnail that jumps to that slide when clicked.
struct LinkedPicture<'a> {
    node: &'a LayoutNode,
    rect: Rect,
    id: u32,
    name: &'a str,
    /// Relationship id of the thumbnail image.
    image: &'a str,
    /// 1-based number of the slide the picture links to.
    slide: usize,
}

fn linked_picture(em: &mut SlideEmitter<'_>, picture: &LinkedPicture<'_>) -> El {
    let link = add_rel(
        &mut em.rels,
        office_rel_type("slide"),
        format!("../slides/slide{}.xml", picture.slide),
        false,
    );
    El::new("p:pic")
        .child(
            El::new("p:nvPicPr")
                .child(
                    object_properties(picture.id, picture.name, &picture.node.node).child(
                        El::new("a:hlinkClick")
                            .attr("r:id", link)
                            .attr("action", "ppaction://hlinksldjump"),
                    ),
                )
                .child(El::new("p:cNvPicPr").child(El::new("a:picLocks").attr("noChangeAspect", 1)))
                .child(El::new("p:nvPr")),
        )
        .child(picture_fill("p:blipFill", picture.image))
        .child(picture_shape("p:spPr", picture.rect))
}

fn emu_rect(rect: Rect) -> [i64; 4] {
    [
        pt_to_emu(rect.x),
        pt_to_emu(rect.y),
        pt_to_emu(rect.width.max(MIN_EXTENT_PT)),
        pt_to_emu(rect.height.max(MIN_EXTENT_PT)),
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
