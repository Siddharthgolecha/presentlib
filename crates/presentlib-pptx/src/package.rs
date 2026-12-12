//! ZIP package assembly for the `.pptx` archive.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use presentlib_ir::{DeckMetadata, SlideSection, TemplatePackage};
use presentlib_layout::LoadedFont;

use crate::PptxError;
use crate::ooxml;
use crate::reuse::ImportedSlides;
use crate::slide::{RenderedPart, RenderedSlide};
use presentlib_pptx_core::parts::PackageParts;

/// Everything that goes into the archive, already rendered.
pub(crate) struct PackageContents<'a> {
    pub imported: &'a ImportedSlides,
    pub title: &'a str,
    pub metadata: &'a DeckMetadata,
    pub sections: &'a [SlideSection],
    pub loaded_fonts: &'a [LoadedFont],
    pub template: Option<&'a TemplatePackage>,
    pub theme: &'a presentlib_ir::Theme,
    pub width_pt: f32,
    pub height_pt: f32,
    pub layouts: &'a [RenderedPart],
    pub slides: &'a [RenderedSlide],
    pub parts: &'a PackageParts,
}

struct PackageWriter {
    zip: ZipWriter<Cursor<Vec<u8>>>,
    opts: SimpleFileOptions,
}

impl PackageWriter {
    fn new() -> Self {
        Self {
            zip: ZipWriter::new(Cursor::new(Vec::new())),
            opts: SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
        }
    }

    fn add_str(&mut self, path: &str, content: &str) -> Result<(), PptxError> {
        self.add_bytes(path, content.as_bytes())
    }

    fn add_bytes(&mut self, path: &str, content: &[u8]) -> Result<(), PptxError> {
        self.zip.start_file(path, self.opts)?;
        self.zip.write_all(content)?;
        Ok(())
    }

    fn finish(self) -> Result<Vec<u8>, PptxError> {
        Ok(self.zip.finish()?.into_inner())
    }
}

pub(crate) fn write_package(contents: &PackageContents<'_>) -> Result<Vec<u8>, PptxError> {
    let mut pkg = PackageWriter::new();
    write_package_skeleton(&mut pkg, contents)?;
    write_layouts_and_slides(&mut pkg, contents)?;
    write_charts_and_diagrams(&mut pkg, contents.parts)?;
    write_binary_parts(&mut pkg, contents.parts)?;
    for (path, bytes) in &contents.imported.parts {
        pkg.add_bytes(path, bytes)?;
    }
    pkg.finish()
}

/// Content types, document properties, presentation, theme and master.
fn write_package_skeleton(
    pkg: &mut PackageWriter,
    c: &PackageContents<'_>,
) -> Result<(), PptxError> {
    let slide_count = c.slides.len();
    let layout_count = 1 + c.layouts.len();
    let note_slide_nums: Vec<usize> = c
        .slides
        .iter()
        .enumerate()
        .filter_map(|(i, s)| s.notes.as_ref().map(|_| i + 1))
        .collect();
    let embeddable_fonts: Vec<&LoadedFont> = c
        .loaded_fonts
        .iter()
        .filter(|f| f.embed && matches!(f.ext.as_str(), "ttf" | "otf"))
        .collect();
    let image_exts: Vec<String> = c.parts.media.iter().map(|m| m.ext.clone()).collect();

    pkg.add_str(
        "[Content_Types].xml",
        &c.imported
            .content_types(ooxml::content_types_xml(&ooxml::ContentTypesParams {
                slide_count,
                layout_count,
                chart_count: c.parts.charts.len(),
                chartex_indices: &c
                    .parts
                    .charts
                    .iter()
                    .enumerate()
                    .filter_map(|(i, p)| p.chartex_styles.as_ref().map(|_| i + 1))
                    .collect::<Vec<_>>(),
                diagram_count: c.parts.diagrams.len(),
                note_slide_nums: &note_slide_nums,
                image_exts: &image_exts,
                has_fonts: !embeddable_fonts.is_empty(),
                template: c.template,
            })),
    )?;
    pkg.add_str("_rels/.rels", &ooxml::root_rels_xml())?;
    pkg.add_str(
        "docProps/core.xml",
        &ooxml::core_props_xml(c.title, c.metadata),
    )?;
    pkg.add_str(
        "docProps/app.xml",
        &ooxml::app_props_xml(slide_count, c.metadata),
    )?;
    let (pres_xml, pres_rels_xml) = ooxml::presentation_bundle_xml(
        slide_count,
        c.width_pt,
        c.height_pt,
        c.sections,
        &embeddable_fonts,
        c.template,
    );
    let (pres_xml, pres_rels_xml) = c.imported.presentation(pres_xml, pres_rels_xml);
    pkg.add_str("ppt/presentation.xml", &pres_xml)?;
    pkg.add_str("ppt/_rels/presentation.xml.rels", &pres_rels_xml)?;
    pkg.add_str("ppt/presProps.xml", &ooxml::pres_props_xml())?;
    pkg.add_str("ppt/viewProps.xml", &ooxml::view_props_xml())?;

    for (i, font) in embeddable_fonts.iter().enumerate() {
        pkg.add_bytes(&format!("ppt/fonts/font{}.fntdata", i + 1), &font.bytes)?;
    }

    if let Some(tpl) = c.template {
        let mut has_table_styles = false;
        for entry in &tpl.preserved_entries {
            if entry.zip_path == "ppt/tableStyles.xml" {
                has_table_styles = true;
            }
            pkg.add_bytes(&entry.zip_path, &entry.bytes)?;
        }
        if !has_table_styles {
            pkg.add_str("ppt/tableStyles.xml", &ooxml::table_styles_xml())?;
        }
    } else {
        pkg.add_str("ppt/tableStyles.xml", &ooxml::table_styles_xml())?;
        pkg.add_str("ppt/theme/theme1.xml", &ooxml::theme_xml(c.theme))?;
        pkg.add_str(
            "ppt/slideMasters/slideMaster1.xml",
            &ooxml::slide_master_xml_with_layouts(layout_count),
        )?;
        pkg.add_str(
            "ppt/slideMasters/_rels/slideMaster1.xml.rels",
            &ooxml::slide_master_rels_xml_with_layouts(layout_count),
        )?;
    }
    Ok(())
}

