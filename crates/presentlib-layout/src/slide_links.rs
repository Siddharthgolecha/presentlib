use std::collections::HashMap;

use presentlib_style::Display;
use serde::Serialize;

use crate::{LayoutNode, LayoutSlide, Rect};

/// A linked slide object with a zero-based destination and slide-relative bounds.
#[derive(Debug, Clone, Serialize)]
pub struct SlideLink {
    pub target: usize,
    pub bounds: Rect,
}

/// Resolve visible block-level slide links for use in a presentation viewer.
pub fn slide_links(slides: &[LayoutSlide]) -> impl Iterator<Item = Vec<SlideLink>> + '_ {
    let targets = build_slide_targets(slides);
    slides.iter().map(move |slide| {
        let mut links = Vec::new();
        collect_links(
            &slide.root,
            (slide.width_pt, slide.height_pt),
            &targets,
            None,
            &mut links,
        );
        links
    })
}

fn collect_links(
    node: &LayoutNode,
    size: (f32, f32),
    targets: &HashMap<String, usize>,
    inherited_target: Option<usize>,
    links: &mut Vec<SlideLink>,
) {
    if node.node.hidden || node.style.display == Display::None || node.style.opacity <= 0.0 {
        return;
    }
    let target = match node.node.href.as_deref() {
        Some(href) => resolve_slide_target(href, targets).map(|slide| slide - 1),
        None => inherited_target,
    };
    let rect = node.rect;
    // A block anchor can have zero height around absolutely positioned artwork.
    if let Some(target) = target
        && node.node.tag != "a"
        && rect.width > 0.0
        && rect.height > 0.0
    {
        links.push(SlideLink {
            target,
            bounds: Rect {
                x: rect.x / size.0,
                y: rect.y / size.1,
                width: rect.width / size.0,
                height: rect.height / size.1,
            },
        });
    }
    for child in &node.children {
        collect_links(child, size, targets, target, links);
    }
}

/// Build a lookup from `#slide-N`, `#N`, and normalized slide names to 1-based slide numbers.
pub fn build_slide_targets(slides: &[LayoutSlide]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (idx, slide) in slides.iter().enumerate() {
        let num = idx + 1;
        map.entry(format!("slide-{num}")).or_insert(num);
        map.entry(format!("slide{num}")).or_insert(num);
        map.entry(num.to_string()).or_insert(num);
        if let Some(name) = &slide.name {
            let trimmed = name.trim().to_ascii_lowercase();
            if !trimmed.is_empty() {
                map.entry(trimmed.clone()).or_insert(num);
                let slug = trimmed.replace(' ', "-");
                map.entry(slug).or_insert(num);
            }
        }
    }
    map
}

/// Resolve an `#...` anchor href against `targets`, returning the 1-based target slide number.
pub fn resolve_slide_target(href: &str, targets: &HashMap<String, usize>) -> Option<usize> {
    let key = href.trim().strip_prefix('#')?.trim().to_ascii_lowercase();
    if key.is_empty() {
        return None;
    }
    targets
        .get(&key)
        .copied()
        .or_else(|| targets.get(&key.replace(' ', "-")).copied())
}
