use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use presentlib_decompile::{DecompileOptions, DecompileWarning, decompile_pptx_file};
use presentlib_ir::Node;
use serde::Serialize;

use crate::pipeline::CliResult;

type Counts = BTreeMap<String, usize>;

pub(super) fn count_authored(node: &Node, features: &mut Counts) {
    for name in node.attrs.keys() {
        if [
            "paragraph-",
            "tab-stops",
            "text-columns",
            "text-column-gap",
            "text-writing",
            "hanging-indent",
            "first-line-indent",
            "numbering",
            "bullet-char",
            "animate-by",
            "animate-group",
            "line-cap",
            "line-join",
            "arrow-",
            "show-master-artwork",
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
            || name.ends_with("-adjustment")
        {
            *features.entry(name.clone()).or_default() += 1;
        }
    }
    if node.placeholder.is_some() {
        *features.entry("placeholder".into()).or_default() += 1;
    }
    for child in node.children() {
        count_authored(child, features);
    }
}

#[derive(Serialize)]
pub(super) struct NativeReport {
    pub emitted: Counts,
    pub rebuilt: Counts,
    pub lost: Counts,
    pub rebuild_error: Option<String>,
    pub decompile_warnings: Vec<DecompileWarning>,
    pub authoring_diagnostics: Vec<presentlib_ir::Diagnostic>,
}

fn scan_package(path: &Path) -> CliResult<Counts> {
    let bytes = presentlib_ir::security::read_input(path)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut counts = Counts::new();
    for index in 0..archive.len() {
        let mut part = archive.by_index(index)?;
        if !part.name().starts_with("ppt/slides/slide") || !part.name().ends_with(".xml") {
            continue;
        }
        let mut xml = String::new();
        let limit = presentlib_ir::security::limits().input_bytes;
        (&mut part)
            .take(limit.saturating_add(1))
            .read_to_string(&mut xml)?;
        if xml.len() as u64 > limit {
            return Err(format!("slide XML exceeds byte budget: {}", part.name()).into());
        }
        let doc = roxmltree::Document::parse(&xml)?;
        for element in doc.descendants().filter(roxmltree::Node::is_element) {
            let local = element.tag_name().name();
            for name in match local {
                "bodyPr" => &["numCol", "spcCol", "vert"][..],
                "pPr" => &["marL", "indent"],
                "ln" => &["cap"],
                "sld" => &["showMasterSp"],
                _ => &[],
            } {
                if let Some(value) = element.attribute(*name) {
                    *counts.entry(format!("{local}@{name}={value}")).or_default() += 1;
                }
            }
            if matches!(
                local,
                "tabLst"
                    | "buChar"
                    | "buAutoNum"
                    | "ph"
                    | "pRg"
                    | "bldP"
                    | "animEffect"
                    | "gd"
                    | "headEnd"
                    | "tailEnd"
                    | "miter"
                    | "round"
                    | "bevel"
            ) {
                let fields: &[&str] = match local {
                    "buAutoNum" => &["type", "startAt"],
                    "buChar" => &["char"],
                    "gd" => &["name", "fmla"],
                    "animEffect" => &["transition", "filter"],
                    "headEnd" | "tailEnd" => &["type", "w", "len"],
                    "ph" => &["type", "idx"],
                    "pRg" => &["st", "end"],
                    _ => &[],
                };
                let mut key = local.to_owned();
                for &field in fields {
                    if let Some(value) = element.attribute(field) {
                        use std::fmt::Write;
                        let _ = write!(key, " {field}={value}");
                    }
                }
                *counts.entry(key).or_default() += 1;
            }
        }
    }
    Ok(counts)
}

pub(super) fn check(
    pptx: &Path,
    authoring_diagnostics: Vec<presentlib_ir::Diagnostic>,
) -> CliResult<NativeReport> {
    let emitted = scan_package(pptx)?;
    let dir = tempfile::tempdir()?;
    let project = decompile_pptx_file(
        pptx,
        dir.path(),
        &DecompileOptions {
            extract_data_js: false,
            ..Default::default()
        },
    )?;
    let mut options = (*presentlib_ir::security::compile_options()).clone();
    options.security = options
        .security
        .without_scripts()
        .without_external_diagrams();
    let roundtrip = || -> CliResult<Counts> {
        let deck =
            options.run(|| presentlib_parse::parse_deck_file(&dir.path().join("deck.html")))?;
        let styled = presentlib_style::style_deck(&deck);
        let layout = presentlib_layout::layout_deck_with(
            &styled,
            presentlib_layout::LayoutOptions {
                base_dir: Some(dir.path()),
                ..Default::default()
            },
        );
        let output = dir.path().join("rebuilt.pptx");
        presentlib_pptx::write_pptx_file(&layout, &output, Some(dir.path()))?;
        scan_package(&output)
    };
    let (rebuilt, rebuild_error) = match roundtrip() {
        Ok(counts) => (counts, None),
        Err(error) => (Counts::new(), Some(error.to_string())),
    };
    let lost = if rebuild_error.is_none() {
        emitted
            .iter()
            .filter_map(|(name, count)| {
                let missing = count.saturating_sub(*rebuilt.get(name).unwrap_or(&0));
                (missing > 0).then(|| (name.clone(), missing))
            })
            .collect()
    } else {
        Counts::new()
    };
    Ok(NativeReport {
        emitted,
        rebuilt,
        lost,
        rebuild_error,
        decompile_warnings: project.warnings,
        authoring_diagnostics,
    })
}

pub(super) fn print(report: &NativeReport) {
    println!("Native slide XML features (emitted / rebuilt / lost)");
    for (name, emitted) in &report.emitted {
        println!(
            "{name}: {emitted} / {} / {}",
            report.rebuilt.get(name).unwrap_or(&0),
            report.lost.get(name).unwrap_or(&0)
        );
    }
    if let Some(error) = &report.rebuild_error {
        println!("Rebuild failed: {error}");
    }
    for warning in &report.decompile_warnings {
        println!("Decompile: {}: {}", warning.ooxml_tag, warning.message);
    }
}
