//! Transplant native slides and the OPC parts they reference.

mod xml;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use presentlib_ir::{TemplatePackage, units::pt_to_emu};
use presentlib_layout::LayoutDeck;
use presentlib_xml::El;
use zip::ZipArchive;

use self::xml::{ContentTypes, presentation, relationships, relationships_document};

const REL_BASE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub(crate) struct ImportError(String);

impl ImportError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl From<quick_xml::Error> for ImportError {
    fn from(error: quick_xml::Error) -> Self {
        Self::new(error.to_string())
    }
}

pub(crate) struct Relationship {
    id: String,
    kind: String,
    target: String,
    mode: Option<String>,
}

impl Relationship {
    fn element(&self) -> El {
        El::new("Relationship")
            .attr("Id", &self.id)
            .attr("Type", &self.kind)
            .attr("Target", &self.target)
            .attr_opt("TargetMode", self.mode.as_deref())
    }

    /// Short relationship kind: the last segment of the `Type` URI (e.g. `slide`).
    fn kind_name(&self) -> &str {
        self.kind.rsplit('/').next().unwrap_or(&self.kind)
    }

    fn external(&self) -> bool {
        self.mode
            .as_deref()
            .is_some_and(|mode| mode.eq_ignore_ascii_case("external"))
    }
}

#[derive(Default)]
pub(crate) struct ImportedSlides {
    pub parts: BTreeMap<String, Vec<u8>>,
    types: BTreeMap<String, String>,
    masters: BTreeSet<String>,
    notes_master: Option<String>,
    layout_ids: u32,
}

impl ImportedSlides {
    pub fn load(deck: &LayoutDeck, base_dir: Option<&Path>) -> Result<Self, ImportError> {
        #[cfg(target_arch = "wasm32")]
        if let Some(index) = deck
            .slides
            .iter()
            .position(|slide| slide.root.node.attrs.contains_key("pptx"))
        {
            let _ = base_dir;
            return Err(ImportError::new(format!(
                "slide {}: reusing slides from a .pptx file is not available in the browser build",
                index + 1
            )));
        }
        let mut sources = BTreeMap::<PathBuf, Vec<(usize, usize)>>::new();
        for (index, slide) in deck.slides.iter().enumerate() {
            let attrs = &slide.root.node.attrs;
            if let Some(path) = attrs.get("pptx") {
                if !presentlib_ir::security::allows_filesystem_assets() {
                    return Err(ImportError::new(
                        "native PowerPoint slide import is disabled by the compiler security policy",
                    ));
                }
                let number = attrs
                    .get("slide-number")
                    .and_then(|value| value.parse::<usize>().ok())
                    .filter(|n| *n > 0)
                    .ok_or_else(|| {
                        ImportError::new(format!(
                            "slide {}: slide-number must be a positive integer",
                            index + 1
                        ))
                    })?;
                sources
                    .entry(PathBuf::from(path))
                    .or_default()
                    .push((index + 1, number));
            }
        }
        let mut imported = Self::default();
        let mut remaining = presentlib_ir::security::limits().zip_total_bytes;
        let size = (pt_to_emu(deck.width_pt), pt_to_emu(deck.height_pt));
        for (path, slides) in &sources {
            let (_, bytes) = presentlib_ir::security::read_asset(base_dir, path)
                .map_err(|error| ImportError::new(format!("{}: {error}", path.display())))?;
            imported
                .copy_deck(
                    &bytes,
                    slides,
                    size,
                    deck.template_pkg.as_deref(),
                    &mut remaining,
                )
                .map_err(|error| ImportError::new(format!("{}: {error}", path.display())))?;
        }
        Ok(imported)
    }

    fn copy_deck(
        &mut self,
        bytes: &[u8],
        selections: &[(usize, usize)],
        size: (i64, i64),
        template: Option<&TemplatePackage>,
        remaining: &mut u64,
    ) -> Result<(), ImportError> {
        let mut zip =
            ZipArchive::new(Cursor::new(bytes)).map_err(|err| ImportError::new(err.to_string()))?;
        if zip.len() > MAX_REUSE_ZIP_ENTRIES {
            return Err(ImportError::new(format!(
                "source deck has too many ZIP entries ({} > {MAX_REUSE_ZIP_ENTRIES})",
                zip.len()
            )));
        }
        let (source_size, ids) = presentation(&read_part(
            &mut zip,
            "ppt/presentation.xml",
            None,
            remaining,
        )?)?;
        if source_size != size {
            return Err(ImportError::new(format!(
                "source slide size {source_size:?} differs from destination {size:?} (EMU)"
            )));
        }
        let rels = read_relationships(&mut zip, "ppt/presentation.xml", remaining)?;
        let mut selected = Vec::new();
        for &(destination, number) in selections {
            let id = ids.get(number - 1).ok_or_else(|| {
                ImportError::new(format!(
                    "slide {number} is out of range for a {}-slide source",
                    ids.len()
                ))
            })?;
            let rel = rels
                .iter()
                .find(|rel| rel.id == *id && rel.kind_name() == "slide" && !rel.external())
                .ok_or_else(|| ImportError::new(format!("slide {number} has no source part")))?;
            selected.push((
                resolve_target("ppt/presentation.xml", &rel.target)?,
                slide_path(destination),
            ));
        }
        let types = ContentTypes::parse(&read_part(
            &mut zip,
            "[Content_Types].xml",
            None,
            remaining,
        )?)?;
        let shared = matching_template_parts(&mut zip, template, &types, remaining)?;
        let mut targets = BTreeMap::new();
        for (source, dest) in &selected {
            targets.entry(source.as_str()).or_insert(dest.as_str());
        }
        for (source, dest) in &selected {
            let mut graph = SlideGraph {
                zip: &mut zip,
                remaining,
                depth: 0,
                output: self,
                types: &types,
                known: shared
                    .iter()
                    .cloned()
                    .chain([(source.clone(), dest.clone())])
                    .collect(),
                targets: &targets,
                prefix: format!(
                    "reuse-{}",
                    dest.rsplit('/')
                        .next()
                        .unwrap_or("slide")
                        .trim_end_matches(".xml")
                ),
            };
            graph.copy(source, dest)?;
        }
        Ok(())
    }