fn write_layouts_and_slides(
    pkg: &mut PackageWriter,
    c: &PackageContents<'_>,
) -> Result<(), PptxError> {
    if c.template.is_none() {
        pkg.add_str(
            "ppt/slideLayouts/slideLayout1.xml",
            &ooxml::slide_layout_xml(),
        )?;
        pkg.add_str(
            "ppt/slideLayouts/_rels/slideLayout1.xml.rels",
            &ooxml::slide_layout_rels_xml(),
        )?;
        for (idx, layout) in c.layouts.iter().enumerate() {
            let n = idx + 2;
            pkg.add_str(&format!("ppt/slideLayouts/slideLayout{n}.xml"), &layout.xml)?;
            pkg.add_str(
                &format!("ppt/slideLayouts/_rels/slideLayout{n}.xml.rels"),
                &layout.rels_xml,
            )?;
        }
    }
    for (idx, slide) in c.slides.iter().enumerate() {
        let n = idx + 1;
        if c.imported.slide_exists(n) {
            continue;
        }
        pkg.add_str(&format!("ppt/slides/slide{n}.xml"), &slide.part.xml)?;
        pkg.add_str(
            &format!("ppt/slides/_rels/slide{n}.xml.rels"),
            &slide.part.rels_xml,
        )?;
        if let Some(notes) = &slide.notes {
            pkg.add_str(&format!("ppt/notesSlides/notesSlide{n}.xml"), &notes.xml)?;
            pkg.add_str(
                &format!("ppt/notesSlides/_rels/notesSlide{n}.xml.rels"),
                &notes.rels_xml,
            )?;
        }
    }
    Ok(())
}

fn write_charts_and_diagrams(
    pkg: &mut PackageWriter,
    parts: &PackageParts,
) -> Result<(), PptxError> {
    for (index, chart) in parts.charts.iter().enumerate() {
        pkg.add_str(&chart.zip_path, &chart.xml)?;
        pkg.add_str(&chart.rels_zip_path, &chart.rels_xml)?;
        if let Some((style, colors)) = &chart.chartex_styles {
            let n = index + 1;
            pkg.add_str(&format!("ppt/charts/style{n}.xml"), style)?;
            pkg.add_str(&format!("ppt/charts/colors{n}.xml"), colors)?;
        }
    }
    for d in &parts.diagrams {
        let n = d.index;
        pkg.add_str(&format!("ppt/diagrams/data{n}.xml"), &d.data_xml)?;
        pkg.add_str(&format!("ppt/diagrams/layout{n}.xml"), &d.layout_xml)?;
        pkg.add_str(&format!("ppt/diagrams/colors{n}.xml"), &d.colors_xml)?;
        pkg.add_str(
            &format!("ppt/diagrams/quickStyle{n}.xml"),
            &d.quick_style_xml,
        )?;
        pkg.add_str(&format!("ppt/diagrams/drawing{n}.xml"), &d.drawing_xml)?;
        if let Some(rels) = &d.drawing_rels_xml {
            pkg.add_str(&format!("ppt/diagrams/_rels/drawing{n}.xml.rels"), rels)?;
        }
    }
    Ok(())
}

/// Embedded chart workbooks and images.
fn write_binary_parts(pkg: &mut PackageWriter, parts: &PackageParts) -> Result<(), PptxError> {
    for chart in &parts.charts {
        pkg.add_bytes(&chart.xlsx_zip_path, &chart.xlsx_bytes)?;
    }
    for m in &parts.media {
        pkg.add_bytes(&m.zip_path, &m.bytes)?;
    }
    Ok(())
}
