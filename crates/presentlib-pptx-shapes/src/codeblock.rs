//! Native PowerPoint `<codeblock>` emitter (rounded card, optional title bar, line highlights,
//! line numbers, and per-token syntax-colored monospace runs).

use crate::text_body::{body_pr, line_spacing};
use presentlib_ir::Color;
use presentlib_ir::highlight::{CodePalette, CodeToken, TokenKind, highlight_code};
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_layout::LayoutNode;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    Insets, RECT_GEOM, color_xml, effect_xml, fill_xml, fill_xml_for_rect, line_xml, no_fill_xml,
    node_name, prst_geom_xml, solid_line_xml, sp_xml,
};
use presentlib_style::Background;
use presentlib_xml::El;

const TITLE_BAR_HEIGHT_PT: f32 = 24.0;
const HIGHLIGHT_INSET_X_PT: f32 = 2.0;

pub struct CodeBlockParams<'a> {
    pub code: &'a str,
    pub lang: Option<&'a str>,
    pub line_numbers: bool,
    pub highlight_lines: &'a [usize],
    pub title: Option<&'a str>,
    pub code_theme: Option<&'a str>,
}

fn rect_xfrm_xml(x: f32, y: f32, width: f32, height: f32) -> String {
    El::new("a:xfrm")
        .child(
            El::new("a:off")
                .attr("x", pt_to_emu(x))
                .attr("y", pt_to_emu(y)),
        )
        .child(
            El::new("a:ext")
                .attr("cx", pt_to_emu(width.max(1.0)))
                .attr("cy", pt_to_emu(height.max(1.0))),
        )
        .to_xml()
}

/// Font, size, colour and emphasis of one code text run.
struct RunStyle<'a> {
    font_family: &'a str,
    font_size_pt: f32,
    color: Color,
    opacity: f32,
    bold: bool,
    italic: bool,
}

fn code_run_el(text: &str, style: &RunStyle<'_>) -> El {
    El::new("a:r")
        .child(
            El::new("a:rPr")
                .attr("lang", "en-US")
                .attr("sz", pt_to_hundredths(style.font_size_pt))
                .attr("b", u8::from(style.bold))
                .attr("i", u8::from(style.italic))
                .attr("dirty", 0)
                .child(El::new("a:solidFill").raw(color_xml(style.color, style.opacity)))
                .child(El::new("a:latin").attr("typeface", style.font_family)),
        )
        .child(El::new("a:t").attr("xml:space", "preserve").text(text))
}

/// Vertical layout shared by the highlight bands and the code text box.
struct CodeGeometry {
    title_h: f32,
    line_h: f32,
    code_top: f32,
}

/// The highlighted (1-based) lines among `line_count` code lines, and where they sit.
struct HighlightBands<'a> {
    highlight_lines: &'a [usize],
    line_count: usize,
    geom: &'a CodeGeometry,
}

/// The tokenized code lines and how they are presented in the text box.
struct CodeText<'a, 'b> {
    lines: &'a [Vec<CodeToken<'b>>],
    line_numbers: bool,
    title_h: f32,
}

pub fn emit_codeblock(em: &mut SlideEmitter<'_>, ln: &LayoutNode, params: &CodeBlockParams<'_>) {
    let palette = CodePalette::for_theme(em.theme, params.code_theme);

    emit_card(em, ln, &palette);
    let title_h = params
        .title
        .map_or(0.0, |title| emit_title_bar(em, ln, &palette, title));

    let lines = highlight_code(params.code, params.lang);
    let geom = CodeGeometry {
        title_h,
        line_h: ln.effective_font_size * ln.style.line_height,
        code_top: ln.rect.y + title_h + ln.style.padding.top,
    };
    let bands = HighlightBands {
        highlight_lines: params.highlight_lines,
        line_count: lines.len(),
        geom: &geom,
    };
    emit_highlight_bands(em, ln, &palette, &bands);
    let text = CodeText {
        lines: &lines,
        line_numbers: params.line_numbers,
        title_h: geom.title_h,
    };
    emit_code_text(em, ln, &palette, &text);
}

/// Rounded card background and border.
fn emit_card(em: &mut SlideEmitter<'_>, ln: &LayoutNode, palette: &CodePalette) {
    let r = ln.rect;
    let radius = ln.style.border_radius.max(0.0);

    let card_id = em.alloc_id();
    let card_fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml_for_rect(bg, ln.style.opacity, Some(r)))
        .unwrap_or_else(|| fill_xml(&Background::Solid(palette.bg), ln.style.opacity));
    let card_line = if ln.style.border_authored
        || (ln.style.border_width > 0.0 && ln.style.border_color.is_some())
    {
        line_xml(&ln.style)
    } else {
        solid_line_xml(0.75, palette.border, ln.style.opacity)
    };
    let card_geom = if radius > 0.0 {
        prst_geom_xml("roundRect", radius, r.width, r.height)
    } else {
        RECT_GEOM.to_string()
    };
    let card_sp_pr = format!(
        "{xfrm}{card_geom}{card_fill}{card_line}{eff}",
        xfrm = rect_xfrm_xml(r.x, r.y, r.width, r.height),
        eff = effect_xml(&ln.style),
    );
    em.out.push_str(&sp_xml(
        card_id,
        &ln.node.morph_id().map_or_else(
            || node_name(ln, "codeblock").to_owned(),
            |id| format!("!!{id}"),
        ),
        false,
        &card_sp_pr,
        "",
    ));
}

/// Title bar across the top of the card. Returns its height.
fn code_part_name(ln: &LayoutNode, part: &str) -> String {
    ln.node.morph_id().or(ln.node.id.as_deref()).map_or_else(
        || format!("codeblock-{part}"),
        |id| format!("!!{id}-{part}"),
    )
}