    pub fn slide_exists(&self, n: usize) -> bool {
        self.parts.contains_key(&slide_path(n))
    }

    pub fn content_types(&self, xml: String) -> String {
        let overrides = self
            .types
            .iter()
            .map(|(name, mime)| {
                El::new("Override")
                    .attr("PartName", format!("/{name}"))
                    .attr("ContentType", mime)
                    .to_xml()
            })
            .collect::<String>();
        append_to(xml, "</Types>", &overrides)
    }

    pub fn presentation(&self, mut xml: String, rels: String) -> (String, String) {
        let mut master_ids = String::new();
        let mut added_rels = String::new();
        for (index, path) in self.masters.iter().enumerate() {
            let id = format!("rIdReuseMaster{}", index + 1);
            added_rels.push_str(&presentation_rel(&id, "slideMaster", path));
            master_ids.push_str(
                &El::new("p:sldMasterId")
                    .attr("r:id", id)
                    .attr("id", 0x9000_0000_u64 + index as u64)
                    .to_xml(),
            );
        }
        append_before(&mut xml, "</p:sldMasterIdLst>", &master_ids);
        if let Some(path) = &self.notes_master {
            let id = "rIdReuseNotesMaster";
            added_rels.push_str(&presentation_rel(id, "notesMaster", path));
            let list = El::new("p:notesMasterIdLst")
                .child(El::new("p:notesMasterId").attr("r:id", id))
                .to_xml();
            append_before(&mut xml, "<p:sldIdLst", &list);
        }
        (xml, append_to(rels, "</Relationships>", &added_rels))
    }
}

const MAX_REUSE_ZIP_ENTRIES: usize = 10_000;
const MAX_REUSE_OUTPUT_PARTS: usize = 10_000;

/// Reuse a preserved master/layout graph only when all its package parts match.
fn matching_template_parts(
    zip: &mut ZipArchive<impl Read + Seek>,
    template: Option<&TemplatePackage>,
    types: &ContentTypes,
    remaining: &mut u64,
) -> Result<Vec<(String, String)>, ImportError> {
    let Some(template) = template else {
        return Ok(Vec::new());
    };
    for entry in &template.preserved_entries {
        if zip
            .by_name(&entry.zip_path)
            .ok()
            .is_none_or(|part| part.size() != entry.bytes.len() as u64)
        {
            return Ok(Vec::new());
        }
        if read_part(
            zip,
            &entry.zip_path,
            types.for_part(&entry.zip_path),
            remaining,
        )? != entry.bytes
        {
            return Ok(Vec::new());
        }
    }
    Ok(template
        .preserved_entries
        .iter()
        .map(|entry| (entry.zip_path.clone(), entry.zip_path.clone()))
        .collect())
}

struct SlideGraph<'a, R: Read + Seek> {
    zip: &'a mut ZipArchive<R>,
    remaining: &'a mut u64,
    depth: usize,
    output: &'a mut ImportedSlides,
    types: &'a ContentTypes,
    known: BTreeMap<String, String>,
    targets: &'a BTreeMap<&'a str, &'a str>,
    prefix: String,
}

