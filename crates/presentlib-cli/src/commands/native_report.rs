use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use presentlib_decompile::{
    DecompileOptions, DecompileWarning, decompile_pptx_for_native_verification,
};
use presentlib_layout::LayoutDeck;
use serde::Serialize;

use crate::pipeline::CliResult;

mod animation;
mod audio;
mod charts;
mod feature;
pub(super) mod model3d;
mod package;
mod smartart;
mod zoom;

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
    #[serde(skip_serializing_if = "Option::is_none")]
    slide_settings: Option<SlideSettingsComparison>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    animations: Vec<animation::Comparison>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    audio: Vec<audio::Comparison>,
    pub lost: Counts,
    pub rebuild_error: Option<String>,
    pub decompile_warnings: Vec<DecompileWarning>,
    pub authoring_diagnostics: Vec<presentlib_ir::Diagnostic>,
}

impl NativeReport {
    pub(super) fn has_loss(&self) -> bool {
        !self.lost.is_empty()
            || self
                .slide_settings
                .as_ref()
                .is_some_and(|settings| settings.preserved == Some(false))
            || self
                .transitions
                .iter()
                .any(|entry| entry.preserved == Some(false))
            || self
                .animations
                .iter()
                .any(|entry| entry.preserved == Some(false))
            || self
                .audio
                .iter()
                .any(|entry| entry.preserved == Some(false))
    }
}

#[derive(Serialize)]
struct SlideSettingsComparison {
    start_slide_number: i32,
    hidden_slides: Vec<usize>,
    rebuilt_start_slide_number: Option<i32>,
    rebuilt_hidden_slides: Option<Vec<usize>>,
    preserved: Option<bool>,
}

