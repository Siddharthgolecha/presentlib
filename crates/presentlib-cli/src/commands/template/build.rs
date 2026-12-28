//! `presentlib template build`: write the `<layout>` elements of a source deck as real slide
//! layouts, with placeholders, into a copy of a template.
//!
//! With `--base`, the layouts are added to the base template's masters and everything else in
//! the base (masters, theme, sample slides, media) is copied unchanged. Without it, the source
//! deck is the whole template: its theme, its layouts and its slides.

use std::collections::{BTreeSet, HashMap};
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use clap::Args;
use presentlib_ir::{Deck, TemplatePackage, TemplateTextStyle, security};
use presentlib_layout::{LayoutDeck, LayoutNode, LayoutOptions};
use presentlib_pptx::{DeclaredLayout, DeclaredLayouts};

use crate::pipeline::{CliResult, append_extra_css, has_errors, print_diagnostics};

const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const REL_LAYOUT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout";
const CT_LAYOUT: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml";
const CT_PRESENTATION: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml";
const CT_TEMPLATE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.template.main+xml";
/// The name of the layout presentlib writes as `slideLayout1` when a deck has no template.
const BUILT_IN_BLANK: &str = "Blank";
/// The smallest id a `<p:sldMasterId>` or `<p:sldLayoutId>` may have (ECMA-376 part 1, 19.2.1).
const FIRST_LAYOUT_ID: u64 = 2_147_483_648;

#[derive(Args)]
pub(crate) struct BuildArgs {
    /// The deck whose `<layout>` elements declare the layouts
    source: PathBuf,
    /// The template to extend. It is read, never written. Without it, the source deck is the
    /// whole template
    #[arg(long)]
    base: Option<PathBuf>,
    /// The file to write: `.potx` for a template, `.pptx` for a presentation
    #[arg(short, long)]
    output: PathBuf,
    /// Extra stylesheets applied after the source deck's own, such as a brand's theme tokens
    #[arg(long)]
    css: Vec<PathBuf>,
}

pub(crate) fn run(args: BuildArgs) -> CliResult<ExitCode> {
    refuse_overwrite(&args)?;
    let base_dir = args.source.parent();
    let mut deck = presentlib_parse::parse_deck_file_with_options(
        &args.source,
        &presentlib_parse::native_host_options(None),
    )?;
    append_extra_css(&mut deck, &args.css)?;
    if let Some(name) = &deck.template {
        return Err(format!(
            "{} sets template=\"{name}\"; pass the template to extend as --base instead",
            args.source.display()
        )
        .into());
    }
    if deck.layouts.is_empty() {
        return Err(format!("{} declares no <layout>", args.source.display()).into());
    }
    if args.base.is_none() {
        let mut seen = BTreeSet::new();
        if let Some(twice) = deck.layouts.iter().find(|l| !seen.insert(l.name.as_str())) {
            return Err(format!("two <layout> elements are named '{}'", twice.name).into());
        }
    }
    let (base_bytes, base_label) = match &args.base {
        Some(base) => (
            security::read_input(base).map_err(|e| format!("{}: {e}", base.display()))?,
            base.display().to_string(),
        ),
        None => {
            // The source deck is the template: build it as it is, then rewrite its layouts
            // against its own theme so their colours and fonts are theme references. A
            // <layout name="Blank"> takes the place of presentlib's built-in blank layout.
            let mut own = deck.clone();
            own.layouts.retain(|l| l.name != BUILT_IN_BLANK);
            for slide in &mut own.slides {
                if slide.layout.as_deref() == Some(BUILT_IN_BLANK) {
                    slide.layout = None;
                }
            }
            let laid = lay_out(&own, base_dir)?;
            (
                presentlib_pptx::render_pptx_bytes(&laid, base_dir)?,
                args.source.display().to_string(),
            )
        }
    };
    let base_tpl =
        presentlib_parse::parse_template(&base_bytes).map_err(|e| format!("{base_label}: {e}"))?;
    let mut declaring = deck;
    declaring.slides.clear();
    declaring.sections.clear();
    attach_base(&mut declaring, &base_tpl, &base_label)?;
    let mut laid = lay_out(&declaring, base_dir)?;
    if args.base.is_some() {
        for layout in &mut laid.layouts {
            inherit_unauthored(&mut layout.root);
        }
    }
    let declared = presentlib_pptx::render_declared_layouts(&laid, base_dir)?;

    let mut pkg = Package::read(&base_bytes)?;
    let added = if args.base.is_some() {
        pkg.append(&declared, &base_tpl)?
    } else {
        pkg.replace(&declared, &base_tpl)?
    };
    let policy = crate::pipeline::load_template_policy(&args.source)?;
    for (result, layout) in added.iter().zip(&declaring.layouts) {
        if let Some(reference) = layout.root.attrs.get("guidance-from") {
            pkg.copy_guidance(result, reference, &base_tpl, policy.as_ref())?;
        }
    }
    pkg.set_main_content_type(is_template_path(&args.output))?;
    pkg.check_relationships()?;
    let bytes = pkg.write()?;
    let written = presentlib_parse::parse_template(&bytes)
        .map_err(|e| format!("the extended template does not read back: {e}"))?;
    for layout in &added {
        if !written.layouts.iter().any(|l| l.zip_path == layout.path) {
            return Err(format!(
                "layout '{}' is missing from the written template",
                layout.name
            )
            .into());
        }
    }
    if let Some(parent) = args.output.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&args.output, &bytes)?;
    for layout in &added {
        println!(
            "{} layout '{}' ({}) under {}",
            layout.action, layout.name, layout.path, layout.master
        );
    }
    println!(
        "wrote {} ({} layouts, {} sample slides, sha256 {})",
        args.output.display(),
        written.layouts.len(),
        written.samples.len(),
        &written.sha256[..12]
    );
    Ok(ExitCode::SUCCESS)
}