impl<R: Read + Seek> SlideGraph<'_, R> {
    fn copy(&mut self, source: &str, dest: &str) -> Result<(), ImportError> {
        if self.output.parts.len() >= MAX_REUSE_OUTPUT_PARTS {
            return Err(ImportError::new(format!(
                "imported slides exceed maximum of {MAX_REUSE_OUTPUT_PARTS} output parts"
            )));
        }
        let is_slide_part = source.starts_with("ppt/slides/");
        let mime = self.types.for_part(source);
        if mime.is_none() && !is_slide_part {
            return Err(ImportError::new(format!("untyped package part {source}")));
        }
        let mut blob = read_part(self.zip, source, mime, self.remaining)?;
        if self.output.masters.contains(dest) {
            blob = xml::offset_layout_ids(&blob, &mut self.output.layout_ids)?;
        }
        self.output.parts.insert(dest.into(), blob);
        if let Some(mime) = mime.filter(|_| !is_slide_part) {
            self.output.types.insert(dest.into(), mime.into());
        }
        let mut rels = read_relationships(self.zip, source, self.remaining)?;
        for rel in &mut rels {
            if !rel.external() {
                let old_target = resolve_target(source, &rel.target)?;
                let new_target = self.map_target(rel.kind_name(), &old_target)?;
                rel.target = relative_target(dest, &new_target);
            }
        }
        if !rels.is_empty() {
            self.output.parts.insert(
                relationships_path(dest),
                relationships_document(&rels).into_bytes(),
            );
        }
        Ok(())
    }

    fn map_target(&mut self, kind: &str, source: &str) -> Result<String, ImportError> {
        if let Some(target) = self.known.get(source) {
            return Ok(target.clone());
        }
        if kind == "slide" {
            return self
                .targets
                .get(source)
                .map(ToString::to_string)
                .ok_or_else(|| {
                    ImportError::new(format!(
                        "link to {source} requires importing that slide too"
                    ))
                });
        }
        let (directory, name) = source.rsplit_once('/').unwrap_or(("", source));
        let dest = if directory.is_empty() {
            format!("{}-{name}", self.prefix)
        } else {
            format!("{directory}/{}-{name}", self.prefix)
        };
        if kind == "slideMaster" {
            self.output.masters.insert(dest.clone());
        } else if kind == "notesMaster" && self.output.notes_master.is_none() {
            self.output.notes_master = Some(dest.clone());
        }
        self.known.insert(source.into(), dest.clone());
        let limit = presentlib_ir::security::limits().relationship_depth.min(64);
        if self.depth >= limit {
            return Err(ImportError::new(format!(
                "imported part graph nesting exceeds {limit}"
            )));
        }
        self.depth += 1;
        let result = self.copy(source, &dest);
        self.depth -= 1;
        result?;
        Ok(dest)
    }
}

fn presentation_rel(id: &str, kind: &str, path: &str) -> String {
    El::new("Relationship")
        .attr("Id", id)
        .attr("Type", format!("{REL_BASE}/{kind}"))
        .attr("Target", relative_target("ppt/presentation.xml", path))
        .to_xml()
}

fn append_before(xml: &mut String, before: &str, extra: &str) {
    if !extra.is_empty()
        && let Some(index) = xml.find(before)
    {
        xml.insert_str(index, extra);
    }
}

fn append_to(mut xml: String, before: &str, extra: &str) -> String {
    append_before(&mut xml, before, extra);
    xml
}

fn slide_path(number: usize) -> String {
    format!("ppt/slides/slide{number}.xml")
}

fn relationships_path(part: &str) -> String {
    if let Some((dir, name)) = part.rsplit_once('/') {
        format!("{dir}/_rels/{name}.rels")
    } else {
        format!("_rels/{part}.rels")
    }
}

fn read_relationships<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    part: &str,
    remaining: &mut u64,
) -> Result<Vec<Relationship>, ImportError> {
    let path = relationships_path(part);
    if zip.index_for_name(&path).is_none() {
        return Ok(Vec::new());
    }
    relationships(&read_part(zip, &path, None, remaining)?)
}

fn read_part<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    path: &str,
    mime: Option<&str>,
    remaining: &mut u64,
) -> Result<Vec<u8>, ImportError> {
    let file = zip
        .by_name(path)
        .map_err(|error| ImportError::new(format!("{path}: {error}")))?;
    let size = file.size();
    let bytes = presentlib_ir::security::read_zip_part(file, size, remaining)
        .map_err(|error| ImportError::new(format!("{path}: {error}")))?;
    if !presentlib_ir::security::validate_package_part_with_mime(path, mime, &bytes) {
        return Err(ImportError::new(format!(
            "{path}: unsafe package content (MIME type, XML, SVG, or relationships)"
        )));
    }
    Ok(bytes)
}

/// Resolve a relationship `target` against the directory of `part` into a package path.
///
/// Absolute targets (`/ppt/...`) ignore `part`; `.` and empty segments are dropped and `..`
/// pops one directory (an error if that would climb above the package root).
fn resolve_target(part: &str, target: &str) -> Result<String, ImportError> {
    let mut segments = Vec::new();
    if !target.starts_with('/')
        && let Some((parent, _)) = part.rsplit_once('/')
    {
        segments.extend(parent.split('/'));
    }
    for segment in target.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop().ok_or_else(|| {
                    ImportError::new(format!("invalid package target {target} in {part}"))
                })?;
            }
            _ => segments.push(segment),
        }
    }
    if segments.is_empty() {
        return Err(ImportError::new(format!("empty package target in {part}")));
    }
    Ok(segments.join("/"))
}

fn relative_target(part: &str, target: &str) -> String {
    let from: Vec<_> = part
        .rsplit_once('/')
        .map(|(parent, _)| parent.split('/').collect())
        .unwrap_or_default();
    let to: Vec<_> = target.split('/').collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    format!(
        "{}{}",
        "../".repeat(from.len() - common),
        to[common..].join("/")
    )
}
