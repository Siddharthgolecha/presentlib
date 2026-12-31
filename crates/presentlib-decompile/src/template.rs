//! Carry native slide layouts and masters into an editable decompile project.

use std::sync::Arc;

use presentlib_ir::{TemplatePackage, Theme};
use presentlib_layout::LayoutDeck;

use crate::slide::{ElementPayload, ParsedElement, ParsedSlide};
use crate::{DecompileWarning, ExtractedAsset};

pub(crate) fn preserve(
    bytes: &[u8],
    slides: &mut [ParsedSlide],
    warnings: &mut Vec<DecompileWarning>,
) -> Option<ExtractedAsset> {
    if !slides
        .iter()
        .any(|slide| slide.has_inherited_artwork || has_placeholders(&slide.elements))
    {
        return None;
    }
    let template = match extract(bytes, slides) {
        Ok((asset, template)) => {
            warnings.retain(|warning| warning.ooxml_tag != "inherited artwork");
            Some((asset, template))
        }
        Err(message) => {
            warnings.push(DecompileWarning {
                slide: None,
                element: None,
                ooxml_tag: "slideLayout".into(),
                message: format!("native template could not be preserved: {message}"),
            });
            None
        }
    };
    for slide in slides {
        bind_placeholders(
            &mut slide.elements,
            slide.index + 1,
            slide.source_layout.as_deref(),
            template.as_ref().map(|(_, template)| template.as_ref()),
            warnings,
        );
    }
    template.map(|(asset, _)| asset)
}

fn has_placeholders(elements: &[ParsedElement]) -> bool {
    elements.iter().any(|element| {
        element.style.placeholder.is_some()
            || matches!(&element.payload, ElementPayload::Group { children } if has_placeholders(children))
    })
}

fn extract(
    bytes: &[u8],
    slides: &[ParsedSlide],
) -> Result<(ExtractedAsset, Arc<TemplatePackage>), String> {
    let template =
        Arc::new(presentlib_parse::parse_template(bytes).map_err(|error| error.to_string())?);
    if template.master_paths.is_empty()
        || slides.iter().any(|slide| {
            slide.source_layout.as_deref().is_none_or(|path| {
                !template
                    .layouts
                    .iter()
                    .any(|layout| layout.zip_path == path)
            })
        })
    {
        return Err("slide master or layout is missing".into());
    }
    // A reusable template contains the master and layout graph and its assets only.
    if template.preserved_entries.iter().any(|entry| {
        entry.zip_path.starts_with("ppt/slides/") || entry.zip_path.starts_with("ppt/notesSlides/")
    }) {
        return Err("an inherited part links to a source slide or its notes".into());
    }
    let mut theme = Theme::default_theme();
    template.apply_to_theme(&mut theme);
    let deck = LayoutDeck {
        title: Some("Recovered slide layouts".into()),
        metadata: Default::default(),
        sections: Vec::new(),
        custom_shows: Vec::new(),
        kiosk_mode: false,
        show_loop: false,
        loaded_fonts: Vec::new(),
        template_pkg: Some(Arc::clone(&template)),
        theme_overrides_template: false,
        no_template_fidelity: false,
        theme,
        width_pt: template.width_pt,
        height_pt: template.height_pt,
        layouts: Vec::new(),
        slides: Vec::new(),
        diagnostics: Vec::new(),
    };
    let bytes =
        presentlib_pptx::render_pptx_bytes(&deck, None).map_err(|error| error.to_string())?;
    Ok((
        ExtractedAsset {
            rel_path: "assets/template.pptx".into(),
            bytes,
        },
        template,
    ))
}

fn bind_placeholders(
    elements: &mut [ParsedElement],
    slide: usize,
    layout: Option<&str>,
    template: Option<&TemplatePackage>,
    warnings: &mut Vec<DecompileWarning>,
) {
    for element in elements {
        if let ElementPayload::Group { children } = &mut element.payload {
            bind_placeholders(children, slide, layout, template, warnings);
        }
        let Some(binding) = element.style.placeholder.take() else {
            continue;
        };
        let resolved = template.and_then(|package| package.find_placeholder(layout, &binding));
        let compatible = resolved.is_some_and(|ph| match ph.ph_type.as_deref() {
            Some("chart") => matches!(element.payload, ElementPayload::Chart(_)),
            Some("tbl") => matches!(element.payload, ElementPayload::Table(_)),
            Some("pic") => matches!(element.payload, ElementPayload::Image { .. }),
            Some("media") => matches!(element.payload, ElementPayload::Media { .. }),
            Some("ftr" | "hdr" | "dt" | "sldNum") => {
                matches!(element.payload, ElementPayload::Text(_))
            }
            _ => true,
        });
        if compatible {
            element.style.placeholder = Some(binding);
            element.style.authored_absolute = true;
        } else {
            warnings.push(DecompileWarning {
                slide: Some(slide),
                element: element.name.clone(),
                ooxml_tag: "p:ph".into(),
                message: format!("placeholder binding omitted ({binding})"),
            });
        }
    }
}
