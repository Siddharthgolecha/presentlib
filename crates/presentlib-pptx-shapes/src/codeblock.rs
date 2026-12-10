//! Native PowerPoint `<codeblock>` emitter (rounded card, optional title bar, line highlights,
//! line numbers, and per-token syntax-colored monospace runs).

use presentlib_ir::Color;
use presentlib_ir::highlight::{CodePalette, TokenKind, highlight_code};
use presentlib_ir::units::{pt_to_emu, pt_to_hundredths};
use presentlib_layout::LayoutNode;
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::{
    Insets, RECT_GEOM, color_xml, effect_xml, fill_xml, line_xml, no_fill_xml, node_name,
    prst_geom_xml, solid_line_xml, sp_xml,
};
use presentlib_pptx_text::{body_pr, line_spacing};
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

fn code_run_el(
    text: &str,
    font_family: &str,
    font_size_pt: f32,
    color: Color,
    opacity: f32,
    bold: bool,
    italic: bool,
) -> El {
    El::new("a:r")
        .child(
            El::new("a:rPr")
                .attr("lang", "en-US")
                .attr("sz", pt_to_hundredths(font_size_pt))
                .attr("b", u8::from(bold))
                .attr("i", u8::from(italic))
                .attr("dirty", 0)
                .child(El::new("a:solidFill").raw(color_xml(color, opacity)))
                .child(El::new("a:latin").attr("typeface", font_family)),
        )
        .child(El::new("a:t").attr("xml:space", "preserve").text(text))
}

#[expect(
    clippy::too_many_lines,
    reason = "TODO(clean-code): split frame, line numbers and token runs"
)]
pub fn emit_codeblock(em: &mut SlideEmitter<'_>, ln: &LayoutNode, params: &CodeBlockParams<'_>) {
    let palette = CodePalette::for_theme(em.theme, params.code_theme);
    let r = ln.rect;
    let radius = ln.style.border_radius.max(0.0);

    // 1. Card background & border
    let card_id = em.alloc_id();
    let card_fill = ln
        .style
        .background
        .as_ref()
        .map(|bg| fill_xml(bg, ln.style.opacity))
        .unwrap_or_else(|| fill_xml(&Background::Solid(palette.bg), ln.style.opacity));
    let card_line = if ln.style.border_width > 0.0 && ln.style.border_color.is_some() {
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
        node_name(ln, "codeblock"),
        false,
        &card_sp_pr,
        "",
    ));

    // 2. Optional title bar
    let title_h = if let Some(title) = params.title {
        let tid = em.alloc_id();
        let h = TITLE_BAR_HEIGHT_PT.min(r.height);
        let t_fill = fill_xml(&Background::Solid(palette.title_bg), ln.style.opacity);
        let t_line = solid_line_xml(0.75, palette.border, ln.style.opacity);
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
                        &ln.style.font_family,
                        10.0,
                        palette.title_text,
                        ln.style.opacity,
                        true,
                        false,
                    )),
            )
            .to_xml();
        em.out
            .push_str(&sp_xml(tid, "codeblock-title", true, &t_sp_pr, &t_body));
        h
    } else {
        0.0
    };

    // 3. Tokenize code and emit highlighted line bands
    let lines = highlight_code(params.code, params.lang);
    let line_h = ln.effective_font_size * ln.style.line_height;
    let code_top = r.y + title_h + ln.style.padding.top;
    let band_x = r.x + HIGHLIGHT_INSET_X_PT;
    let band_w = (r.width - HIGHLIGHT_INSET_X_PT * 2.0).max(1.0);

    for (idx, _) in lines.iter().enumerate() {
        let line_no = idx + 1;
        if params.highlight_lines.contains(&line_no) {
            let band_y = code_top + (idx as f32) * line_h;
            if band_y + line_h <= r.y + r.height + 1.0 {
                let hid = em.alloc_id();
                let h_fill = fill_xml(&Background::Solid(palette.highlight_bg), ln.style.opacity);
                let h_sp_pr = format!(
                    "{xfrm}{RECT_GEOM}{h_fill}<a:ln><a:noFill/></a:ln>",
                    xfrm = rect_xfrm_xml(band_x, band_y, band_w, line_h),
                );
                em.out
                    .push_str(&sp_xml(hid, "codeblock-highlight", false, &h_sp_pr, ""));
            }
        }
    }

    // 4. Editable code text box
    let text_id = em.alloc_id();
    let code_box_h = (r.height - title_h).max(1.0);
    let text_sp_pr = format!(
        "{xfrm}{RECT_GEOM}{fill}<a:ln><a:noFill/></a:ln>",
        xfrm = rect_xfrm_xml(r.x, r.y + title_h, r.width, code_box_h),
        fill = no_fill_xml(),
    );

    let ln_spc_pct = (ln.style.line_height * 100_000.0).round() as i32;
    let num_digits = lines.len().max(1).to_string().len().max(2);
    let mut tx_body = El::new("p:txBody")
        .child(body_pr("square", Insets::of(&ln.style), "t"))
        .child(El::new("a:lstStyle"));

    for (idx, tokens) in lines.iter().enumerate() {
        let mut p = El::new("a:p").child(
            El::new("a:pPr")
                .attr("algn", "l")
                .child(line_spacing(ln_spc_pct)),
        );
        if params.line_numbers {
            let num_str = format!("{:>width$}  ", idx + 1, width = num_digits);
            p = p.child(code_run_el(
                &num_str,
                &ln.style.font_family,
                ln.effective_font_size,
                palette.line_num,
                ln.style.opacity,
                false,
                false,
            ));
        }
        if tokens.is_empty() {
            p = p.child(
                El::new("a:endParaRPr")
                    .attr("lang", "en-US")
                    .attr("sz", pt_to_hundredths(ln.effective_font_size)),
            );
        } else {
            for tok in tokens {
                let clr = palette.color_for(tok.kind);
                let bold = tok.kind == TokenKind::Keyword;
                let italic = tok.kind == TokenKind::Comment;
                p = p.child(code_run_el(
                    tok.text,
                    &ln.style.font_family,
                    ln.effective_font_size,
                    clr,
                    ln.style.opacity,
                    bold,
                    italic,
                ));
            }
        }
        tx_body = tx_body.child(p);
    }

    em.out.push_str(&sp_xml(
        text_id,
        "codeblock-text",
        true,
        &text_sp_pr,
        &tx_body.to_xml(),
    ));
}
