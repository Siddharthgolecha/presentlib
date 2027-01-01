//! Golden-output safety net for behavior-preserving refactors.
//!
//! Renders every example deck through the full pipeline (parse -> style -> layout -> svg/pptx)
//! and compares a content hash of each SVG slide and each PPTX package part against
//! `tests/golden/manifest.txt`.
//!
//! Layout depends on the fonts installed on the machine, so `pipeline_output_matches_golden_manifest`
//! is `#[ignore]`d by default and intended to be run locally on the machine that generated the
//! manifest:
//!
//! ```text
//! cargo test -p presentlib-cli --test golden -- --ignored
//! ```
//!
//! Windows uses `manifest.windows.txt` for its system font metrics.
//!
//! To regenerate the manifest after an intentional output change:
//!
//! ```text
//! PRESENTLIB_UPDATE_GOLDEN=1 cargo test -p presentlib-cli --test golden -- --ignored
//! ```

use std::fmt::Write as _;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

// Paths from the workspace root. Manifest keys drop the leading `examples/`.
const EXAMPLE_DECKS: &[&str] = &[
    "examples/hello.html",
    "crates/presentlib-cli/tests/fixtures/features/v02_features.html",
    "examples/charts_gallery.html",
    "examples/smartart_gallery.html",
    "examples/data_driven.html",
    "examples/guide/08-integration/multifile/deck.html",
];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn manifest_path() -> PathBuf {
    let directory = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    if cfg!(target_os = "windows") {
        directory.join("manifest.windows.txt")
    } else {
        directory.join("manifest.txt")
    }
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
    let mut names: Vec<String> = archive
        .file_names()
        .map(|name| name.unwrap().into_owned())
        .collect();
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
    let path = workspace_root().join(deck_name);
    let deck_name = deck_name.strip_prefix("examples/").unwrap_or(deck_name);
    let deck = match parse_deck_file(&path) {
        Ok(d) => d,
        Err(e) => return format!("{deck_name} parse-error {e}\n"),
    };
    let styled = style_deck(&deck);
    let base_dir = path.parent();
    let laid = layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    );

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
            ..Default::default()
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
#[ignore = "host font-metric dependent; run locally with --ignored"]
fn pipeline_output_matches_golden_manifest() {
    let actual = render_full_manifest();

    if std::env::var_os("PRESENTLIB_UPDATE_GOLDEN").is_some() {
        let path = manifest_path();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &actual).unwrap();
        return;
    }

    let expected = std::fs::read_to_string(manifest_path())
        .expect("missing platform golden manifest; run with PRESENTLIB_UPDATE_GOLDEN=1");
    // Git may check out the manifest with CRLF. Keep every rendered byte hash exact.
    if expected.replace("\r\n", "\n") != actual {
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

#[test]
fn example_decks_compile_without_errors() {
    for deck_name in EXAMPLE_DECKS {
        let path = workspace_root().join(deck_name);
        let deck =
            parse_deck_file(&path).unwrap_or_else(|e| panic!("failed to parse {deck_name}: {e}"));
        let styled = style_deck(&deck);
        let base_dir = path.parent();
        let laid = layout_deck_with(
            &styled,
            LayoutOptions {
                base_dir,
                ..Default::default()
            },
        );

        let svgs = render_deck_svgs(
            &laid,
            SvgOptions {
                show_boxes: false,
                base_dir: base_dir.map(PathBuf::from),
                ..Default::default()
            },
        );
        assert!(!svgs.is_empty(), "{deck_name} produced no SVG slides");
        for (i, svg) in svgs.iter().enumerate() {
            assert!(
                svg.contains("<svg"),
                "{deck_name} slide {} SVG missing <svg element",
                i + 1
            );
        }

        let bytes = render_pptx_bytes(&laid, base_dir)
            .unwrap_or_else(|e| panic!("failed to render PPTX for {deck_name}: {e}"));
        let archive = zip::ZipArchive::new(Cursor::new(&bytes))
            .unwrap_or_else(|e| panic!("invalid PPTX zip for {deck_name}: {e}"));
        assert!(
            archive
                .file_names()
                .map(Result::unwrap)
                .any(|name| name == "ppt/presentation.xml"),
            "{deck_name} PPTX missing ppt/presentation.xml"
        );
    }
}
