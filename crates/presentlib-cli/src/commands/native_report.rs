use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

use presentlib_decompile::{DecompileOptions, DecompileWarning, decompile_pptx_file};
use presentlib_ir::native_feature::{Support, support};
use presentlib_ir::{SourceSpan, native_text};
use presentlib_layout::{LayoutDeck, LayoutNode};
use serde::Serialize;

use crate::pipeline::CliResult;

type Counts = BTreeMap<String, usize>;

#[derive(Serialize)]
pub(super) struct Feature {
    slide: usize,
    element: String,
    id: Option<String>,
    span: Option<SourceSpan>,
    attribute: String,
    value: String,
    support: Support,
    round_trip: RoundTripStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    package_evidence: Option<PackageEvidence>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum RoundTripStatus {
    NotMeasured,
    Retained,
    Lost,
}

#[derive(Serialize)]
struct PackageEvidence {
    emitted: usize,
    rebuilt: Option<usize>,
    lost: Option<usize>,
    signatures: Vec<String>,
}

pub(super) fn authored_features(layout: &LayoutDeck) -> Vec<Feature> {
    let mut features = Vec::new();
    for (slide, item) in layout.slides.iter().enumerate() {
        collect_features(&item.root, slide + 1, &mut features);
    }
    features
}

fn collect_features(layout: &LayoutNode, slide: usize, out: &mut Vec<Feature>) {
    let node = &layout.node;
    let mut push = |attribute: &str, value: &str, support| {
        out.push(Feature {
            slide,
            element: node.tag.clone(),
            id: node.id.clone(),
            span: node.span,
            attribute: attribute.into(),
            value: value.into(),
            support,
            round_trip: RoundTripStatus::NotMeasured,
            package_evidence: None,
        });
    };
    let mut attrs: Vec<_> = node.attrs.iter().collect();
    attrs.sort_unstable_by_key(|(key, _)| key.as_str());
    for (name, value) in attrs {
        if let Some(result) = support(node, name, value) {
            push(name, value, result);
        }
    }
    if let Some(animation) = node.animate {
        let value = serde_json::to_value(animation.kind).unwrap_or_default();
        push(
            "animate",
            value.as_str().unwrap_or_default(),
            Support::Approximated,
        );
    }
    if let Some(spec) = &node.placeholder {
        push(
            "placeholder",
            spec,
            if layout.placeholder_match.is_some() {
                Support::Native
            } else {
                Support::Unsupported
            },
        );
    }
    for child in &layout.children {
        collect_features(child, slide, out);
    }
}

pub(super) fn count_authored(features: &[Feature]) -> Counts {
    let mut counts = Counts::new();
    for feature in features {
        *counts.entry(feature.attribute.clone()).or_default() += 1;
    }
    counts
}

impl Feature {
    fn signature_prefixes(&self) -> Vec<String> {
        use presentlib_ir::units::pt_to_emu;
        let point_sig = |head, min, max, sign| {
            native_text::points(&self.value, min, max)
                .map(|value| format!("{head}={}", pt_to_emu(value * sign)))
                .into_iter()
                .collect()
        };
        let single = |prefix: &str| vec![prefix.to_owned()];
        match self.attribute.as_str() {
            "text-columns" => single(&format!("bodyPr@numCol={}", self.value)),
            "text-writing" => native_text::writing_mode(&self.value)
                .map(|mode| format!("bodyPr@vert={mode}"))
                .into_iter()
                .collect(),
            "text-column-gap" => point_sig("bodyPr@spcCol", 0.0, 1000.0, 1.0),
            "paragraph-margin" => point_sig("pPr@marL", 0.0, 1000.0, 1.0),
            "hanging-indent" => point_sig("pPr@indent", 0.0, 1000.0, -1.0),
            "first-line-indent" => point_sig("pPr@indent", -1000.0, 1000.0, 1.0),
            "tab-stops" => native_text::tab_stops(&self.value)
                .unwrap_or_default()
                .into_iter()
                .map(|(pos, align)| format!("tab pos={} algn={align}", pt_to_emu(pos)))
                .collect(),
            "bullet-char" if self.value == "none" => single("buNone"),
            "bullet-char" => single(&format!("buChar char={}", self.value)),
            "numbering" => native_text::numbering_scheme(&self.value)
                .map(|scheme| format!("buAutoNum type={scheme}"))
                .into_iter()
                .collect(),
            "numbering-start" => single("buAutoNum "),
            "placeholder" => single("ph "),
            "show-master-artwork" => single(&format!(
                "sld@showMasterSp={}",
                u8::from(self.value == "true")
            )),
            "animate" | "animate-group" => single("cTn presetID="),
            "animate-by" => single("bldP"),
            "corner-adjustment" | "tip-adjustment" | "shaft-adjustment" => {
                let Some(value) = self
                    .value
                    .trim()
                    .strip_suffix('%')
                    .and_then(|v| v.parse::<f32>().ok())
                else {
                    return Vec::new();
                };
                let guides = match self.attribute.as_str() {
                    "corner-adjustment" => &["adj"][..],
                    "shaft-adjustment" => &["adj1"],
                    _ => &["adj", "adj2"],
                };
                guides
                    .iter()
                    .map(|guide| format!("gd name={guide} fmla=val {:.0}", value * 1000.0))
                    .collect()
            }
            "line-cap" => {
                let cap = match self.value.as_str() {
                    "butt" => "flat",
                    "round" => "rnd",
                    _ => "sq",
                };
                single(&format!("ln@cap={cap}"))
            }
            "line-join" => single(&self.value),
            name if name.starts_with("arrow-start") => single("headEnd "),
            name if name.starts_with("arrow-end") => single("tailEnd "),
            _ => Vec::new(),
        }
    }

