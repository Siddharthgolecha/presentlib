use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use presentlib_decompile::{DecompileOptions, DecompileWarning, decompile_pptx_file};
use presentlib_layout::LayoutDeck;
use serde::Serialize;

use crate::pipeline::CliResult;

mod audio;
mod charts;
mod feature;
mod package;
mod smartart;

use feature::Feature;
pub(super) use feature::{authored_features, count_authored};
use package::{PackageScan, effective_transition, scan_package};

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
pub(super) struct NativeReport {
    pub features: Vec<Feature>,
    pub emitted: Counts,
    pub rebuilt: Counts,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub transitions: Vec<TransitionComparison>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub animations: Vec<AnimationComparison>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    audio: Vec<audio::Comparison>,
    pub lost: Counts,
    pub rebuild_error: Option<String>,
    pub decompile_warnings: Vec<DecompileWarning>,
    pub authoring_diagnostics: Vec<presentlib_ir::Diagnostic>,
}

#[derive(Serialize)]
pub(super) struct AnimationComparison {
    slide: usize,
    effect_count: usize,
    rebuilt_effect_count: Option<usize>,
    preserved: Option<bool>,
}

fn compare_animations(
    emitted: &PackageScan,
    rebuilt: &PackageScan,
    can_compare: bool,
) -> Vec<AnimationComparison> {
    let slides: BTreeSet<_> = emitted
        .animations
        .keys()
        .chain(rebuilt.animations.keys())
        .copied()
        .collect();
    slides
        .into_iter()
        .map(|slide| {
            let original = emitted
                .animations
                .get(&slide)
                .map_or(&[][..], Vec::as_slice);
            let rebuilt = rebuilt
                .animations
                .get(&slide)
                .map_or(&[][..], Vec::as_slice);
            AnimationComparison {
                slide,
                effect_count: original.len(),
                rebuilt_effect_count: can_compare.then_some(rebuilt.len()),
                preserved: can_compare.then_some(original == rebuilt),
            }
        })
        .collect()
}

#[derive(Serialize)]
pub(super) struct TransitionComparison {
    slide: usize,
    effect: Option<presentlib_ir::Transition>,
    advance: presentlib_ir::SlideAdvance,
    rebuilt_effect: Option<presentlib_ir::Transition>,
    rebuilt_advance: Option<presentlib_ir::SlideAdvance>,
    preserved: Option<bool>,
}

fn compare_transitions(
    emitted: &PackageScan,
    rebuilt: &PackageScan,
    can_compare: bool,
) -> Vec<TransitionComparison> {
    let slides: BTreeSet<_> = emitted
        .playback
        .keys()
        .chain(rebuilt.playback.keys())
        .copied()
        .collect();
    slides
        .into_iter()
        .map(|slide| {
            let original = emitted.playback.get(&slide).copied().unwrap_or_default();
            let rebuilt = rebuilt.playback.get(&slide).copied().unwrap_or_default();
            let preserved = original.1 == rebuilt.1
                && original.0.map(effective_transition) == rebuilt.0.map(effective_transition);
            TransitionComparison {
                slide,
                effect: original.0,
                advance: original.1,
                rebuilt_effect: can_compare.then_some(rebuilt.0).flatten(),
                rebuilt_advance: can_compare.then_some(rebuilt.1),
                preserved: can_compare.then_some(preserved),
            }
        })
        .collect()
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
    let mut lost = Counts::new();
    if rebuild_error.is_none() {
        for (slide, original) in &emitted.effective_slides {
            let rebuilt = rebuilt.effective_slides.get(slide);
            for (name, count) in original {
                let retained = rebuilt
                    .and_then(|counts| counts.get(name))
                    .copied()
                    .unwrap_or(0);
                let missing = count.saturating_sub(retained);
                if missing > 0 {
                    *lost.entry(name.clone()).or_default() += missing;
                }
            }
        }
    }
    let mut features = authored_features(&layout);
    let empty = Counts::new();
    for feature in &mut features {
        let original = emitted.slides.get(&feature.slide).unwrap_or(&empty);
        let rebuilt_slide = rebuild_error
            .is_none()
            .then(|| rebuilt.slides.get(&feature.slide).unwrap_or(&empty));
        feature.compare(original, rebuilt_slide);
    }
    let transitions = compare_transitions(&emitted, &rebuilt, rebuild_error.is_none());
    let animations = compare_animations(&emitted, &rebuilt, rebuild_error.is_none());
    let audio = audio::compare(&emitted.audio, &rebuilt.audio, rebuild_error.is_none());
    Ok(NativeReport {
        features,
        transitions,
        animations,
        audio,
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
    for transition in &report.transitions {
        let status = match transition.preserved {
            Some(true) => "preserved",
            Some(false) => "changed",
            None => "rebuild unavailable",
        };
        println!(
            "Slide {} transition and advance settings {status}",
            transition.slide
        );
    }
    for animation in &report.animations {
        let status = match animation.preserved {
            Some(true) => "preserved",
            Some(false) => "changed",
            None => "rebuild unavailable",
        };
        println!("Slide {} animation timeline {status}", animation.slide);
    }
    for comparison in &report.audio {
        comparison.print();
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
        print!("Decompile");
        if let Some(slide) = warning.slide {
            print!(" slide {slide}");
        }
        if let Some(element) = &warning.element {
            print!(" [{element}]");
        }
        println!(": {}: {}", warning.ooxml_tag, warning.message);
    }
}
