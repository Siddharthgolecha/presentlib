use presentlib_ir::Stylesheet;

pub(crate) fn ordered_layers(stylesheets: &[Stylesheet]) -> Vec<&str> {
    let mut declared = Vec::new();
    for layer in stylesheets.iter().flat_map(|sheet| &sheet.layer_order) {
        if !declared.contains(&layer.as_str()) {
            declared.push(layer.as_str());
        }
    }
    let mut ordered = Vec::new();
    for layer in declared
        .iter()
        .copied()
        .filter(|layer| !layer.contains('.'))
    {
        append_layer(layer, &declared, &mut ordered);
    }
    ordered
}

fn append_layer<'a>(layer: &'a str, declared: &[&'a str], ordered: &mut Vec<&'a str>) {
    let prefix = format!("{layer}.");
    for child in declared.iter().copied().filter(|candidate| {
        candidate
            .strip_prefix(&prefix)
            .is_some_and(|remainder| !remainder.contains('.'))
    }) {
        append_layer(child, declared, ordered);
    }
    ordered.push(layer);
}