    fn matches_signature(&self, signature: &str, prefix: &str) -> bool {
        match self.attribute.as_str() {
            "numbering-start" => signature.ends_with(&format!(" startAt={}", self.value)),
            "animate-group" => signature.ends_with(" nodeType=withEffect"),
            "animate" | "placeholder" => true,
            "numbering" => {
                signature == prefix
                    || signature
                        .strip_prefix(prefix)
                        .is_some_and(|rest| rest.starts_with(' '))
            }
            "arrow-start" | "arrow-end" => {
                let kind = if self.value == "open" {
                    "arrow"
                } else {
                    &self.value
                };
                signature == format!("{prefix}type={kind}")
                    || signature.starts_with(&format!("{prefix}type={kind} "))
            }
            name if name.ends_with("-width") || name.ends_with("-length") => {
                let size = match self.value.as_str() {
                    "small" => "sm",
                    "large" => "lg",
                    _ => "med",
                };
                let key = if name.ends_with("-width") { "w" } else { "len" };
                signature.split_whitespace().any(|token| {
                    token.strip_prefix(key).and_then(|v| v.strip_prefix('=')) == Some(size)
                })
            }
            _ => signature == prefix,
        }
    }

    fn compare(&mut self, emitted: &Counts, rebuilt: Option<&Counts>) {
        if self.support == Support::Unsupported {
            return;
        }
        let mut evidence = PackageEvidence {
            emitted: 0,
            rebuilt: rebuilt.map(|_| 0),
            lost: rebuilt.map(|_| 0),
            signatures: Vec::new(),
        };
        for prefix in self.signature_prefixes() {
            for (signature, &count) in emitted
                .range(prefix.clone()..)
                .take_while(|(key, _)| key.starts_with(&prefix))
                .filter(|(key, _)| self.matches_signature(key, &prefix))
            {
                evidence.emitted += count;
                evidence.signatures.push(signature.clone());
                if let Some(rebuilt) = rebuilt {
                    let retained = rebuilt.get(signature).copied().unwrap_or_default();
                    *evidence.rebuilt.get_or_insert(0) += retained;
                    *evidence.lost.get_or_insert(0) += count.saturating_sub(retained);
                }
            }
        }
        if evidence.emitted != 0 {
            self.round_trip = match evidence.lost {
                Some(0) => RoundTripStatus::Retained,
                Some(_) => RoundTripStatus::Lost,
                None => RoundTripStatus::NotMeasured,
            };
            self.package_evidence = Some(evidence);
        }
    }
}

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

#[derive(Default)]
struct PackageScan {
    combined: Counts,
    slides: BTreeMap<usize, Counts>,
}

fn scan_package(path: &Path) -> CliResult<PackageScan> {
    let bytes = presentlib_ir::security::read_input(path)?;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    let mut scan = PackageScan::default();
    for index in 0..archive.len() {
        let mut part = archive.by_index(index)?;
        let Some(slide) = part
            .name()
            .strip_prefix("ppt/slides/slide")
            .and_then(|name| name.strip_suffix(".xml"))
            .and_then(|name| name.parse::<usize>().ok())
        else {
            continue;
        };
        let counts = scan.slides.entry(slide).or_default();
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
                    | "tab"
                    | "cTn"
                    | "buNone"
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
            ) && (local != "cTn" || element.attribute("presetID").is_some())
            {
                let fields: &[&str] = match local {
                    "cTn" => &["presetID", "presetClass", "nodeType"],
                    "tab" => &["pos", "algn"],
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
    for counts in scan.slides.values() {
        for (key, count) in counts {
            *scan.combined.entry(key.clone()).or_default() += count;
        }
    }
    Ok(scan)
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
    let mut options = (*presentlib_ir::security::compile_options()).clone();
    options.security = options
        .security
        .without_scripts()
        .without_external_diagrams();
    let roundtrip = || -> CliResult<PackageScan> {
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
