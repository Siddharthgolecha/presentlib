//! Per-slide SVG rendering state and slide assembly.

use cosmic_text::FontSystem;
use presentlib_ir::{AssetSource, Theme};
use presentlib_layout::{LayoutNode, LayoutSlide, LayoutTemplate, LoadedFont};

use crate::SvgOptions;
use crate::escape::{FontCss, base64_encode, image_href, svg_escape};
use crate::paint::{preserve_aspect_ratio, svg_fill};

/// Slide position within the deck, used by slide-number and slide-count text fields.
#[derive(Clone, Copy)]
pub(crate) struct SlideCtx {
    pub slide_num: usize,
    pub slide_count: usize,
}

/// Mutable state threaded through the rendering of one slide.
pub(crate) struct SvgRenderer<'a> {
    pub(crate) sctx: SlideCtx,
    pub(crate) theme: &'a Theme,
    pub(crate) font_system: &'a mut FontSystem,
    pub(crate) opts: &'a SvgOptions,
    pub(crate) fonts: Option<presentlib_fonts::FontCatalog>,
    /// `<defs>` content (gradients, clip paths, markers).
    pub(crate) defs: String,
    /// Counter used to mint unique ids for entries in `defs`.
    pub(crate) def_counter: usize,
    /// Slide body markup.
    pub(crate) out: String,
    pub(crate) zoom: Option<&'a crate::zoom::ZoomPreviews<'a>>,
    pub(crate) motion: Option<crate::playback::Capture>,
    pub(crate) animation_scene: bool,
    pub(crate) animated_targets: std::collections::HashMap<*const LayoutNode, u32>,
    pub(crate) animated_backgrounds: std::collections::HashSet<u32>,
    pub(crate) active_animation: bool,
    pub(crate) initially_hidden: std::collections::HashSet<*const LayoutNode>,
    pub(crate) text_builds: std::collections::BTreeSet<u32>,
    pub(crate) split_text: bool,
    pub(crate) byte_limit: usize,
    /// Soft wraps found while rendering, collected only for [`crate::text_wraps`].
    pub(crate) wraps: Option<Vec<crate::TextWrap>>,
}

impl<'a> SvgRenderer<'a> {
    fn new(
        sctx: SlideCtx,
        theme: &'a Theme,
        font_system: &'a mut FontSystem,
        opts: &'a SvgOptions,
        byte_limit: usize,
    ) -> Self {
        let fonts = opts
            .font_resolver
            .is_none()
            .then(|| presentlib_fonts::FontCatalog::from_font_system(font_system));
        Self {
            sctx,
            theme,
            font_system,
            opts,
            fonts,
            defs: String::new(),
            def_counter: 0,
            out: String::new(),
            zoom: None,
            motion: None,
            animation_scene: false,
            animated_targets: Default::default(),
            animated_backgrounds: Default::default(),
            active_animation: false,
            initially_hidden: Default::default(),
            text_builds: Default::default(),
            split_text: false,
            byte_limit,
            wraps: None,
        }
    }

    pub(crate) fn within_byte_limit(&self) -> bool {
        self.out.len().saturating_add(self.defs.len()) <= self.byte_limit
    }

    /// Escaped `href` for a project image: a `data:` URI when an asset provider is set.
    pub(crate) fn href(&self, src: &str) -> String {
        image_href(src, self.opts.asset_source())
    }

    /// How this render prints and shapes font families.
    pub(crate) fn font_css(&self) -> FontCss<'a> {
        FontCss {
            resolver: self.opts.font_resolver.as_deref(),
        }
    }

    fn emit_children(&mut self, children: &[LayoutNode]) {
        let mut ordered: Vec<&LayoutNode> = children.iter().collect();
        ordered.sort_by_key(|c| c.style.z_index);
        for child in ordered {
            if !self.within_byte_limit() {
                break;
            }
            self.emit_node(child);
        }
    }
}

pub(crate) struct RenderSlideInputs<'a> {
    pub slide: &'a LayoutSlide,
    pub slide_count: usize,
    pub layout_tpl: Option<&'a LayoutTemplate>,
    pub theme: &'a Theme,
    pub loaded_fonts: &'a [LoadedFont],
    pub opts: &'a SvgOptions,
    pub zoom: Option<&'a crate::zoom::ZoomPreviews<'a>>,
}

fn css_string_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\0' | '\n' | '\r' | '\x0c' => out.push(' '),
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '"' => out.push_str("\\\""),
            _ => out.push(ch),
        }
    }
    out
}