fn refuse_overwrite(args: &BuildArgs) -> CliResult<()> {
    let same = |a: &Path, b: &Path| match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if let Some(base) = &args.base
        && same(base, &args.output)
    {
        return Err(format!(
            "-o {} is the base template; write the extended copy to another file",
            args.output.display()
        )
        .into());
    }
    if same(&args.source, &args.output) {
        return Err("-o names the source deck".into());
    }
    Ok(())
}

fn is_template_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("potx"))
}

/// Style and lay out `deck`, failing on errors.
fn lay_out(deck: &Deck, base_dir: Option<&Path>) -> CliResult<LayoutDeck> {
    let styled = presentlib_style::style_deck(deck);
    let laid = presentlib_layout::layout_deck_with(
        &styled,
        LayoutOptions {
            base_dir,
            ..Default::default()
        },
    );
    print_diagnostics(&laid.diagnostics);
    if has_errors(&laid.diagnostics) {
        return Err("the source deck has errors".into());
    }
    Ok(laid)
}

/// Give `deck` the base template, as `template=` would, so theme tokens become references to
/// the base's theme.
fn attach_base(deck: &mut Deck, tpl: &TemplatePackage, label: &str) -> CliResult<()> {
    if deck.size_explicit
        && ((deck.size.width_pt - tpl.width_pt).abs() > 0.5
            || (deck.size.height_pt - tpl.height_pt).abs() > 0.5)
    {
        return Err(format!(
            "the source deck is {} x {} pt but {label} is {} x {} pt; remove size= or match it",
            deck.size.width_pt, deck.size.height_pt, tpl.width_pt, tpl.height_pt
        )
        .into());
    }
    deck.size.width_pt = tpl.width_pt;
    deck.size.height_pt = tpl.height_pt;
    deck.template = Some(label.to_owned());
    deck.template_pkg = Some(Arc::new(tpl.clone()));
    Ok(())
}

/// Leave out of each declared placeholder the text properties the author did not write, so it
/// takes them from the base template's master.
fn inherit_unauthored(node: &mut LayoutNode) {
    if let Some(ph) = node.placeholder_match.as_mut() {
        let style = &node.style;
        let text = TemplateTextStyle {
            font_size_pt: Some(node.effective_font_size),
            bold: Some(style.font_weight.is_bold()),
            italic: Some(style.italic),
            font_family: Some(style.font_family.clone()),
            color: Some(style.color),
            align: Some(style.text_align),
            anchor: Some(style.vertical_align),
            line_spacing_pct: style
                .line_height_pt
                .is_none()
                .then(|| presentlib_ir::line_spacing::spc_pct_for_line_height(style.line_height)),
            line_spacing_pt: style.line_height_pt,
            ..TemplateTextStyle::default()
        };
        ph.levels = vec![text.clone(); 8];
        ph.text = text;
    }
    for child in &mut node.children {
        inherit_unauthored(child);
    }
}

/// A layout written to the package.
struct Added {
    action: &'static str,
    name: String,
    path: String,
    master: String,
}

