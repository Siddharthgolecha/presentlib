//! Render a validated report using the underlying Rust crates.

use std::{env, error::Error, fs, io, path::PathBuf};

use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

fn main() -> Result<(), Box<dyn Error>> {
    let output = PathBuf::from(
        env::args_os()
            .nth(1)
            .unwrap_or_else(|| "rust-report".into()),
    );
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples/guide/08-integration/multifile/deck.html");
    let deck = parse_deck_file(&source)?;
    let styled = style_deck(&deck);
    let base_dir = source.parent();
    let layout = layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    );

    if !layout.diagnostics.is_empty() {
        for diagnostic in &layout.diagnostics {
            eprintln!("{}", diagnostic.message);
        }
        return Err(io::Error::other("report failed layout checks").into());
    }

    let pptx = render_pptx_bytes(&layout, base_dir)?;
    let previews = render_deck_svgs(
        &layout,
        SvgOptions {
            base_dir: base_dir.map(PathBuf::from),
            ..Default::default()
        },
    );
    fs::create_dir_all(&output)?;
    fs::write(output.join("report.pptx"), pptx)?;
    for (index, svg) in previews.iter().enumerate() {
        fs::write(output.join(format!("slide-{}.svg", index + 1)), svg)?;
    }
    Ok(())
}