/// `@font-face` rules embedding every loaded font, as a `<style>` block for `<defs>`.
fn font_face_style(loaded_fonts: &[LoadedFont]) -> String {
    let mut style_block = String::from("    <style>\n");
    for f in loaded_fonts {
        let mime = if f.ext == "otf" {
            "font/otf"
        } else {
            "font/ttf"
        };
        let format = if f.ext == "otf" {
            "opentype"
        } else {
            "truetype"
        };
        let style = if f.italic { "italic" } else { "normal" };
        let b64 = base64_encode(&f.bytes);
        style_block.push_str(&format!(
            "      @font-face {{ font-family: '{}'; src: url('data:{mime};base64,{b64}') format('{format}'); font-weight: {}; font-style: {style}; }}\n",
            svg_escape(&css_string_escape(&f.family)),
            f.weight.numeric(),
        ));
    }
    style_block.push_str("    </style>\n");
    style_block
}

impl SvgRenderer<'_> {
    /// Slide background fill (the layout template's, else the slide's) and background image.
    fn emit_slide_background(&mut self, inputs: &RenderSlideInputs<'_>) {
        let slide = inputs.slide;
        let bg_opt = inputs
            .layout_tpl
            .and_then(|l| l.root.style.background.as_ref())
            .or(slide.root.style.background.as_ref());
        if let Some(bg) = bg_opt {
            let fill = svg_fill(bg, &mut self.defs, &mut self.def_counter);
            self.out.push_str(&format!(
                "  <rect x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" fill=\"{}\"/>\n",
                slide.width_pt, slide.height_pt, fill
            ));
        }
        if let Some(bg_img) = slide
            .root
            .style
            .background_image
            .as_ref()
            .filter(|b| !b.src.is_empty())
        {
            self.out.push_str(&format!(
                "  <image x=\"0\" y=\"0\" width=\"{}\" height=\"{}\" href=\"{}\" preserveAspectRatio=\"{}\"/>\n",
                slide.width_pt,
                slide.height_pt,
                self.href(&bg_img.src),
                preserve_aspect_ratio(bg_img.fit)
            ));
        }
    }
}

pub(crate) fn render_slide(inputs: &RenderSlideInputs<'_>, font_system: &mut FontSystem) -> String {
    render_slide_bounded(inputs, font_system, usize::MAX).expect("unbounded slide SVG render")
}

pub(crate) fn render_slide_bounded(
    inputs: &RenderSlideInputs<'_>,
    font_system: &mut FontSystem,
    byte_limit: usize,
) -> Result<String, &'static str> {
    let svg = if inputs.slide.root.node.attrs.contains_key("pptx") {
        render_reused_slide(inputs.slide, inputs.opts.asset_source())
    } else {
        let layers = render_slide_with_layers(inputs, font_system, false, byte_limit);
        if layers.defs.len().saturating_add(layers.body.len()) > byte_limit {
            return Err(crate::SVG_BYTE_LIMIT);
        }
        layers.svg(&layers.body)
    };
    if svg.len() > byte_limit {
        return Err(crate::SVG_BYTE_LIMIT);
    }
    Ok(svg)
}

/// Render a slide's own objects (no background or layout) and return the text that wrapped.
pub(crate) fn collect_text_wraps(
    inputs: &RenderSlideInputs<'_>,
    font_system: &mut FontSystem,
) -> Vec<crate::TextWrap> {
    if inputs.slide.root.node.attrs.contains_key("pptx") {
        return Vec::new();
    }
    let slide = inputs.slide;
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count: inputs.slide_count,
    };
    let mut r = SvgRenderer::new(sctx, inputs.theme, font_system, inputs.opts, usize::MAX);
    r.wraps = Some(Vec::new());
    r.emit_children(&slide.root.children);
    r.wraps.unwrap_or_default()
}

pub(crate) fn render_slide_with_layers(
    inputs: &RenderSlideInputs<'_>,
    font_system: &mut FontSystem,
    capture_motion: bool,
    byte_limit: usize,
) -> crate::playback::RenderedLayers {
    render_layers(inputs, font_system, capture_motion, false, byte_limit)
}

pub(crate) fn render_animation_scene(
    inputs: &RenderSlideInputs<'_>,
    fonts: &mut FontSystem,
    byte_limit: usize,
) -> crate::playback::RenderedLayers {
    render_layers(inputs, fonts, true, true, byte_limit)
}