fn compare_slide_settings(
    emitted: &PackageScan,
    rebuilt: &PackageScan,
    can_compare: bool,
) -> Option<SlideSettingsComparison> {
    let number = emitted.start_slide_number.unwrap_or(1);
    let rebuilt_number = rebuilt.start_slide_number.unwrap_or(1);
    if number == 1
        && rebuilt_number == 1
        && emitted.hidden_slides.is_empty()
        && rebuilt.hidden_slides.is_empty()
    {
        return None;
    }
    Some(SlideSettingsComparison {
        start_slide_number: number,
        hidden_slides: emitted.hidden_slides.clone(),
        rebuilt_start_slide_number: can_compare.then_some(rebuilt_number),
        rebuilt_hidden_slides: can_compare.then(|| rebuilt.hidden_slides.clone()),
        preserved: can_compare
            .then(|| number == rebuilt_number && emitted.hidden_slides == rebuilt.hidden_slides),
    })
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
    let project = decompile_pptx_for_native_verification(
        pptx,
        dir.path(),
        &DecompileOptions {
            layout_mode: presentlib_decompile::LayoutMode::Exact,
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
    let animations = animation::compare(
        &emitted.animations,
        &rebuilt.animations,
        rebuild_error.is_none(),
    );
    let audio = audio::compare(&emitted.audio, &rebuilt.audio, rebuild_error.is_none());
    let slide_settings = compare_slide_settings(&emitted, &rebuilt, rebuild_error.is_none());
    Ok(NativeReport {
        features,
        transitions,
        slide_settings,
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
    let layout = presentlib_layout::resolve_deck_layout(
        &deck,
        presentlib_layout::LayoutOptions {
            base_dir: Some(project_dir),
            ..Default::default()
        },
    );
    if let Some(diagnostic) = layout
        .diagnostics
        .iter()
        .find(|diagnostic| diagnostic.level == presentlib_ir::DiagnosticLevel::Error)
    {
        return Err(format!("rebuild failed: {}", diagnostic.message).into());
    }
    let output = project_dir.join("rebuilt.pptx");
    presentlib_pptx::write_pptx_file(&layout, &output, Some(project_dir))?;
    scan_package(&output)
}

pub(super) fn print(report: &NativeReport) {
    if let Some(settings) = &report.slide_settings {
        println!(
            "Slide settings: first slide number {}, hidden physical slides {:?}",
            settings.start_slide_number, settings.hidden_slides
        );
        match (settings.preserved, &settings.rebuilt_hidden_slides) {
            (Some(true), _) => println!("  Preserved on rebuild"),
            (Some(false), Some(hidden)) => println!(
                "  Changed on rebuild: first slide number {}, hidden physical slides {hidden:?}",
                settings.rebuilt_start_slide_number.unwrap_or(1)
            ),
            _ => println!("  Rebuild unavailable"),
        }
    }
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
        animation.print();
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::path::Path;

    use presentlib_ir::model3d::NAMESPACE as MODEL3D_NAMESPACE;
    use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

    #[test]
    fn slide_settings_detect_changed_number_or_visibility() {
        let emitted = PackageScan {
            start_slide_number: Some(8),
            hidden_slides: vec![2],
            ..Default::default()
        };
        for (number, hidden) in [(Some(8), vec![3]), (None, vec![2])] {
            let rebuilt = PackageScan {
                start_slide_number: number,
                hidden_slides: hidden,
                ..Default::default()
            };
            assert_eq!(
                compare_slide_settings(&emitted, &rebuilt, true)
                    .unwrap()
                    .preserved,
                Some(false)
            );
        }
        assert!(
            compare_slide_settings(
                &PackageScan::default(),
                &PackageScan {
                    start_slide_number: Some(1),
                    ..Default::default()
                },
                true
            )
            .is_none()
        );
        assert_eq!(
            compare_slide_settings(&emitted, &PackageScan::default(), false)
                .unwrap()
                .preserved,
            None
        );
    }

    #[test]
    fn fail_on_loss_detects_foreign_namespace_model3d_light_removed_on_rebuild() {
        let example_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/model3d");
        let source = example_dir.join("deck.html");
        let layout = crate::pipeline::compile_layout(&source, &[], None).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let base_pptx = temp.path().join("base.pptx");
        presentlib_pptx::write_pptx_file(&layout, &base_pptx, Some(&example_dir)).unwrap();

        let foreign_light_pptx = temp.path().join("foreign-light.pptx");
        let mut input = ZipArchive::new(std::fs::File::open(&base_pptx).unwrap()).unwrap();
        let mut output = ZipWriter::new(std::fs::File::create(&foreign_light_pptx).unwrap());
        for index in 0..input.len() {
            let mut entry = input.by_index(index).unwrap();
            let name = entry.name().unwrap().into_owned();
            if name == "ppt/slides/slide1.xml" {
                let mut xml = String::new();
                entry.read_to_string(&mut xml).unwrap();
                let document = roxmltree::Document::parse(&xml).unwrap();
                let model = document
                    .descendants()
                    .find(|node| node.has_tag_name((MODEL3D_NAMESPACE, "model3d")))
                    .unwrap();
                let insertion = model
                    .children()
                    .find(roxmltree::Node::is_element)
                    .unwrap()
                    .range()
                    .start;
                drop(document);
                xml.insert_str(insertion, r#"<x:ptLight xmlns:x="urn:foreign-light"/>"#);
                output
                    .start_file(name, SimpleFileOptions::default())
                    .unwrap();
                output.write_all(xml.as_bytes()).unwrap();
            } else {
                output.raw_copy_file(entry).unwrap();
            }
        }
        output.finish().unwrap();

        let report = check(&foreign_light_pptx, layout).unwrap();
        assert!(report.rebuild_error.is_none());
        assert!(report.decompile_warnings.iter().any(|warning| {
            warning
                .message
                .contains("Native 3D view contains unsupported")
        }));
        assert!(report.has_loss());
        assert!(
            report
                .lost
                .keys()
                .any(|signature| signature.starts_with("model3d 1 "))
        );
    }
}