fn emit_title_bar(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    palette: &CodePalette,
    title: &str,
) -> f32 {
    let r = ln.rect;
    let tid = em.alloc_id();
    let h = TITLE_BAR_HEIGHT_PT.min(r.height);
    let t_fill = fill_xml(&Background::Solid(palette.title_bg), ln.style.opacity);
    let t_line = if ln.style.border_authored {
        El::new("a:ln").child(El::new("a:noFill")).to_xml()
    } else {
        solid_line_xml(0.75, palette.border, ln.style.opacity)
    };
    let t_sp_pr = format!(
        "{xfrm}{RECT_GEOM}{t_fill}{t_line}",
        xfrm = rect_xfrm_xml(r.x, r.y, r.width, h),
    );
    let t_insets = Insets {
        left: pt_to_emu(ln.style.padding.left),
        right: pt_to_emu(ln.style.padding.right),
        top: 0,
        bottom: 0,
    };
    let t_body = El::new("p:txBody")
        .child(body_pr("square", t_insets, "ctr"))
        .child(El::new("a:lstStyle"))
        .child(
            El::new("a:p")
                .child(El::new("a:pPr").attr("algn", "l"))
                .child(code_run_el(
                    title,
                    &RunStyle {
                        font_family: &ln.style.font_family,
                        font_size_pt: 10.0,
                        color: palette.title_text,
                        opacity: ln.style.opacity,
                        bold: true,
                        italic: false,
                    },
                )),
        )
        .to_xml();
    em.out.push_str(&sp_xml(
        tid,
        &code_part_name(ln, "title"),
        true,
        &t_sp_pr,
        &t_body,
    ));
    h
}

/// Background bands behind the highlighted (1-based) lines that fit inside the card.
fn emit_highlight_bands(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    palette: &CodePalette,
    bands: &HighlightBands<'_>,
) {
    let r = ln.rect;
    let geom = bands.geom;
    let band_x = r.x + HIGHLIGHT_INSET_X_PT;
    let band_w = (r.width - HIGHLIGHT_INSET_X_PT * 2.0).max(1.0);

    for idx in 0..bands.line_count {
        let line_no = idx + 1;
        if !bands.highlight_lines.contains(&line_no) {
            continue;
        }
        let band_y = geom.code_top + (idx as f32) * geom.line_h;
        if band_y + geom.line_h <= r.y + r.height + 1.0 {
            let hid = em.alloc_id();
            let h_fill = fill_xml(&Background::Solid(palette.highlight_bg), ln.style.opacity);
            let h_sp_pr = format!(
                "{xfrm}{RECT_GEOM}{h_fill}<a:ln><a:noFill/></a:ln>",
                xfrm = rect_xfrm_xml(band_x, band_y, band_w, geom.line_h),
            );
            em.out.push_str(&sp_xml(
                hid,
                &code_part_name(ln, &format!("highlight-{line_no}")),
                false,
                &h_sp_pr,
                "",
            ));
        }
    }
}

/// Editable text box holding one paragraph per code line.
fn emit_code_text(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    palette: &CodePalette,
    text: &CodeText<'_, '_>,
) {
    let CodeText {
        lines,
        line_numbers,
        title_h,
    } = *text;
    let r = ln.rect;
    let text_id = em.alloc_id();
    let code_box_h = (r.height - title_h).max(1.0);
    let text_sp_pr = format!(
        "{xfrm}{RECT_GEOM}{fill}<a:ln><a:noFill/></a:ln>",
        xfrm = rect_xfrm_xml(r.x, r.y + title_h, r.width, code_box_h),
        fill = no_fill_xml(),
    );

    let num_digits = lines.len().max(1).to_string().len().max(2);
    let mut tx_body = El::new("p:txBody")
        .child(body_pr("square", Insets::of(&ln.style), "t"))
        .child(El::new("a:lstStyle"));

    for (idx, tokens) in lines.iter().enumerate() {
        let mut p = El::new("a:p").child(
            El::new("a:pPr")
                .attr("algn", "l")
                .child(line_spacing(ln.style.line_height)),
        );
        if line_numbers {
            p = p.child(line_number_run(ln, palette, idx + 1, num_digits));
        }
        p = append_token_runs(p, ln, palette, tokens);
        tx_body = tx_body.child(p);
    }

    em.out.push_str(&sp_xml(
        text_id,
        &code_part_name(ln, "text"),
        true,
        &text_sp_pr,
        &tx_body.to_xml(),
    ));
}

fn line_number_run(ln: &LayoutNode, palette: &CodePalette, number: usize, width: usize) -> El {
    let num_str = format!("{number:>width$}  ");
    code_run_el(
        &num_str,
        &RunStyle {
            font_family: &ln.style.font_family,
            font_size_pt: ln.effective_font_size,
            color: palette.line_num,
            opacity: ln.style.opacity,
            bold: false,
            italic: false,
        },
    )
}

/// Adds one coloured run per token, or an empty-paragraph marker for a blank line.
fn append_token_runs(
    mut p: El,
    ln: &LayoutNode,
    palette: &CodePalette,
    tokens: &[CodeToken<'_>],
) -> El {
    if tokens.is_empty() {
        return p.child(
            El::new("a:endParaRPr")
                .attr("lang", "en-US")
                .attr("sz", pt_to_hundredths(ln.effective_font_size)),
        );
    }
    for tok in tokens {
        p = p.child(code_run_el(
            tok.text,
            &RunStyle {
                font_family: &ln.style.font_family,
                font_size_pt: ln.effective_font_size,
                color: palette.color_for(tok.kind),
                opacity: ln.style.opacity,
                bold: tok.kind == TokenKind::Keyword,
                italic: tok.kind == TokenKind::Comment,
            },
        ));
    }
    p
}
