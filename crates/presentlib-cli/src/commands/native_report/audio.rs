use super::package::read_part;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::{Read, Seek};
use std::sync::Arc;

use presentlib_ir::audio::AudioUse;
use presentlib_ir::security::limits;
use roxmltree::Document;
use serde::Serialize;
use zip::ZipArchive;

use super::package::{animation_nodes, animation_targets};
use crate::pipeline::CliResult;

const REL_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE_REL_NS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";

/// Retain the target ordinal in JSON reports. Compare by the same shape identity
/// as animation verification so reordering the shape tree does not lose the cue.
#[derive(Clone, Debug, Serialize)]
#[serde(transparent)]
struct CueTarget {
    ordinal: usize,
    #[serde(skip)]
    identity: (String, usize),
}

impl PartialEq for CueTarget {
    fn eq(&self, other: &Self) -> bool {
        self.identity == other.identity
    }
}

impl Eq for CueTarget {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Settings {
    Transition,
    Animation {
        effect: usize,
        target: Option<CueTarget>,
    },
    Background {
        slides: u32,
        looping: bool,
        volume: u32,
        visible_when_stopped: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(super) struct AudioEvent {
    #[serde(flatten)]
    settings: Settings,
    bytes: Option<usize>,
    #[serde(skip)]
    asset: Option<Arc<[u8]>>,
}

#[derive(Serialize)]
pub(super) struct Comparison {
    slide: usize,
    emitted: Vec<AudioEvent>,
    rebuilt: Option<Vec<AudioEvent>>,
    pub(super) preserved: Option<bool>,
}

impl Comparison {
    pub(super) fn print(&self) {
        let status = match self.preserved {
            Some(true) => "preserved",
            Some(false) => "changed or missing",
            None => "rebuild unavailable",
        };
        println!("Slide {} presentation audio {status}", self.slide);
        for event in &self.emitted {
            match &event.settings {
                Settings::Transition => print!("  Transition cue"),
                Settings::Animation { effect, target } => {
                    let ordinal = target.as_ref().map(|target| target.ordinal);
                    print!("  Animation cue at effect {effect}, target {ordinal:?}");
                }
                Settings::Background {
                    slides,
                    looping,
                    volume,
                    visible_when_stopped,
                } => {
                    print!(
                        "  Background track for {slides} slide(s), loop={looping}, volume={volume}, visible when stopped={visible_when_stopped}"
                    );
                }
            }
            match event.bytes {
                Some(bytes) => println!(" ({bytes} bytes)"),
                None => println!(" (missing or unsupported media)"),
            }
        }
    }
}

pub(super) fn compare(
    emitted: &BTreeMap<usize, Vec<AudioEvent>>,
    rebuilt: &BTreeMap<usize, Vec<AudioEvent>>,
    can_compare: bool,
) -> Vec<Comparison> {
    let slides: BTreeSet<_> = emitted.keys().chain(rebuilt.keys()).copied().collect();
    let mut asset_pairs = HashMap::new();
    slides
        .into_iter()
        .map(|slide| {
            let emitted = emitted.get(&slide).cloned().unwrap_or_default();
            let rebuilt = rebuilt.get(&slide).cloned().unwrap_or_default();
            let preserved = emitted.len() == rebuilt.len()
                && emitted.iter().zip(&rebuilt).all(|(a, b)| {
                    a.settings == b.settings
                        && a.asset
                            .as_ref()
                            .zip(b.asset.as_ref())
                            .is_some_and(|(a, b)| {
                                *asset_pairs
                                    .entry((a.as_ptr(), b.as_ptr()))
                                    .or_insert_with(|| a == b)
                            })
                });
            Comparison {
                slide,
                emitted,
                rebuilt: can_compare.then_some(rebuilt),
                preserved: can_compare.then_some(preserved),
            }
        })
        .collect()
}

#[derive(Default)]
pub(super) struct MediaCache(HashMap<String, Option<Arc<[u8]>>>);

impl MediaCache {
    fn asset(
        &mut self,
        archive: &mut ZipArchive<impl Read + Seek>,
        part_name: &str,
        remaining: &mut u64,
    ) -> CliResult<Option<Arc<[u8]>>> {
        if let Some(bytes) = self.0.get(part_name) {
            return Ok(bytes.clone());
        }
        let bytes = read_part(archive, part_name, remaining)?.map(Arc::from);
        self.0.insert(part_name.into(), bytes.clone());
        Ok(bytes)
    }
}

fn audio_references<'a>(
    doc: &'a Document<'a>,
    sound: Option<&'a str>,
) -> Vec<(Settings, Option<&'a str>)> {
    let shapes = animation_targets(doc);
    let ordinals: BTreeMap<_, _> = doc
        .descendants()
        .filter(|node| node.has_tag_name("cNvPr"))
        .filter_map(|node| node.attribute("id"))
        .enumerate()
        .map(|(ordinal, id)| (id, ordinal))
        .collect();
    let mut events = Vec::new();
    if let Some(sound) = sound {
        events.push((Settings::Transition, Some(sound)));
    }
    for (effect, node) in animation_nodes(doc).enumerate() {
        let target = node
            .descendants()
            .find_map(|node| node.attribute("spid"))
            .and_then(|id| {
                Some(CueTarget {
                    ordinal: *ordinals.get(id)?,
                    identity: shapes.get(id)?.clone(),
                })
            });
        for cue in node
            .children()
            .filter(|node| node.has_tag_name("subTnLst"))
            .flat_map(|node| node.descendants())
            .filter(|node| node.has_tag_name("sndTgt"))
        {
            events.push((
                Settings::Animation {
                    effect: effect + 1,
                    target: target.clone(),
                },
                cue.attribute((REL_NS, "embed")),
            ));
        }
    }
    for media in doc
        .descendants()
        .filter(|node| node.has_tag_name("cMediaNode"))
    {
        let Some(slides) = media.attribute("numSld").and_then(|n| n.parse().ok()) else {
            continue;
        };
        let Some(id) = media.descendants().find_map(|node| node.attribute("spid")) else {
            continue;
        };
        let pic = doc
            .descendants()
            .find(|node| node.has_tag_name("cNvPr") && node.attribute("id") == Some(id))
            .and_then(|node| node.parent())
            .filter(|node| node.has_tag_name("nvPicPr"));
        let relationship = pic.and_then(|pic| {
            let audio = pic
                .descendants()
                .find(|node| node.has_tag_name("audioFile"))?;
            pic.descendants()
                .find(|node| node.has_tag_name("media"))
                .and_then(|node| node.attribute((REL_NS, "embed")))
                .or_else(|| audio.attribute((REL_NS, "link")))
        });
        events.push((
            Settings::Background {
                slides,
                looping: media.children().any(|node| {
                    node.has_tag_name("cTn") && node.attribute("repeatCount") == Some("indefinite")
                }),
                volume: media
                    .attribute("vol")
                    .and_then(|n| n.parse().ok())
                    .unwrap_or(100_000),
                visible_when_stopped: matches!(
                    media.attribute("showWhenStopped"),
                    Some("1" | "true")
                ),
            },
            relationship,
        ));
    }
    events
}

pub(super) fn scan_slide(
    doc: &Document<'_>,
    sound: Option<&str>,
    slide: usize,
    archive: &mut ZipArchive<impl Read + Seek>,
    cache: &mut MediaCache,
    remaining: &mut u64,
) -> CliResult<Vec<AudioEvent>> {
    let references = audio_references(doc, sound);
    if references.is_empty() {
        return Ok(Vec::new());
    }
    let rels_name = format!("ppt/slides/_rels/slide{slide}.xml.rels");
    let xml = read_part(archive, &rels_name, remaining)?;
    let rels = xml
        .as_deref()
        .map(|xml| {
            Ok::<_, Box<dyn std::error::Error>>(Document::parse_with_options(
                std::str::from_utf8(xml)?,
                roxmltree::ParsingOptions {
                    nodes_limit: u32::try_from(limits().template_nodes).unwrap_or(u32::MAX),
                    ..Default::default()
                },
            )?)
        })
        .transpose()?;
    let targets: HashMap<_, _> = rels
        .iter()
        .flat_map(|xml| xml.root_element().children())
        .filter(|node| node.has_tag_name((PACKAGE_REL_NS, "Relationship")))
        .filter(|node| node.attribute("TargetMode").is_none_or(|v| v == "Internal"))
        .filter_map(|node| {
            let target = node.attribute("Target")?.strip_prefix("../media/")?;
            (!target.contains(['/', '\\'])).then_some((node.attribute("Id")?, target))
        })
        .collect();
    references
        .into_iter()
        .map(|(settings, relationship)| {
            let mut asset = None;
            if let Some(target) = relationship.and_then(|id| targets.get(id))
                && let Some((_, extension)) = target.rsplit_once('.')
            {
                let usage = match settings {
                    Settings::Background { .. } => AudioUse::Music,
                    _ => AudioUse::Cue,
                };
                asset = cache
                    .asset(archive, &format!("ppt/media/{target}"), remaining)?
                    .filter(|bytes| usage.supports_bytes(extension, bytes));
            }
            Ok(AudioEvent {
                settings,
                bytes: asset.as_ref().map(|bytes| bytes.len()),
                asset,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_audio_content_and_flags_unresolved_references() {
        let clip = |asset: Option<&'static [u8]>| AudioEvent {
            settings: Settings::Transition,
            bytes: asset.map(<[u8]>::len),
            asset: asset.map(Arc::from),
        };
        let first = BTreeMap::from([(2, vec![clip(Some(b"sound"))])]);
        let renamed = BTreeMap::from([(2, vec![clip(Some(b"sound"))])]);
        let changed = BTreeMap::from([(2, vec![clip(Some(b"SOUND"))])]);
        let missing = BTreeMap::from([(2, vec![clip(None)])]);
        assert_eq!(compare(&first, &renamed, true)[0].preserved, Some(true));
        assert_eq!(compare(&first, &changed, true)[0].preserved, Some(false));
        assert_eq!(compare(&missing, &missing, true)[0].preserved, Some(false));
        assert_eq!(compare(&first, &missing, false)[0].preserved, None);
    }
}
