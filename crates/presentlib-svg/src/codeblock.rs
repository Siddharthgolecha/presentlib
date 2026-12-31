//! Vector SVG renderer for the native `<codeblock>` primitive.

use presentlib_ir::highlight::{CodePalette, CodeToken, TokenKind, highlight_code};
use presentlib_layout::LayoutNode;

use crate::escape::svg_escape;
use crate::paint::svg_fill;
use crate::renderer::SvgRenderer;

pub(crate) struct CodeBlockParams<'a> {
    pub code: &'a str,
    pub lang: Option<&'a str>,
    pub line_numbers: bool,
    pub highlight_lines: &'a [usize],
    pub title: Option<&'a str>,
    pub code_theme: Option<&'a str>,
}

const CODEBLOCK_TITLE_H_PT: f32 = 24.0;

fn format_code_line_tokens(tokens: &[CodeToken<'_>], palette: &CodePalette) -> String {
    let mut markup = String::new();
    for tok in tokens {
        let clr = palette.color_for(tok.kind).to_css();
        let extra = match tok.kind {
            TokenKind::Keyword => " font-weight=\"700\"",
            TokenKind::Comment => " font-style=\"italic\"",
            _ => "",
        };
        markup.push_str(&format!(
            "<tspan fill=\"{clr}\"{extra}>{}</tspan>",
            svg_escape(tok.text)
        ));
    }
    markup
}

/// Where and how the numbered lines of one code block are laid out.
struct CodeLines<'a> {
    params: &'a CodeBlockParams<'a>,
    palette: &'a CodePalette,
    top: f32,
    x: f32,
    line_h: f32,
    num_digits: usize,
}

impl SvgRenderer<'_> {
    pub(crate) fn emit_codeblock_svg(&mut self, ln: &LayoutNode, params: &CodeBlockParams<'_>) {
        let palette = CodePalette::for_theme(self.theme, params.code_theme);
        let r = ln.rect;
        self.emit_codeblock_frame(ln, &palette);

        let title_h = params
            .title
            .map_or(0.0, |title| self.emit_codeblock_title(ln, title, &palette));

        let lines = highlight_code(params.code, params.lang);
        let layout = CodeLines {
            params,
            palette: &palette,
            top: r.y + title_h + ln.style.padding.top,
            x: r.x + ln.style.padding.left,
            line_h: ln.effective_font_size * ln.style.line_height,
            num_digits: lines.len().max(1).to_string().len().max(2),
        };
        for (idx, tokens) in lines.iter().enumerate() {
            self.emit_code_line(ln, &layout, idx, tokens);
        }
    }

    fn emit_codeblock_frame(&mut self, ln: &LayoutNode, palette: &CodePalette) {
        let r = ln.rect;
        let fill = ln
            .style
            .background
            .as_ref()
            .map(|bg| svg_fill(bg, Some(ln.rect), &mut self.defs, &mut self.def_counter))
            .unwrap_or_else(|| palette.bg.to_css());
        let (stroke_clr, stroke_w) = if ln.style.border_width > 0.0
            && let Some(c) = ln.style.border_color
        {
            (c.to_css(), ln.style.border_width)
        } else if ln.style.border_authored {
            ("none".to_owned(), 0.0)
        } else {
            (palette.border.to_css(), 0.75)
        };
        let rx = ln.style.border_radius.max(0.0);
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" rx=\"{:.2}\" fill=\"{fill}\" stroke=\"{stroke_clr}\" stroke-width=\"{stroke_w:.2}\"/>\n",
            r.x, r.y, r.width, r.height, rx
        ));
    }

    /// Draws the title bar and returns its height.
    fn emit_codeblock_title(&mut self, ln: &LayoutNode, title: &str, palette: &CodePalette) -> f32 {
        let r = ln.rect;
        let h = CODEBLOCK_TITLE_H_PT.min(r.height);
        let (stroke, width) = if ln.style.border_authored {
            ("none".to_owned(), 0.0)
        } else {
            (palette.border.to_css(), 0.75)
        };
        self.out.push_str(&format!(
            "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\" stroke=\"{stroke}\" stroke-width=\"{width:.2}\"/>\n",
            r.x, r.y, r.width, h, palette.title_bg.to_css()
        ));
        self.out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{:.2}\" dominant-baseline=\"central\" font-family=\"{}\" font-size=\"10.0\" font-weight=\"700\" fill=\"{}\">{}</text>\n",
            r.x + ln.style.padding.left,
            r.y + h * 0.5,
            self.font_css().family(&ln.style.font_family),
            palette.title_text.to_css(),
            svg_escape(title)
        ));
        h
    }

    fn emit_code_line(
        &mut self,
        ln: &LayoutNode,
        layout: &CodeLines<'_>,
        idx: usize,
        tokens: &[CodeToken<'_>],
    ) {
        let r = ln.rect;
        let (params, palette, line_h) = (layout.params, layout.palette, layout.line_h);
        let line_no = idx + 1;
        let line_y = layout.top + (idx as f32) * line_h;
        if params.highlight_lines.contains(&line_no) && line_y + line_h <= r.y + r.height + 1.0 {
            self.out.push_str(&format!(
                "  <rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{}\"/>\n",
                r.x + 2.0,
                line_y,
                (r.width - 4.0).max(1.0),
                line_h,
                palette.highlight_bg.to_css()
            ));
        }

        let mut line_markup = String::new();
        if params.line_numbers {
            let num_str = format!("{line_no:>width$}  ", width = layout.num_digits);
            line_markup.push_str(&format!(
                "<tspan fill=\"{}\">{}</tspan>",
                palette.line_num.to_css(),
                svg_escape(&num_str)
            ));
        }
        line_markup.push_str(&format_code_line_tokens(tokens, palette));
        let baseline_y =
            line_y + presentlib_ir::line_spacing::first_baseline(line_h, ln.effective_font_size);
        self.out.push_str(&format!(
            "  <text x=\"{:.2}\" y=\"{baseline_y:.2}\" xml:space=\"preserve\" font-family=\"{}\" font-size=\"{:.2}\">{line_markup}</text>\n",
            layout.x,
            self.font_css().family(&ln.style.font_family),
            ln.effective_font_size,
        ));
    }
}
