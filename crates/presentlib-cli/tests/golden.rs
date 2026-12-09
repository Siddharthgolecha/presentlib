//! Golden-output safety net for behavior-preserving refactors.
//!
//! Renders every example deck through the full pipeline (parse -> style -> layout -> svg/pptx)
//! and compares a content hash of each SVG slide and each PPTX package part against
//! `tests/golden/manifest.txt`.
//!
//! Layout depends on the fonts installed on the machine, so the manifest is only valid on the
//! machine that generated it. To regenerate it after an intentional output change:
//!
//! ```text
//! PRESENTLIB_UPDATE_GOLDEN=1 cargo test -p presentlib-cli --test golden
//! ```

use std::fmt::Write as _;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use presentlib_layout::layout_deck_with_base;
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

const EXAMPLE_DECKS: &[&str] = &[
    "hello.html",
    "charts_gallery.html",
    "smartart_gallery.html",
    "data_driven.html",
    "multifile/deck.html",
    "research_proposal/deck.html",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn manifest_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/manifest.txt")
}

/// FNV-1a 64-bit: stable across runs and platforms, no extra dependency.
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn manifest_line(key: &str, bytes: &[u8]) -> String {
    format!("{key} {:016x} {}\n", fnv1a(bytes), bytes.len())
}

fn pptx_part_lines(deck_name: &str, pptx: &[u8]) -> String {
    let mut archive = zip::ZipArchive::new(Cursor::new(pptx)).expect("valid pptx zip");
    let mut names: Vec<String> = archive.file_names().map(str::to_string).collect();
    names.sort();
    let mut out = String::new();
    for name in names {
        let mut bytes = Vec::new();
        archive
            .by_name(&name)
            .expect("zip entry")
            .read_to_end(&mut bytes)
            .expect("read zip entry");
        out.push_str(&manifest_line(&format!("{deck_name} pptx {name}"), &bytes));
    }
    out
}

fn render_deck_manifest(deck_name: &str) -> String {
    let path = workspace_root().join("examples").join(deck_name);
    let deck = match parse_deck_file(&path) {
        Ok(d) => d,
        Err(e) => return format!("{deck_name} parse-error {e}\n"),
    };
    let styled = style_deck(&deck);
    let base_dir = path.parent();
    let laid = layout_deck_with_base(&styled, base_dir);

    let mut out = String::new();
    let diagnostics = format!("{:?}", laid.diagnostics);
    out.push_str(&manifest_line(
        &format!("{deck_name} diagnostics"),
        diagnostics.as_bytes(),
    ));

    let svgs = render_deck_svgs(
        &laid,
        SvgOptions {
            show_boxes: false,
            base_dir: base_dir.map(PathBuf::from),
        },
    );
    for (i, svg) in svgs.iter().enumerate() {
        out.push_str(&manifest_line(
            &format!("{deck_name} svg {:03}", i + 1),
            svg.as_bytes(),
        ));
    }

    match render_pptx_bytes(&laid, base_dir) {
        Ok(bytes) => out.push_str(&pptx_part_lines(deck_name, &bytes)),
        Err(e) => {
            let _ = writeln!(out, "{deck_name} pptx-error {e}");
        }
    }
    out
}

fn render_full_manifest() -> String {
    EXAMPLE_DECKS
        .iter()
        .map(|name| render_deck_manifest(name))
        .collect()
}

#[test]
fn pipeline_output_matches_golden_manifest() {
    let actual = render_full_manifest();

    if std::env::var_os("PRESENTLIB_UPDATE_GOLDEN").is_some() {
        let path = manifest_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &actual).unwrap();
        return;
    }

    let expected = std::fs::read_to_string(manifest_path())
        .expect("missing tests/golden/manifest.txt; run with PRESENTLIB_UPDATE_GOLDEN=1");
    if expected != actual {
        let changed: Vec<String> = expected
            .lines()
            .filter(|l| !actual.lines().any(|a| a == *l))
            .map(|l| format!("- {l}"))
            .chain(
                actual
                    .lines()
                    .filter(|l| !expected.lines().any(|e| e == *l))
                    .map(|l| format!("+ {l}")),
            )
            .collect();
        panic!("golden output changed:\n{}", changed.join("\n"));
    }
}

#[test]
fn pipeline_output_is_deterministic() {
    assert_eq!(render_full_manifest(), render_full_manifest());
}
