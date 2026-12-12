//! View of the layout tree used by Studio's object inspector.

use std::path::{Path, PathBuf};

use presentlib_ir::SourceSpan;
use presentlib_layout::{LayoutNode, Rect};
use presentlib_style::{ComputedStyle, Display};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub(super) struct InspectObject {
    id: Option<String>,
    tag: String,
    bounds: Rect,
    style: ComputedStyle,
    source_file: Option<PathBuf>,
    span: Option<SourceSpan>,
}

pub(super) fn objects(root: &LayoutNode, base_dir: Option<&Path>) -> Vec<InspectObject> {
    let mut objects = Vec::new();
    append_objects(root, base_dir, &mut objects);
    objects
}

fn append_objects(node: &LayoutNode, base_dir: Option<&Path>, objects: &mut Vec<InspectObject>) {
    if node.style.display == Display::None {
        return;
    }
    let source_file = node.node.source_file.as_ref().map(|path| {
        base_dir
            .and_then(|base| path.strip_prefix(base).ok())
            .unwrap_or(path)
            .to_path_buf()
    });
    objects.push(InspectObject {
        id: node.node.id.clone(),
        tag: node.node.tag.clone(),
        bounds: node.rect,
        style: node.style.clone(),
        source_file,
        span: node.node.span,
    });

    let mut children: Vec<_> = node.children.iter().collect();
    children.sort_by_key(|child| child.style.z_index);
    for child in children {
        append_objects(child, base_dir, objects);
    }
}
