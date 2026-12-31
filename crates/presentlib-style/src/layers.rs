use std::collections::{HashMap, HashSet};

use presentlib_ir::Stylesheet;

pub(crate) fn layer_indices(stylesheets: &[Stylesheet]) -> HashMap<&str, usize> {
    let mut declared = HashSet::new();
    let mut children = HashMap::<&str, Vec<&str>>::new();
    for layer in stylesheets.iter().flat_map(|sheet| &sheet.layer_order) {
        if declared.insert(layer.as_str()) {
            let parent = layer.rsplit_once('.').map_or("", |(parent, _)| parent);
            children.entry(parent).or_default().push(layer);
        }
    }
    let mut ordered = HashMap::new();
    let mut pending = Vec::new();
    if let Some(roots) = children.remove("") {
        pending.extend(roots.into_iter().rev().map(|layer| (layer, false)));
    }
    while let Some((layer, visited)) = pending.pop() {
        if visited {
            ordered.insert(layer, ordered.len());
        } else {
            pending.push((layer, true));
            if let Some(nested) = children.remove(layer) {
                pending.extend(nested.into_iter().rev().map(|child| (child, false)));
            }
        }
    }
    ordered
}
