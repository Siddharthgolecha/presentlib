//! Snapshot test for `decompile_pptx_bytes`: every example deck plus the coverage fixture deck
//! is built to a `.pptx`, decompiled in all three layout modes (plain and split slides), and the
//! emitted HTML/CSS/JS files and extracted assets are digested.
//!
//! Lives in the CLI crate because it already depends on the whole pipeline.
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-cli --test decompile_snapshots`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use presentlib_decompile::{DecompileOptions, LayoutMode, decompile_pptx_bytes};
use presentlib_fonts::{FontCatalog, bundled_font_system};
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;

const DECKS: &[&str] = &[
    "examples/hello.html",
    "crates/presentlib-cli/tests/fixtures/features/v02_features.html",
    "crates/presentlib-cli/tests/fixtures/features/v021_features.html",
    "crates/presentlib-cli/tests/fixtures/features/v060_features.html",
    "examples/charts_gallery.html",
    "examples/smartart_gallery.html",
    "examples/data_driven.html",
    "examples/guide/08-integration/multifile/deck.html",
    "crates/presentlib-cli/tests/fixtures/coverage/deck.html",
    "crates/presentlib-cli/tests/fixtures/coverage/cards.html",
];

const MODES: [(&str, LayoutMode); 3] = [
    ("hybrid", LayoutMode::Hybrid),
    ("hybrid+exact", LayoutMode::HybridWithExactOverrides),
    ("exact", LayoutMode::Exact),
];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn build_pptx(path: &Path) -> Vec<u8> {
    let deck = parse_deck_file(path).expect("deck parses");
    let styled = style_deck(&deck);
    let base_dir = path.parent();
    // The snapshots include positions derived from shaping. Use the same fonts on every host.
    let mut fonts = bundled_font_system();
    let catalog = FontCatalog::from_font_system(&fonts);
    let laid = layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir,
            font_system: Some(&mut fonts),
            font_resolver: Some(&catalog),
            ..Default::default()
        },
    );
    render_pptx_bytes(&laid, base_dir).expect("deck renders")
}

fn digest(label: &str, text: &str, log: &mut String) {
    writeln!(
        log,
        "  {label}: len={} hash={:016x}",
        text.len(),
        fnv1a(text.as_bytes())
    )
    .unwrap();
}

#[test]
fn decompiled_projects_are_stable() {
    let root = root();
    let mut log = String::new();
    let mut readable = String::new();
    for rel in DECKS {
        let pptx = build_pptx(&root.join(rel));
        writeln!(log, "{rel}").unwrap();
        for (mode_name, mode) in MODES {
            for split_slides in [false, true] {
                let opts = DecompileOptions {
                    split_slides,
                    layout_mode: mode,
                    ..DecompileOptions::default()
                };
                let project = decompile_pptx_bytes(&pptx, &opts).expect("decompiles");
                writeln!(log, " {mode_name} split={split_slides}").unwrap();
                digest("deck.html", &project.files.deck_html, &mut log);
                digest("styles.css", &project.files.styles_css, &mut log);
                if let Some(css) = &project.files.exact_overrides_css {
                    digest("exact-overrides.css", css, &mut log);
                }
                if let Some(js) = &project.files.data_js {
                    digest("data.js", js, &mut log);
                }
                for (path, html) in &project.files.slide_files {
                    digest(path, html, &mut log);
                }
                for asset in &project.assets {
                    let label = format!("asset {}", asset.rel_path);
                    writeln!(
                        log,
                        "  {label}: len={} hash={:016x}",
                        asset.bytes.len(),
                        fnv1a(&asset.bytes)
                    )
                    .unwrap();
                }
                let report = format!("{:?}", project.report.warnings);
                digest("warnings", &report, &mut log);
                if *rel == "examples/hello.html" && !split_slides {
                    writeln!(
                        readable,
                        "=== hello / {mode_name}\n{}",
                        project.files.deck_html
                    )
                    .unwrap();
                    writeln!(readable, "--- styles.css\n{}", project.files.styles_css).unwrap();
                }
            }
        }
    }
    snapshot::assert_snapshot("decompile_digest", &log);
    snapshot::assert_snapshot("decompile_hello_readable", &readable);
}
