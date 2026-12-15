use std::collections::BTreeMap;
use std::path::Path;

use presentlib_decompile::{DecompileOptions, DecompileWarning, decompile_pptx_file};
use presentlib_layout::LayoutDeck;
use serde::Serialize;

use crate::pipeline::CliResult;

mod feature;
mod package;

use feature::Feature;
pub(super) use feature::{authored_features, count_authored};
use package::{PackageScan, scan_package};

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
pub(super) struct NativeReport {
    pub features: Vec<Feature>,
    pub emitted: Counts,
    pub rebuilt: Counts,
    pub lost: Counts,
    pub rebuild_error: Option<String>,
    pub decompile_warnings: Vec<DecompileWarning>,
    pub authoring_diagnostics: Vec<presentlib_ir::Diagnostic>,
}

pub(super) fn check(pptx: &Path, layout: LayoutDeck) -> CliResult<NativeReport> {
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
    let (rebuilt, rebuild_error) = match rebuild_package(dir.path()) {
        Ok(counts) => (counts, None),
        Err(error) => (PackageScan::default(), Some(error.to_string())),
    };
    let lost = if rebuild_error.is_none() {
        emitted
            .combined
            .iter()
            .filter_map(|(name, count)| {
                let missing = count.saturating_sub(*rebuilt.combined.get(name).unwrap_or(&0));
                (missing > 0).then(|| (name.clone(), missing))
            })
            .collect()
    } else {
        Counts::new()
    };
    let mut features = authored_features(&layout);
    let empty = Counts::new();
    for feature in &mut features {
        let original = emitted.slides.get(&feature.slide).unwrap_or(&empty);
        let rebuilt_slide = rebuild_error
            .is_none()
            .then(|| rebuilt.slides.get(&feature.slide).unwrap_or(&empty));
        feature.compare(original, rebuilt_slide);
    }
    Ok(NativeReport {
        features,
        emitted: emitted.combined,
        rebuilt: rebuilt.combined,
        lost,
        rebuild_error,
        decompile_warnings: project.warnings,
        authoring_diagnostics: layout.diagnostics,
    })
}

fn rebuild_package(project_dir: &Path) -> CliResult<PackageScan> {
    let mut options = (*presentlib_ir::security::compile_options()).clone();
    options.security = options
        .security
        .without_scripts()
        .without_external_diagrams();
    let deck = options.run(|| presentlib_parse::parse_deck_file(&project_dir.join("deck.html")))?;
    let styled = presentlib_style::style_deck(&deck);
    let layout = presentlib_layout::layout_deck_with(
        &styled,
        presentlib_layout::LayoutOptions {
            base_dir: Some(project_dir),
            ..Default::default()
        },
    );
    let output = project_dir.join("rebuilt.pptx");
    presentlib_pptx::write_pptx_file(&layout, &output, Some(project_dir))?;
    scan_package(&output)
}

pub(super) fn print(report: &NativeReport) {
    for feature in &report.features {
        println!(
            "Slide {} <{}> {}={} ({:?})",
            feature.slide, feature.element, feature.attribute, feature.value, feature.support
        );
        if let Some(evidence) = &feature.package_evidence
            && let Some(lost) = evidence.lost.filter(|lost| *lost > 0)
        {
            println!("  {lost} matching slide XML occurrence(s) lost on rebuild");
        }
    }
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
