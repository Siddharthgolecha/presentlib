//! OOXML `.pptx` ZIP package reader and relationship resolver.

use std::collections::HashMap;
use std::io::Cursor;

use presentlib_ir::units::EMU_PER_PT;
use presentlib_ir::{CustomShow, DeckMetadata, SlideSection};
use zip::ZipArchive;

use crate::DecompileError;
use crate::xml_util::XmlNode;

use presentlib_ir::security::{limits, read_zip_part};

#[derive(Debug, Clone)]
pub struct Relationship {
    pub rel_type: String,
    pub target: String,
    pub external: bool,
}

#[derive(Default)]
pub(crate) struct ZoomTargets {
    pub slides: HashMap<String, usize>,
    pub sections: HashMap<String, String>,
}

pub struct PptxPackage<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    remaining_bytes: u64,
    remaining_xml_nodes: usize,
    read_failure: Option<String>,
}

impl<'a> PptxPackage<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self, DecompileError> {
        let limits = limits();
        if bytes.len() as u64 > limits.input_bytes {
            return Err(DecompileError::InvalidPptx(
                "PPTX input byte limit exceeded".into(),
            ));
        }
        let mut archive = ZipArchive::new(Cursor::new(bytes))?;
        let max_entries = if presentlib_ir::security::allows_filesystem_assets() {
            10_000
        } else {
            4_096
        };
        if archive.len() > max_entries {
            return Err(DecompileError::InvalidPptx(format!(
                "ZIP entry count {} exceeds limit ({max_entries})",
                archive.len()
            )));
        }
        let mut total = 0_u64;
        for index in 0..archive.len() {
            let part = archive.by_index(index)?;
            let size = part.size();
            if size > limits.zip_part_bytes || size > limits.zip_total_bytes.saturating_sub(total) {
                return Err(DecompileError::InvalidPptx(format!(
                    "ZIP decompression limit exceeded at {}",
                    part.name()?
                )));
            }
            total += size;
        }
        Ok(Self {
            archive,
            remaining_bytes: limits.zip_total_bytes,
            remaining_xml_nodes: limits.template_nodes.saturating_mul(8),
            read_failure: None,
        })
    }

    pub fn read_bytes(&mut self, path: &str) -> Option<Vec<u8>> {
        let normalized = normalize_zip_path(path);
        if self.read_failure.is_some() {
            return None;
        }
        let file = self.archive.by_name(&normalized).ok()?;
        let size = file.size();
        match read_zip_part(file, size, &mut self.remaining_bytes) {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                self.read_failure = Some(format!("failed to read ZIP part {normalized}: {error}"));
                None
            }
        }
    }

    /// Surface a failed optional-part read rather than silently producing a partial deck.
    pub(crate) fn check_read_failure(&self) -> Result<(), DecompileError> {
        match &self.read_failure {
            Some(message) => Err(DecompileError::InvalidPptx(message.clone())),
            None => Ok(()),
        }
    }

    pub fn read_string(&mut self, path: &str) -> Option<String> {
        let bytes = self.read_bytes(path)?;
        String::from_utf8(bytes).ok()
    }

    pub fn read_xml(&mut self, path: &str) -> Result<Option<XmlNode>, DecompileError> {
        let Some(text) = self.read_string(path) else {
            return Ok(None);
        };
        let max_depth = limits().html_depth.clamp(1, 256);
        let mut remaining_document_nodes = limits().template_nodes;
        let mut aggregate_exhausted = false;
        let node = match crate::xml_util::parse_xml_with_budgets(
            &text,
            &mut remaining_document_nodes,
            Some(&mut self.remaining_xml_nodes),
            &mut aggregate_exhausted,
            max_depth,
        ) {
            Ok(node) => node,
            Err(message) => {
                if aggregate_exhausted {
                    self.read_failure = Some(format!("failed to parse ZIP part {path}: {message}"));
                }
                return Err(DecompileError::Xml {
                    part: path.to_string(),
                    message,
                });
            }
        };
        Ok(Some(node))
    }

    pub fn read_rels_for(&mut self, part_path: &str) -> HashMap<String, Relationship> {
        let rels_path = rels_path_for(part_path);
        let Ok(Some(root)) = self.read_xml(&rels_path) else {
            return HashMap::new();
        };
        let mut map = HashMap::new();
        for rel in root.children_named("Relationship") {
            let Some(id) = rel.attr("Id") else { continue };
            let rel_type = rel.attr("Type").unwrap_or("").to_string();
            let target = rel.attr("Target").unwrap_or("").to_string();
            let external = rel
                .attr("TargetMode")
                .is_some_and(|m| m.eq_ignore_ascii_case("External"));
            map.insert(
                id.to_string(),
                Relationship {
                    rel_type,
                    target,
                    external,
                },
            );
        }
        map
    }

    pub fn read_title(&mut self) -> Option<String> {
        let root = self.read_xml("docProps/core.xml").ok()??;
        let title = root.find_descendant("title")?.text_content();
        let trimmed = title.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }

    pub fn read_metadata(&mut self) -> DeckMetadata {
        let mut meta = DeckMetadata::default();
        if let Ok(Some(pres)) = self.read_xml("ppt/presentation.xml")
            && let Some(number) = pres
                .attr("firstSlideNum")
                .and_then(|value| value.parse::<u16>().ok())
                .filter(|&number| number != 1 && number <= 32_767)
        {
            meta.start_slide_number = Some(number);
        }
        if let Ok(Some(core)) = self.read_xml("docProps/core.xml") {
            let get = |tag: &str| {
                core.find_descendant(tag)
                    .map(|n| n.text_content().trim().to_string())
                    .filter(|s| !s.is_empty())
            };
            if let Some(c) = get("creator").filter(|c| c != "presentlib") {
                meta.author = Some(c);
            }
            meta.subject = get("subject");
            meta.description = get("description");
            meta.keywords = get("keywords");
        }
        if let Ok(Some(app)) = self.read_xml("docProps/app.xml")
            && let Some(comp) = app
                .find_descendant("Company")
                .map(|n| n.text_content().trim().to_string())
                .filter(|s| !s.is_empty())
        {
            meta.company = Some(comp);
        }
        meta
    }

    pub fn read_sections(&mut self) -> Vec<SlideSection> {
        let Ok(Some(pres)) = self.read_xml("ppt/presentation.xml") else {
            return Vec::new();
        };
        let mut id_to_idx: HashMap<String, usize> = HashMap::new();
        if let Some(sld_id_lst) = pres.child("sldIdLst") {
            for (idx, sld_id) in sld_id_lst.children_named("sldId").enumerate() {
                if let Some(id) = sld_id.attr("id") {
                    id_to_idx.insert(id.to_string(), idx);
                }
            }
        }
        let Some(sec_lst) = pres.find_descendant("sectionLst") else {
            return Vec::new();
        };
        let mut sections = Vec::new();
        for sec in sec_lst.children_named("section") {
            let name = sec
                .attr("name")
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("Section")
                .to_string();
            let mut indices = Vec::new();
            if let Some(lst) = sec.child("sldIdLst") {
                for sld_id in lst.children_named("sldId") {
                    if let Some(id) = sld_id.attr("id")
                        && let Some(&idx) = id_to_idx.get(id)
                    {
                        indices.push(idx);
                    }
                }
            }
            if let (Some(&min_idx), Some(&max_idx)) = (indices.iter().min(), indices.iter().max()) {
                sections.push(SlideSection {
                    name,
                    start_slide: min_idx,
                    slide_count: max_idx - min_idx + 1,
                });
            }
        }
        sections
    }

    pub fn read_custom_shows(&mut self) -> (Vec<CustomShow>, HashMap<usize, String>) {
        let Ok(Some(pres)) = self.read_xml("ppt/presentation.xml") else {
            return (Vec::new(), HashMap::new());
        };
        let rels = self.read_rels_for("ppt/presentation.xml");
        let id_to_index: HashMap<String, usize> = pres
            .child("sldIdLst")
            .into_iter()
            .flat_map(|list| list.children_named("sldId"))
            .enumerate()
            .filter_map(|(index, slide)| {
                let rel = rels.get(slide.attr("r:id")?)?;
                Some((
                    resolve_rel_target("ppt/presentation.xml", &rel.target),
                    index,
                ))
            })
            .collect();
        let Some(list) = pres.find_descendant("custShowLst") else {
            return (Vec::new(), HashMap::new());
        };
        let names = list
            .children_named("custShow")
            .filter_map(|show| {
                show.child("sldLst")?;
                Some((
                    show.attr("id")?.parse().ok()?,
                    show.attr("name")?.to_owned(),
                ))
            })
            .collect();
        let shows = list
            .children_named("custShow")
            .filter_map(|show| {
                let name = show.attr("name")?.to_owned();
                let slides = show
                    .child("sldLst")?
                    .children_named("sld")
                    .filter_map(|slide| {
                        let rel = rels.get(slide.attr("r:id")?)?;
                        let path = resolve_rel_target("ppt/presentation.xml", &rel.target);
                        id_to_index.get(&path).copied()
                    })
                    .collect();
                Some(CustomShow { name, slides })
            })
            .collect();
        (shows, names)
    }

    /// Read kiosk and loop behavior from the presentation properties part, when present.
    pub fn read_show_settings(&mut self) -> Result<(bool, bool), DecompileError> {
        let rels = self.read_rels_for("ppt/presentation.xml");
        let Some(path) = rels
            .values()
            .find(|rel| !rel.external && rel.rel_type.ends_with("/presProps"))
            .map(|rel| resolve_rel_target("ppt/presentation.xml", &rel.target))
        else {
            return Ok((false, false));
        };
        let Some(properties) = self.read_xml(&path)? else {
            return Ok((false, false));
        };
        let Some(show) = properties.find_descendant("showPr") else {
            return Ok((false, false));
        };
        let show_loop = matches!(show.attr("loop"), Some("1" | "true"));
        let kiosk_mode = show.child("kiosk").is_some();
        Ok((kiosk_mode, show_loop))
    }

    pub(crate) fn read_zoom_targets(
        &mut self,
        paths: &[String],
        sections: &[SlideSection],
    ) -> ZoomTargets {
        let Ok(Some(pres)) = self.read_xml("ppt/presentation.xml") else {
            return ZoomTargets::default();
        };
        let rels = self.read_rels_for("ppt/presentation.xml");
        let indices: HashMap<_, _> = paths
            .iter()
            .enumerate()
            .map(|(index, path)| (path.as_str(), index + 1))
            .collect();
        let slides = pres
            .child("sldIdLst")
            .into_iter()
            .flat_map(|list| list.children_named("sldId"))
            .filter_map(|slide| {
                let rel = rels.get(slide.attr("r:id")?).filter(|rel| !rel.external)?;
                let path = resolve_rel_target("ppt/presentation.xml", &rel.target);
                Some((slide.attr("id")?.to_owned(), *indices.get(path.as_str())?))
            })
            .collect();
        let sections = pres
            .find_descendant("sectionLst")
            .into_iter()
            .flat_map(|list| list.children_named("section"))
            .filter_map(|section| {
                let name = section.attr("name")?.trim();
                (sections
                    .iter()
                    .filter(|item| item.name.eq_ignore_ascii_case(name))
                    .count()
                    == 1)
                    .then_some((section.attr("id")?.to_ascii_lowercase(), name.to_owned()))
            })
            .collect();
        ZoomTargets { slides, sections }
    }

    /// Returns `(slide_width_pt, slide_height_pt, ordered_slide_paths)`.
    pub fn read_presentation_info(&mut self) -> Result<(f32, f32, Vec<String>), DecompileError> {
        const MAX_SLIDE_PATHS: usize = 1_000;
        let pres = self
            .read_xml("ppt/presentation.xml")?
            .ok_or_else(|| DecompileError::InvalidPptx("missing ppt/presentation.xml".into()))?;
        let rels = self.read_rels_for("ppt/presentation.xml");

        let (width_pt, height_pt) = pres
            .child("sldSz")
            .and_then(|sz| {
                let cx = sz.attr_i64("cx")? as f32 / EMU_PER_PT;
                let cy = sz.attr_i64("cy")? as f32 / EMU_PER_PT;
                Some((cx, cy))
            })
            .unwrap_or((960.0, 540.0));

        let mut slide_paths = Vec::new();
        if let Some(sld_id_lst) = pres.child("sldIdLst") {
            for sld_id in sld_id_lst.children_named("sldId") {
                if let Some(rid) = sld_id.attr("r:id").or_else(|| sld_id.attr_local("id"))
                    && let Some(rel) = rels.get(rid)
                {
                    if slide_paths.len() >= MAX_SLIDE_PATHS {
                        return Err(DecompileError::InvalidPptx(format!(
                            "presentation exceeds maximum of {MAX_SLIDE_PATHS} slides"
                        )));
                    }
                    slide_paths.push(resolve_rel_target("ppt/presentation.xml", &rel.target));
                }
            }
        }

        // Fallback if sldIdLst had unusual rId attributes
        if slide_paths.is_empty() {
            let mut found: Vec<(u32, String)> = Vec::new();
            for i in 0..self.archive.len() {
                if let Ok(file) = self.archive.by_index(i) {
                    let name = file.name()?.into_owned();
                    if let Some(rest) = name.strip_prefix("ppt/slides/slide")
                        && let Some(num_str) = rest.strip_suffix(".xml")
                        && let Ok(num) = num_str.parse::<u32>()
                    {
                        found.push((num, name));
                    }
                }
            }
            found.sort_by_key(|(n, _)| *n);
            slide_paths = found
                .into_iter()
                .take(MAX_SLIDE_PATHS)
                .map(|(_, p)| p)
                .collect();
        }

        Ok((width_pt, height_pt, slide_paths))
    }
}

