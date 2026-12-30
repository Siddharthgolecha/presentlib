use presentlib_layout::LoadedFont;
use resvg::usvg;
use std::sync::Arc;

/// Load CSS font faces and resolve their authored names during SVG rasterization.
pub fn install_font_aliases<'a>(options: &mut usvg::Options<'a>, fonts: &'a [LoadedFont]) {
    if fonts.is_empty() {
        return;
    }
    let faces: Vec<_> = fonts
        .iter()
        .flat_map(|font| {
            options
                .fontdb_mut()
                .load_font_source(usvg::fontdb::Source::Binary(Arc::new(font.bytes.clone())))
                .into_iter()
                .map(move |id| (font, id))
        })
        .collect();
    let default_select = usvg::FontResolver::default_font_selector();
    options.font_resolver.select_font = Box::new(move |font, db| {
        for family in font.families() {
            let usvg::FontFamily::Named(name) = family else {
                continue;
            };
            let best = faces
                .iter()
                .filter(|(face, _)| name.eq_ignore_ascii_case(&face.family))
                .min_by_key(|(face, _)| {
                    u32::from(face.weight.numeric().abs_diff(font.weight()))
                        + if face.italic == (font.style() != usvg::FontStyle::Normal) {
                            0
                        } else {
                            1000
                        }
                });
            if let Some((_, id)) = best {
                return Some(*id);
            }
        }
        default_select(font, db)
    });
}
