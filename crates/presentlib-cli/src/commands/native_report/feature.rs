use presentlib_ir::native_feature::{Support, support};
use presentlib_ir::{SourceSpan, native_text};
use presentlib_layout::{LayoutDeck, LayoutNode};
use serde::Serialize;

use super::Counts;

#[derive(Serialize)]
pub(in crate::commands) struct Feature {
    pub(super) slide: usize,
    pub(super) element: String,
    id: Option<String>,
    span: Option<SourceSpan>,
    pub(super) attribute: String,
    pub(super) value: String,
    pub(super) support: Support,
    round_trip: RoundTripStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) package_evidence: Option<PackageEvidence>,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum RoundTripStatus {
    NotMeasured,
    Retained,
    Lost,
}

#[derive(Serialize)]
pub(super) struct PackageEvidence {
    emitted: usize,
    rebuilt: Option<usize>,
    pub(super) lost: Option<usize>,
    signatures: Vec<String>,
}

pub(in crate::commands) fn authored_features(layout: &LayoutDeck) -> Vec<Feature> {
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

pub(in crate::commands) fn count_authored(features: &[Feature]) -> Counts {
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

    pub(super) fn compare(&mut self, emitted: &Counts, rebuilt: Option<&Counts>) {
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