fn render_layers(
    inputs: &RenderSlideInputs<'_>,
    font_system: &mut FontSystem,
    capture_motion: bool,
    animate: bool,
    byte_limit: usize,
) -> crate::playback::RenderedLayers {
    let slide = inputs.slide;
    let sctx = SlideCtx {
        slide_num: slide.index + 1,
        slide_count: inputs.slide_count,
    };
    let mut r = SvgRenderer::new(sctx, inputs.theme, font_system, inputs.opts, byte_limit);
    r.zoom = inputs.zoom;

    if !inputs.loaded_fonts.is_empty() {
        r.defs.push_str(&font_face_style(inputs.loaded_fonts));
    }
    r.motion = capture_motion.then(crate::playback::Capture::default);
    r.animation_scene = animate;
    if inputs.opts.initial_animation_state && !animate {
        use presentlib_ir::animation::{PresetClass, preset_for};
        use std::collections::HashMap;
        let mut visibility = HashMap::new();
        for effect in slide.animations.effects() {
            if let Some(preset) = preset_for(&effect.authored)
                && matches!(preset.class, PresetClass::Entrance | PresetClass::Exit)
                && effect.authored.background != Some(true)
            {
                visibility.entry(effect.target).or_insert(preset.class);
            }
        }
        r.initially_hidden = presentlib_layout::animation::target_nodes(&slide.root)
            .into_iter()
            .filter(|(key, _)| visibility.get(key) == Some(&PresetClass::Entrance))
            .map(|(_, node)| node as *const LayoutNode)
            .collect();
    }
    if animate {
        r.animated_backgrounds = slide
            .animations
            .effects()
            .filter_map(|effect| {
                (effect.authored.background == Some(true)).then_some(effect.target)
            })
            .collect();
        r.text_builds = slide
            .animations
            .effects()
            .filter_map(|effect| {
                matches!(effect.authored.build.as_deref(), Some("word" | "character"))
                    .then_some(effect.target)
            })
            .collect();
        r.animated_targets = presentlib_layout::animation::target_nodes(&slide.root)
            .into_iter()
            .filter(|(key, _)| slide.animations.targets.contains_key(key))
            .map(|(key, node)| (node as *const LayoutNode, key))
            .collect();
    }
    if animate {
        r.out.push_str("<g data-pl-background=\"true\">");
    }
    r.emit_slide_background(inputs);
    if animate {
        r.out.push_str("</g>");
    }
    let background_end = r.out.len();
    if let Some(tpl) = inputs.layout_tpl {
        // A slide shows its layout's artwork, not the prompts of the layout's placeholders.
        match without_placeholders(&tpl.root.children) {
            Some(artwork) => r.emit_children(&artwork),
            None => r.emit_children(&tpl.root.children),
        }
    }
    r.emit_children(&slide.root.children);

    let mut capture = r.motion.unwrap_or_default();
    capture.background_end = background_end;
    crate::playback::RenderedLayers {
        width: slide.width_pt,
        height: slide.height_pt,
        defs: r.defs,
        body: r.out,
        capture,
    }
}

/// `nodes` without the placeholders an HTML `<layout>` declares, or `None` when it declares none.
fn without_placeholders(nodes: &[LayoutNode]) -> Option<Vec<LayoutNode>> {
    fn has_placeholder(nodes: &[LayoutNode]) -> bool {
        nodes
            .iter()
            .any(|n| n.placeholder_match.is_some() || has_placeholder(&n.children))
    }
    fn strip(nodes: &[LayoutNode]) -> Vec<LayoutNode> {
        nodes
            .iter()
            .filter(|n| n.placeholder_match.is_none())
            .map(|n| {
                let mut copy = n.clone();
                copy.children = strip(&n.children);
                copy
            })
            .collect()
    }
    has_placeholder(nodes).then(|| strip(nodes))
}

fn render_reused_slide(slide: &LayoutSlide, assets: AssetSource<'_>) -> String {
    let (w, h) = (slide.width_pt, slide.height_pt);
    let mut out = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\">"
    );
    let preview = slide
        .root
        .node
        .attrs
        .get("preview")
        .and_then(|path| assets.image_data_url(path));
    if let Some(preview) = preview {
        out.push_str(&format!(
            "<image width=\"{w}\" height=\"{h}\" preserveAspectRatio=\"xMidYMid meet\" href=\"{}\"/>",
            svg_escape(&preview),
        ));
    } else {
        let name = svg_escape(slide.name.as_deref().unwrap_or("Imported PowerPoint slide"));
        let mid_y = h * 0.5;
        out.push_str(&format!(
            "<rect width=\"{w}\" height=\"{h}\" fill=\"#f3f4f6\"/><text x=\"50%\" y=\"{mid_y}\" text-anchor=\"middle\" font-size=\"18\" fill=\"#334155\">{name} — preview unavailable</text>"
        ));
    }
    out.push_str("</svg>");
    out
}
