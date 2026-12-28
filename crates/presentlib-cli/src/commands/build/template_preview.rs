//! Add inherited template artwork to the native preview without duplicating it in the PPTX.

use std::path::Path;

use presentlib_ir::{AssetSource, MemoryAssets, NodeKind};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutOptions};

use crate::pipeline::CliResult;

pub(crate) fn add_artwork(laid: &mut LayoutDeck, pptx: &Path) -> CliResult<()> {
    let project = presentlib_decompile::decompile_template_artwork(
        &presentlib_ir::security::read_input(pptx)?,
    )?;
    let mut assets = MemoryAssets::new();
    assets.insert("styles.css", project.files.styles_css.into_bytes())?;
    for asset in project.assets {
        assets.insert(&asset.rel_path, asset.bytes)?;
    }
    let deck =
        presentlib_parse::parse_deck_with_assets(&project.files.deck_html, &assets, "deck.html")?;
    let artwork = presentlib_layout::layout_deck_with(
        &presentlib_style::style_deck(&deck),
        LayoutOptions {
            assets: Some(&assets),
            ..Default::default()
        },
    );
    let source = AssetSource::Provider(&assets);
    for overlay in artwork.slides {
        let Some(slide) = laid.slides.get_mut(overlay.index) else {
            continue;
        };
        if slide.root.node.attrs.contains_key("pptx") {
            continue;
        }
        if slide.root.style.background.is_none() {
            slide.root.style.background =
                overlay
                    .root
                    .style
                    .background
                    .or(Some(presentlib_style::Background::Solid(
                        laid.theme.background,
                    )));
        }
        let mut nodes = overlay.root.children;
        for node in &mut nodes {
            node.style.z_index = i32::MIN;
            node.z_index_context = true;
            inline_images(node, source);
        }
        slide.root.children.splice(..0, nodes);
    }
    Ok(())
}

fn inline_images(node: &mut LayoutNode, assets: AssetSource<'_>) {
    if let NodeKind::Image { src, .. } = &mut node.node.kind
        && let Some(data) = assets.image_data_url(src)
    {
        *src = data;
    }
    for child in &mut node.children {
        inline_images(child, assets);
    }
}