/// The parts of a package, in order.
struct Package {
    parts: Vec<(String, Vec<u8>)>,
}

impl Package {
    fn read(bytes: &[u8]) -> CliResult<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
        let mut remaining = security::limits().zip_total_bytes;
        let mut parts = Vec::with_capacity(archive.len());
        for index in 0..archive.len() {
            let file = archive.by_index(index)?;
            if file.is_dir() {
                continue;
            }
            let name = file.name()?.into_owned();
            let size = file.size();
            let data = security::read_zip_part(file, size, &mut remaining)
                .map_err(|e| format!("{name}: {e}"))?;
            parts.push((name, data));
        }
        Ok(Self { parts })
    }

    fn write(&self) -> CliResult<Vec<u8>> {
        let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in &self.parts {
            zip.start_file(name.as_str(), options)?;
            zip.write_all(data)?;
        }
        Ok(zip.finish()?.into_inner())
    }

    fn get(&self, name: &str) -> Option<&[u8]> {
        self.parts
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, d)| d.as_slice())
    }

    fn text(&self, name: &str) -> CliResult<String> {
        let data = self
            .get(name)
            .ok_or_else(|| format!("the template has no {name}"))?;
        Ok(String::from_utf8(data.to_vec()).map_err(|_| format!("{name} is not UTF-8"))?)
    }

    fn set(&mut self, name: &str, data: Vec<u8>) {
        match self.parts.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = data,
            None => self.parts.push((name.to_owned(), data)),
        }
    }

    fn copy_guidance(
        &mut self,
        layout: &Added,
        reference: &str,
        base: &TemplatePackage,
        policy: Option<&presentlib_ir::TemplatePolicy>,
    ) -> CliResult<()> {
        let candidates = base.layout_candidates(reference);
        let [stock] = candidates.as_slice() else {
            return Err(format!(
                "layout '{}' names missing or ambiguous guidance-from '{}'",
                layout.name, reference
            )
            .into());
        };
        if stock.zip_path == layout.path {
            return Err(format!("layout '{}' cannot copy guidance from itself", stock.name).into());
        }
        let mut rules = base.layout_guidance(stock, policy);
        let mut xml = self.text(&layout.path)?;
        let doc = roxmltree::Document::parse(&xml)?;
        let slots: Vec<_> = doc
            .descendants()
            .filter(|node| node.has_tag_name((NS_P, "ph")))
            .collect();
        let remap = |binding: Option<&str>| {
            let old = stock.placeholder(binding?).ok()?;
            let kind = old.ph_type.as_deref().unwrap_or("obj");
            let mut matching = slots
                .iter()
                .filter(|slot| slot.attribute("type").unwrap_or("obj") == kind);
            let target = matching
                .clone()
                .find(|slot| slot.attribute("idx") == old.ph_idx.as_deref())
                .or_else(|| {
                    let first = matching.next()?;
                    matching.next().is_none().then_some(first)
                })?;
            Some(
                target
                    .attribute("idx")
                    .map_or_else(|| kind.to_owned(), |idx| format!("idx:{idx}")),
            )
        };
        for rule in &mut rules.slots {
            rule.binding = remap(rule.binding.as_deref());
        }
        for rule in &mut rules.conventions {
            if let Some(binding) = remap(rule.binding.as_deref()) {
                rule.binding = Some(binding);
            }
        }
        let json = serde_json::to_string(&rules)?;
        let escaped = presentlib_ir::text::xml_escape(&json);
        let uri = presentlib_ir::template::GUIDANCE_EXTENSION_URI;
        let extension = format!(
            r#"<p:extLst><p:ext uri="{uri}"><pl:guidance xmlns:pl="urn:presentlib:template-guidance:1">{escaped}</pl:guidance></p:ext></p:extLst>"#
        );
        let end = xml
            .rfind("</p:sldLayout>")
            .ok_or("missing layout end tag")?;
        xml.insert_str(end, &extension);
        self.set(&layout.path, xml.into_bytes());
        Ok(())
    }

    /// Add every declared layout to its master in the base template.
    fn append(
        &mut self,
        declared: &DeclaredLayouts,
        tpl: &TemplatePackage,
    ) -> CliResult<Vec<Added>> {
        let masters = self.masters(tpl)?;
        let first_number = self.max_layout_number() + 1;
        let first_id = self.max_layout_id(&masters)?.max(FIRST_LAYOUT_ID - 1) + 1;
        let mut names: HashMap<&str, BTreeSet<String>> = masters
            .iter()
            .map(|m| (m.path.as_str(), m.layout_names.iter().cloned().collect()))
            .collect();
        self.add_media(declared)?;
        let mut added = Vec::new();
        for (offset, layout) in declared.layouts.iter().enumerate() {
            let master = pick_master(&masters, layout)?;
            if !names
                .get_mut(master.path.as_str())
                .is_some_and(|set| set.insert(layout.name.clone()))
            {
                return Err(format!(
                    "master '{}' already has a layout named '{}'; give the <layout> another name",
                    master.label, layout.name
                )
                .into());
            }
            let number = first_number + offset;
            let path = format!("ppt/slideLayouts/slideLayout{number}.xml");
            let xml = assign_placeholder_indexes(&layout.xml, &master.conventions)
                .map_err(|e| format!("layout '{}': {e}", layout.name))?;
            let master_file = master.path.rsplit('/').next().unwrap_or_default();
            let rels = layout.rels_xml.replace(
                "\"../slideMasters/slideMaster1.xml\"",
                &format!("\"../slideMasters/{master_file}\""),
            );
            self.set(&path, xml.into_bytes());
            self.set(&rels_path(&path), rels.into_bytes());
            let r_id = self.add_relationship(
                &rels_path(&master.path),
                REL_LAYOUT,
                &format!("../slideLayouts/slideLayout{number}.xml"),
            )?;
            self.add_layout_id(&master.path, first_id + offset as u64, &r_id)?;
            self.add_override(&format!("/{path}"), CT_LAYOUT)?;
            added.push(Added {
                action: "added",
                name: layout.name.clone(),
                path,
                master: master.label.clone(),
            });
        }
        Ok(added)
    }

    /// Replace the layouts of a package presentlib built from the same source deck.
    fn replace(
        &mut self,
        declared: &DeclaredLayouts,
        tpl: &TemplatePackage,
    ) -> CliResult<Vec<Added>> {
        self.add_media(declared)?;
        let mut dropped_targets = Vec::new();
        let mut added = Vec::new();
        for layout in &declared.layouts {
            let Some(existing) = tpl.layouts.iter().find(|l| l.name == layout.name) else {
                return Err(format!(
                    "layout '{}' is missing from the built source deck",
                    layout.name
                )
                .into());
            };
            let path = existing.zip_path.clone();
            let rels = rels_path(&path);
            if let Ok(old) = self.text(&rels) {
                dropped_targets.extend(relationship_targets(&rels, &old)?);
            }
            let xml = assign_placeholder_indexes(&layout.xml, &HashMap::new())
                .map_err(|e| format!("layout '{}': {e}", layout.name))?;
            self.set(&path, xml.into_bytes());
            self.set(&rels, layout.rels_xml.clone().into_bytes());
            added.push(Added {
                action: "wrote",
                name: layout.name.clone(),
                path,
                master: "ppt/slideMasters/slideMaster1.xml".into(),
            });
        }
        // Media only the replaced layouts used are no longer referenced.
        let mut referenced = BTreeSet::new();
        for (name, data) in &self.parts {
            if name.ends_with(".rels") {
                referenced.extend(relationship_targets(name, std::str::from_utf8(data)?)?);
            }
        }
        self.parts.retain(|(name, _)| {
            !(name.starts_with("ppt/media/")
                && dropped_targets.contains(name)
                && !referenced.contains(name))
        });
        Ok(added)
    }

    fn add_media(&mut self, declared: &DeclaredLayouts) -> CliResult<()> {
        for (path, bytes) in &declared.media {
            if self.get(path).is_some() {
                return Err(format!("{path} already exists in the template").into());
            }
            let ext = path
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();
            self.add_default_type(&ext)?;
            self.set(path, bytes.clone());
        }
        Ok(())
    }

    /// The base's masters, in presentation order, with their layout names and idx conventions.
    fn masters(&self, tpl: &TemplatePackage) -> CliResult<Vec<Master>> {
        let pres = self.text("ppt/presentation.xml")?;
        let pres_rels = self.text("ppt/_rels/presentation.xml.rels")?;
        let targets = relationship_map("ppt/_rels/presentation.xml.rels", &pres_rels)?;
        let doc = roxmltree::Document::parse(&pres)?;
        let mut masters = Vec::new();
        for (number, id) in doc
            .descendants()
            .filter(|n| n.has_tag_name((NS_P, "sldMasterId")))
            .enumerate()
        {
            let Some(path) = id.attribute((NS_R, "id")).and_then(|r| targets.get(r)) else {
                continue;
            };
            let inspected_name = tpl
                .layouts
                .iter()
                .find(|layout| layout.master_path.as_ref() == Some(path))
                .map(|layout| super::brief::master_name(tpl, layout))
                .unwrap_or_else(|| format!("Master {}", number + 1));
            let mut master = Master {
                path: path.clone(),
                label: inspected_name.clone(),
                aliases: vec![(number + 1).to_string(), path.clone(), inspected_name],
                layout_names: Vec::new(),
                conventions: HashMap::new(),
            };
            let mut counts: HashMap<String, HashMap<String, usize>> = HashMap::new();
            for layout in &tpl.layouts {
                let rels = self.text(&rels_path(&layout.zip_path)).unwrap_or_default();
                let on_master = relationship_map(&rels_path(&layout.zip_path), &rels)?
                    .values()
                    .any(|t| t == path);
                if !on_master {
                    continue;
                }
                master.layout_names.push(layout.name.clone());
                for ph in &layout.placeholders {
                    if let Some(idx) = &ph.ph_idx {
                        let kind = ph.ph_type.clone().unwrap_or_else(|| "obj".into());
                        *counts
                            .entry(kind)
                            .or_default()
                            .entry(idx.clone())
                            .or_default() += 1;
                    }
                }
            }
            for (kind, by_idx) in counts {
                let mut ranked: Vec<(String, usize)> = by_idx.into_iter().collect();
                ranked.sort_by(|a, b| {
                    b.1.cmp(&a.1)
                        .then_with(|| numeric(&a.0).cmp(&numeric(&b.0)))
                });
                master
                    .conventions
                    .insert(kind, ranked.into_iter().map(|(idx, _)| idx).collect());
            }
            masters.push(master);
        }
        if masters.is_empty() {
            return Err("the template has no slide master".into());
        }
        Ok(masters)
    }

    fn max_layout_number(&self) -> usize {
        self.parts
            .iter()
            .filter_map(|(name, _)| {
                name.strip_prefix("ppt/slideLayouts/slideLayout")?
                    .strip_suffix(".xml")?
                    .parse::<usize>()
                    .ok()
            })
            .max()
            .unwrap_or(0)
    }

    /// The largest master or layout id; they share one id space.
    fn max_layout_id(&self, masters: &[Master]) -> CliResult<u64> {
        let mut max = 0;
        let pres = self.text("ppt/presentation.xml")?;
        let mut scan = |xml: &str, tag: &str| -> CliResult<()> {
            let doc = roxmltree::Document::parse(xml)?;
            for id in doc.descendants().filter(|n| n.has_tag_name((NS_P, tag))) {
                if let Some(value) = id.attribute("id").and_then(|v| v.parse::<u64>().ok()) {
                    max = max.max(value);
                }
            }
            Ok(())
        };
        scan(&pres, "sldMasterId")?;
        for master in masters {
            scan(&self.text(&master.path)?, "sldLayoutId")?;
        }
        Ok(max)
    }

    fn add_relationship(&mut self, rels: &str, rel_type: &str, target: &str) -> CliResult<String> {
        let xml = self.text(rels)?;
        let doc = roxmltree::Document::parse(&xml)?;
        let used: BTreeSet<&str> = doc
            .descendants()
            .filter_map(|n| n.attribute("Id"))
            .collect();
        let id = (1..)
            .map(|n| format!("rId{n}"))
            .find(|id| !used.contains(id.as_str()))
            .unwrap_or_default();
        let entry = format!(r#"<Relationship Id="{id}" Type="{rel_type}" Target="{target}"/>"#);
        self.set(
            rels,
            insert_before_close(&xml, "</Relationships>", &entry)?.into_bytes(),
        );
        Ok(id)
    }

    fn add_layout_id(&mut self, master: &str, id: u64, r_id: &str) -> CliResult<()> {
        let xml = self.text(master)?;
        let doc = roxmltree::Document::parse(&xml)?;
        let root = doc.root_element();
        let p = root.lookup_prefix(NS_P).unwrap_or("p");
        let r = root.lookup_prefix(NS_R).unwrap_or("r");
        let entry = format!(r#"<{p}:sldLayoutId id="{id}" {r}:id="{r_id}"/>"#);
        let list = root
            .children()
            .find(|n| n.has_tag_name((NS_P, "sldLayoutIdLst")));
        let patched = match list {
            Some(list) if xml[list.range()].ends_with("/>") => {
                let mut out = xml.clone();
                out.replace_range(
                    list.range(),
                    &format!("<{p}:sldLayoutIdLst>{entry}</{p}:sldLayoutIdLst>"),
                );
                out
            }
            Some(list) => {
                let close = format!("</{p}:sldLayoutIdLst>");
                let end = list.range().end - close.len();
                let mut out = xml.clone();
                out.insert_str(end, &entry);
                out
            }
            None => {
                // The list follows <p:clrMap>; everything after it in the schema comes later.
                let clr_map = root
                    .children()
                    .find(|n| n.has_tag_name((NS_P, "clrMap")))
                    .ok_or_else(|| format!("{master} has no <p:clrMap>"))?;
                let mut out = xml.clone();
                out.insert_str(
                    clr_map.range().end,
                    &format!("<{p}:sldLayoutIdLst>{entry}</{p}:sldLayoutIdLst>"),
                );
                out
            }
        };
        self.set(master, patched.into_bytes());
        Ok(())
    }

    fn add_override(&mut self, part: &str, content_type: &str) -> CliResult<()> {
        let xml = self.text("[Content_Types].xml")?;
        if xml.contains(&format!("PartName=\"{part}\"")) {
            return Ok(());
        }
        let entry = format!(r#"<Override PartName="{part}" ContentType="{content_type}"/>"#);
        let patched = insert_before_close(&xml, "</Types>", &entry)?;
        self.set("[Content_Types].xml", patched.into_bytes());
        Ok(())
    }

    fn add_default_type(&mut self, ext: &str) -> CliResult<()> {
        let xml = self.text("[Content_Types].xml")?;
        let doc = roxmltree::Document::parse(&xml)?;
        let known = doc.descendants().any(|n| {
            n.tag_name().name() == "Default"
                && n.attribute("Extension")
                    .is_some_and(|e| e.eq_ignore_ascii_case(ext))
        });
        if known {
            return Ok(());
        }
        let content_type = match ext {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "gif" => "image/gif",
            "svg" => "image/svg+xml",
            "bmp" => "image/bmp",
            "tif" | "tiff" => "image/tiff",
            "emf" => "image/x-emf",
            "wmf" => "image/x-wmf",
            "webp" => "image/webp",
            "mp3" => "audio/mpeg",
            "wav" => "audio/wav",
            "m4a" => "audio/mp4",
            "mp4" => "video/mp4",
            "vtt" => "text/vtt",
            _ => return Err(format!("layout media of type .{ext} is not supported").into()),
        };
        let entry = format!(r#"<Default Extension="{ext}" ContentType="{content_type}"/>"#);
        let patched = insert_before_close(&xml, "</Types>", &entry)?;
        self.set("[Content_Types].xml", patched.into_bytes());
        Ok(())
    }

    fn set_main_content_type(&mut self, template: bool) -> CliResult<()> {
        let xml = self.text("[Content_Types].xml")?;
        let (from, to) = if template {
            (CT_PRESENTATION, CT_TEMPLATE)
        } else {
            (CT_TEMPLATE, CT_PRESENTATION)
        };
        if !xml.contains(from) && !xml.contains(to) {
            return Err("[Content_Types].xml names no presentation part".into());
        }
        self.set("[Content_Types].xml", xml.replace(from, to).into_bytes());
        Ok(())
    }

    /// Every internal relationship of every part points at a part that exists.
    fn check_relationships(&self) -> CliResult<()> {
        let names: BTreeSet<&str> = self.parts.iter().map(|(n, _)| n.as_str()).collect();
        for (name, data) in &self.parts {
            if !name.ends_with(".rels") {
                continue;
            }
            for target in relationship_targets(name, std::str::from_utf8(data)?)? {
                if !names.contains(target.as_str()) {
                    return Err(format!("{name} points at {target}, which is missing").into());
                }
            }
        }
        Ok(())
    }
}

struct Master {
    path: String,
    /// The master name reported by template inspect.
    label: String,
    /// What `<layout master="...">` may say: the name, the part name or the 1-based number.
    aliases: Vec<String>,
    layout_names: Vec<String>,
    /// For each placeholder type (`obj` for content), the idx values its layouts use, most
    /// common first.
    conventions: HashMap<String, Vec<String>>,
}

fn pick_master<'a>(masters: &'a [Master], layout: &DeclaredLayout) -> CliResult<&'a Master> {
    let Some(wanted) = layout.master.as_deref() else {
        return Ok(&masters[0]);
    };
    masters
        .iter()
        .find(|m| {
            m.aliases
                .iter()
                .any(|a| a.eq_ignore_ascii_case(wanted.trim()))
        })
        .ok_or_else(|| {
            let known: Vec<String> = masters.iter().map(|m| format!("'{}'", m.label)).collect();
            format!(
                "layout '{}' names master '{wanted}', but the template's masters are {}",
                layout.name,
                known.join(", ")
            )
            .into()
        })
}

/// Give every placeholder that has no `idx` one: the idx the master's layouts use for that
/// type, so Change Layout carries content across, else PowerPoint's own numbering. PowerPoint
/// gives a slide's date, footer and slide number 10, 11 and 12, and content 1, 2 and up.
/// Also names placeholders the way PowerPoint does, when their name is only a tag.
fn assign_placeholder_indexes(
    xml: &str,
    conventions: &HashMap<String, Vec<String>>,
) -> Result<String, String> {
    let doc = roxmltree::Document::parse(xml).map_err(|e| e.to_string())?;
    let shapes: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name((NS_P, "sp")))
        .filter_map(|sp| {
            let nv = sp.children().find(|n| n.has_tag_name((NS_P, "nvSpPr")))?;
            let ph = nv
                .children()
                .find(|n| n.has_tag_name((NS_P, "nvPr")))?
                .children()
                .find(|n| n.has_tag_name((NS_P, "ph")))?;
            let c_nv_pr = nv.children().find(|n| n.has_tag_name((NS_P, "cNvPr")));
            Some((ph, c_nv_pr))
        })
        .collect();
    let mut used = BTreeSet::new();
    for (ph, _) in &shapes {
        if let Some(idx) = ph.attribute("idx")
            && !used.insert(idx.to_owned())
        {
            return Err(format!("two placeholders have idx {idx}"));
        }
    }
    let mut edits: Vec<(usize, usize, String)> = Vec::new();
    for (ph, c_nv_pr) in &shapes {
        let kind = ph.attribute("type").unwrap_or("obj");
        if ph.attribute("idx").is_none() && !matches!(kind, "title" | "ctrTitle") {
            let defaults: Vec<String> = match kind {
                "dt" => vec!["10".into()],
                "ftr" => vec!["11".into()],
                "sldNum" => vec!["12".into()],
                _ => Vec::new(),
            };
            let preferred = conventions.get(kind).cloned().unwrap_or_default();
            let idx = preferred
                .into_iter()
                .chain(defaults)
                .chain(
                    (1..)
                        .filter(|n| !(10..=12).contains(n))
                        .map(|n: u32| n.to_string()),
                )
                .find(|idx| !used.contains(idx))
                .unwrap_or_default();
            used.insert(idx.clone());
            let qname_end = ph.range().start
                + 1
                + xml[ph.range().start + 1..]
                    .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                    .unwrap_or(0);
            edits.push((qname_end, qname_end, format!(r#" idx="{idx}""#)));
        }
        if let Some(c_nv_pr) = c_nv_pr
            && let Some(name) = c_nv_pr.attribute("name")
            && is_tag_name(name)
            && let Some(attr) = c_nv_pr.attributes().find(|a| a.name() == "name")
        {
            let id = c_nv_pr.attribute("id").unwrap_or_default();
            let label = placeholder_label(kind);
            let range = attr.range_value();
            edits.push((range.start, range.end, format!("{label} {id}")));
        }
    }
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = xml.to_owned();
    for (start, end, text) in edits {
        out.replace_range(start..end, &text);
    }
    Ok(out)
}

fn is_tag_name(name: &str) -> bool {
    matches!(
        name,
        "h1" | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "p"
            | "ul"
            | "ol"
            | "bullets"
            | "text"
            | "box"
            | "div"
            | "span"
    )
}

fn placeholder_label(kind: &str) -> &'static str {
    match kind {
        "title" | "ctrTitle" => "Title",
        "subTitle" => "Subtitle",
        "body" => "Text Placeholder",
        "dt" => "Date Placeholder",
        "ftr" => "Footer Placeholder",
        "sldNum" => "Slide Number Placeholder",
        "pic" => "Picture Placeholder",
        "chart" => "Chart Placeholder",
        "tbl" => "Table Placeholder",
        "media" => "Media Placeholder",
        _ => "Content Placeholder",
    }
}

fn numeric(idx: &str) -> u64 {
    idx.parse().unwrap_or(u64::MAX)
}

fn rels_path(part: &str) -> String {
    match part.rsplit_once('/') {
        Some((dir, file)) => format!("{dir}/_rels/{file}.rels"),
        None => format!("_rels/{part}.rels"),
    }
}

/// The part a `.rels` file belongs to.
fn source_dir(rels: &str) -> String {
    let dir = rels.rsplit_once("/_rels/").map_or("", |(dir, _)| dir);
    if rels.starts_with("_rels/") {
        String::new()
    } else {
        dir.to_owned()
    }
}

/// `Id` to resolved zip path of every internal relationship.
fn relationship_map(rels: &str, xml: &str) -> CliResult<HashMap<String, String>> {
    if xml.is_empty() {
        return Ok(HashMap::new());
    }
    let doc = roxmltree::Document::parse(xml)?;
    let dir = source_dir(rels);
    Ok(doc
        .descendants()
        .filter(|n| n.tag_name().name() == "Relationship")
        .filter(|n| n.attribute("TargetMode") != Some("External"))
        .filter_map(|n| {
            Some((
                n.attribute("Id")?.to_owned(),
                resolve(&dir, n.attribute("Target")?),
            ))
        })
        .collect())
}

fn relationship_targets(rels: &str, xml: &str) -> CliResult<Vec<String>> {
    Ok(relationship_map(rels, xml)?.into_values().collect())
}

fn resolve(dir: &str, target: &str) -> String {
    if let Some(absolute) = target.strip_prefix('/') {
        return absolute.to_owned();
    }
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for piece in target.split('/') {
        match piece {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn insert_before_close(xml: &str, close: &str, entry: &str) -> CliResult<String> {
    let at = xml
        .rfind(close)
        .ok_or_else(|| format!("no {close} to add to"))?;
    let mut out = xml.to_owned();
    out.insert_str(at, entry);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relationship_targets_against_the_part() {
        assert_eq!(
            resolve("ppt/slideLayouts", "../slideMasters/slideMaster1.xml"),
            "ppt/slideMasters/slideMaster1.xml"
        );
        assert_eq!(source_dir("ppt/slides/_rels/slide1.xml.rels"), "ppt/slides");
        assert_eq!(source_dir("_rels/.rels"), "");
        assert_eq!(
            rels_path("ppt/slideLayouts/slideLayout3.xml"),
            "ppt/slideLayouts/_rels/slideLayout3.xml.rels"
        );
    }

    #[test]
    fn assigns_idx_by_the_master_conventions_then_powerpoint_defaults() {
        let xml = concat!(
            r#"<p:sldLayout xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:spTree>"#,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name="h1"/><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr></p:sp>"#,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="ul"/><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr></p:sp>"#,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="4" name="Mine"/><p:nvPr><p:ph/></p:nvPr></p:nvSpPr></p:sp>"#,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="5" name="p"/><p:nvPr><p:ph type="sldNum"/></p:nvPr></p:nvSpPr></p:sp>"#,
            r#"</p:spTree></p:sldLayout>"#,
        );
        let conventions = HashMap::from([("body".to_string(), vec!["13".to_string()])]);
        let out = assign_placeholder_indexes(xml, &conventions).unwrap();
        assert!(
            out.contains(r#"name="Title 2"/><p:nvPr><p:ph type="title"/>"#),
            "{out}"
        );
        assert!(
            out.contains(r#"name="Text Placeholder 3"/><p:nvPr><p:ph idx="13" type="body"/>"#),
            "{out}"
        );
        assert!(
            out.contains(r#"name="Mine"/><p:nvPr><p:ph idx="1"/>"#),
            "{out}"
        );
        assert!(out.contains(r#"<p:ph idx="12" type="sldNum"/>"#), "{out}");
    }

    #[test]
    fn refuses_two_placeholders_with_one_idx() {
        let xml = concat!(
            r#"<p:sldLayout xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main">"#,
            r#"<p:sp><p:nvSpPr><p:nvPr><p:ph idx="1"/></p:nvPr></p:nvSpPr></p:sp>"#,
            r#"<p:sp><p:nvSpPr><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr></p:sp>"#,
            r#"</p:sldLayout>"#,
        );
        assert!(assign_placeholder_indexes(xml, &HashMap::new()).is_err());
    }
}
