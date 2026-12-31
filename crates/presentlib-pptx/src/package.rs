//! ZIP package assembly for the `.pptx` archive.

use std::collections::HashSet;
use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use presentlib_ir::{CustomShow, DeckMetadata, SlideSection, TemplatePackage};
use presentlib_layout::LoadedFont;

use crate::PptxError;
use crate::ooxml;
use crate::reuse::ImportedSlides;
use crate::slide::{RenderedPart, RenderedSlide};
use presentlib_pptx_core::parts::PackageParts;

const TABLE_STYLES_PATH: &str = "ppt/tableStyles.xml";

/// Everything that goes into the archive, already rendered.
pub(crate) struct PackageContents<'a> {
    pub imported: &'a ImportedSlides,
    pub title: &'a str,
    pub metadata: &'a DeckMetadata,
    pub sections: &'a [SlideSection],
    pub custom_shows: &'a [CustomShow],
    pub kiosk_mode: bool,
    pub show_loop: bool,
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
    written: HashSet<String>,
}

impl PackageWriter {
    fn new() -> Self {
        Self {
            zip: ZipWriter::new(Cursor::new(Vec::new())),
            opts: SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated),
            written: HashSet::new(),
        }
    }

    fn add_str(&mut self, path: &str, content: &str) -> Result<(), PptxError> {
        self.add_bytes(path, content.as_bytes())
    }

    fn add_bytes(&mut self, path: &str, content: &[u8]) -> Result<(), PptxError> {
        // A collision is not a safe deduplication opportunity: relationships may
        // refer to different source parts with the same name.
        if !self.written.insert(path.to_owned()) {
            return Err(PptxError::DuplicatePart(path.to_owned()));
        }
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
    let image_exts: Vec<String> = c.parts.media().iter().map(|m| m.ext.clone()).collect();

    let chartex_indices = chartex_chart_numbers(c.parts);
    pkg.add_str(
        "[Content_Types].xml",
        &c.imported
            .content_types(ooxml::content_types_xml(&ooxml::ContentTypesParams {
                slide_count,
                layout_count,
                chart_count: c.parts.charts.len(),
                chartex_indices: &chartex_indices,
                chart_drawing_indices: &c
                    .parts
                    .charts
                    .iter()
                    .enumerate()
                    .filter_map(|(index, chart)| chart.drawing_xml.is_some().then_some(index + 1))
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
    let (pres_xml, pres_rels_xml) = ooxml::presentation_bundle_xml(&ooxml::PresentationParams {
        slide_count,
        first_slide_num: c.metadata.start_slide_number.unwrap_or(1),
        width_pt: c.width_pt,
        height_pt: c.height_pt,
        sections: c.sections,
        custom_shows: c.custom_shows,
        embeddable_fonts: &embeddable_fonts,
        template: c.template,
    });
    let (pres_xml, pres_rels_xml) = c.imported.presentation(pres_xml, pres_rels_xml);
    pkg.add_str("ppt/presentation.xml", &pres_xml)?;
    pkg.add_str("ppt/_rels/presentation.xml.rels", &pres_rels_xml)?;
    pkg.add_str(
        "ppt/presProps.xml",
        &ooxml::pres_props_xml(c.kiosk_mode, c.show_loop),
    )?;
    pkg.add_str("ppt/viewProps.xml", &ooxml::view_props_xml())?;

    for (i, font) in embeddable_fonts.iter().enumerate() {
        pkg.add_bytes(
            &format!("ppt/fonts/font{}.fntdata", i + 1),
            &crate::eot::fntdata(&font.bytes),
        )?;
    }

    match c.template {
        Some(tpl) => write_template_entries(pkg, tpl),
        None => write_builtin_master(pkg, c.theme, layout_count),
    }
}

/// Template parts are copied verbatim; a default table-style list is added if it lacks one.
fn write_template_entries(
    pkg: &mut PackageWriter,
    template: &TemplatePackage,
) -> Result<(), PptxError> {
    if let Some(part) = presentlib_ir::security::invalid_template_part(
        &template.preserved_entries,
        &template.extra_default_types,
        &template.extra_override_types,
    ) {
        return Err(PptxError::SlideImport(format!(
            "{part}: unsafe package content or relationships"
        )));
    }
    for entry in &template.preserved_entries {
        pkg.add_bytes(&entry.zip_path, &entry.bytes)?;
    }
    let has_table_styles = template
        .preserved_entries
        .iter()
        .any(|entry| entry.zip_path == TABLE_STYLES_PATH);
    if !has_table_styles {
        pkg.add_str(TABLE_STYLES_PATH, &ooxml::table_styles_xml())?;
    }
    Ok(())
}

/// Table styles, theme and master generated by presentlib when no template is supplied.
fn write_builtin_master(
    pkg: &mut PackageWriter,
    theme: &presentlib_ir::Theme,
    layout_count: usize,
) -> Result<(), PptxError> {
    pkg.add_str(TABLE_STYLES_PATH, &ooxml::table_styles_xml())?;
    pkg.add_str("ppt/theme/theme1.xml", &ooxml::theme_xml(theme))?;
    pkg.add_str(
        "ppt/slideMasters/slideMaster1.xml",
        &ooxml::slide_master_xml_with_layouts(layout_count),
    )?;
    pkg.add_str(
        "ppt/slideMasters/_rels/slideMaster1.xml.rels",
        &ooxml::slide_master_rels_xml_with_layouts(layout_count),
    )
}

/// 1-based numbers of the charts that are native ChartEx parts (they carry style/colour parts).
fn chartex_chart_numbers(parts: &PackageParts) -> Vec<usize> {
    parts
        .charts
        .iter()
        .enumerate()
        .filter_map(|(i, chart)| chart.chartex_styles.as_ref().map(|_| i + 1))
        .collect()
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
        if let Some(drawing) = &chart.drawing_xml {
            pkg.add_str(&format!("ppt/charts/drawing{}.xml", index + 1), drawing)?;
        }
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
        if let Some(rels) = &d.data_rels_xml {
            pkg.add_str(&format!("ppt/diagrams/_rels/data{n}.xml.rels"), rels)?;
        }
    }
    Ok(())
}

/// Embedded chart workbooks and images.
fn write_binary_parts(pkg: &mut PackageWriter, parts: &PackageParts) -> Result<(), PptxError> {
    for chart in &parts.charts {
        pkg.add_bytes(&chart.xlsx_zip_path, &chart.xlsx_bytes)?;
    }
    for m in parts.media() {
        pkg.add_bytes(&m.zip_path, &m.bytes)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_duplicate_parts_instead_of_silently_discarding_content() {
        let mut writer = PackageWriter::new();
        writer.add_bytes("ppt/media/image1.png", b"first").unwrap();
        let error = writer
            .add_bytes("ppt/media/image1.png", b"second")
            .unwrap_err();
        assert!(matches!(
            error,
            PptxError::DuplicatePart(path) if path == "ppt/media/image1.png"
        ));
    }

    #[test]
    fn distinct_parts_remain_independently_addressable() {
        use std::io::Read;
        let mut writer = PackageWriter::new();
        writer.add_bytes("ppt/media/image1.png", b"first").unwrap();
        writer.add_bytes("ppt/media/image2.png", b"second").unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(writer.finish().unwrap())).unwrap();
        assert_eq!(zip.len(), 2);
        let mut data = Vec::new();
        zip.by_name("ppt/media/image2.png")
            .unwrap()
            .read_to_end(&mut data)
            .unwrap();
        assert_eq!(data, b"second");
    }
}
