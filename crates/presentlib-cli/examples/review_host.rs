//! Compile the review deck using the public Rust extension API.
use std::error::Error;
use std::path::PathBuf;

use presentlib_parse::{
    CompilerOptions, ExtensionRegistry, parse_deck_file_with_options, register_review_extensions,
};

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let input = args.next().ok_or("usage: review_host INPUT OUTPUT")?;
    let output = args.next().ok_or("usage: review_host INPUT OUTPUT")?;
    let mut extensions = ExtensionRegistry::default();
    register_review_extensions(&mut extensions)?;
    extensions.register_transform("host.title", |nodes| {
        if let Some(presentlib_ir::RawNode::Element(deck)) = nodes
            .iter_mut()
            .find(|node| matches!(node, presentlib_ir::RawNode::Element(el) if el.tag == "deck"))
        {
            deck.attrs
                .insert("author".into(), "Harbor operations".into());
        }
        Ok(())
    })?;
    let deck = parse_deck_file_with_options(
        &input,
        &CompilerOptions {
            extensions: Some(&extensions),
            ..Default::default()
        },
    )?;
    let styled = presentlib_style::style_deck(&deck);
    let layout = presentlib_layout::layout_deck_with(
        &styled,
        presentlib_layout::LayoutOptions {
            base_dir: input.parent(),
            ..Default::default()
        },
    );
    presentlib_pptx::write_pptx_file(&layout, &output, input.parent())?;
    Ok(())
}