pub fn rels_path_for(part_path: &str) -> String {
    let norm = normalize_zip_path(part_path);
    match norm.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{norm}.rels"),
    }
}

pub fn resolve_rel_target(base_part: &str, target: &str) -> String {
    if target.starts_with('/') {
        return normalize_zip_path(target);
    }
    let base_dir = base_part.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
    let combined = if base_dir.is_empty() {
        target.to_string()
    } else {
        format!("{base_dir}/{target}")
    };
    normalize_zip_path(&combined)
}

pub fn normalize_zip_path(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.trim_start_matches('/').split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn aggregate_read_budget_is_enforced_and_reported() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("part.xml", options).unwrap();
        writer.write_all(b"abcdef").unwrap();
        let bytes = writer.finish().unwrap().into_inner();

        let mut package = PptxPackage::open(&bytes).unwrap();
        package.remaining_bytes = 5;
        assert!(package.read_bytes("part.xml").is_none());
        assert!(package.check_read_failure().is_err());
    }

    #[test]
    fn aggregate_xml_node_budget_spans_package_parts() {
        let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default();
        for path in ["one.xml", "two.xml", "three.xml", "four.xml"] {
            writer.start_file(path, options).unwrap();
            writer.write_all(b"<r/>").unwrap();
        }
        let bytes = writer.finish().unwrap().into_inner();

        let mut package = PptxPackage::open(&bytes).unwrap();
        package.remaining_xml_nodes = 2;
        assert!(package.read_xml("one.xml").unwrap().is_some());
        assert!(package.read_xml("two.xml").unwrap().is_some());
        assert!(package.read_xml("three.xml").is_err());
        assert!(package.read_xml("four.xml").unwrap().is_none());
        assert!(package.check_read_failure().is_err());
    }
}
