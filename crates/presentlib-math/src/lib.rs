//! Pure-Rust LaTeX math compiler emitting native PowerPoint OMML (`<m:oMath>`) and vector SVG.

mod omml;
mod parser;
mod spacing;
mod svg;

pub use parser::{MathNode, parse_latex, parse_latex_checked, parse_latex_with_diagnostics};

/// Measure a display LaTeX math expression in points `(width_pt, height_pt)`.
pub fn measure_math(latex: &str, font_size_pt: f32) -> (f32, f32) {
    measure_math_with_text_font(latex, font_size_pt, "Arial")
}

/// Measure display math with the font used for embedded prose.
pub fn measure_math_with_text_font(latex: &str, font_size_pt: f32, text_font: &str) -> (f32, f32) {
    let ast = parse_latex(latex);
    let b = svg::measure_node(&ast, font_size_pt, text_font);
    (b.width + 6.0, b.height() + 4.0)
}

/// Height of the formula itself, excluding the display canvas padding.
/// Ordinary scripts fit within the line's normal superscript allowance.
pub fn inline_math_height(latex: &str, size: f32, font: &str) -> f32 {
    let ast = parse_latex(latex);
    let height = svg::measure_node(&ast, size, font).height();
    if height <= size * 1.25 && !has_display_structure(&ast) {
        return height.min(size);
    }
    height
}

fn has_display_structure(node: &MathNode) -> bool {
    match node {
        MathNode::Row(items) => items.iter().any(has_display_structure),
        MathNode::Ident(_)
        | MathNode::Number(_)
        | MathNode::Operator(_)
        | MathNode::Space(_)
        | MathNode::Text(_)
        | MathNode::OperatorName(_) => false,
        MathNode::Sub(base, script) | MathNode::Sup(base, script) => {
            has_display_structure(base) || has_display_structure(script)
        }
        MathNode::Bold(inner) | MathNode::Upright(inner) => has_display_structure(inner),
        _ => true,
    }
}

/// Estimate the text before the first line break of an inline native equation.
pub fn inline_math_before_wrap(
    latex: &str,
    font_size_pt: f32,
    text_font: &str,
    line_width: f32,
) -> Option<String> {
    let MathNode::Row(items) = parse_latex(latex) else {
        return None;
    };
    let mut width = 0.0;
    let mut breakpoint = None;
    for (index, (node, gap, binary)) in spacing::row(&items).enumerate() {
        if index > 0 && width <= line_width && spacing::can_break_before(node, binary) {
            breakpoint = Some(index);
        }
        width += gap.map_or(0.0, |gap| font_size_pt * gap.width())
            + svg::measure_node(node, font_size_pt, text_font).width;
    }
    // SVG glyph advances are estimates. Leave half an em of uncertainty at
    // the line edge so close fits are not reported as native line breaks.
    if width <= line_width + 0.5 * font_size_pt {
        return None;
    }
    let text = svg::to_unicode_inline(&MathNode::Row(items[..breakpoint?].to_vec()));
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Compile LaTeX to native display PowerPoint OMML (`<a14:m><m:oMathPara>...</m:oMathPara></a14:m>`).
pub fn latex_to_omml_display(latex: &str, font_size_pt: f32, color_hex: &str) -> String {
    latex_to_omml_display_aligned(
        latex,
        font_size_pt,
        color_hex,
        presentlib_ir::HAlign::Center,
    )
}

pub fn latex_to_omml_display_aligned(
    latex: &str,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
) -> String {
    latex_to_omml_display_with_text_font(latex, font_size_pt, color_hex, align, "+mn-lt")
}

/// Compile display math with a DrawingML typeface for embedded prose.
pub fn latex_to_omml_display_with_text_font(
    latex: &str,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
    text_font: &str,
) -> String {
    latex_to_omml_display_with_fonts(
        latex,
        font_size_pt,
        color_hex,
        align,
        (text_font, "Cambria Math"),
    )
}

pub fn latex_to_omml_display_with_fonts(
    latex: &str,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
    fonts: (&str, &str),
) -> String {
    let ast = parse_latex(latex);
    omml::to_omml_display(&ast, font_size_pt, color_hex, align, fonts)
}

/// Compile LaTeX to native inline PowerPoint OMML (`<a14:m><m:oMath>...</m:oMath></a14:m>`).
pub fn latex_to_omml_inline(latex: &str, font_size_pt: f32, color_hex: &str) -> String {
    latex_to_omml_inline_aligned(latex, font_size_pt, color_hex, presentlib_ir::HAlign::Left)
}

/// Compile inline LaTeX with the containing PowerPoint paragraph's alignment.
pub fn latex_to_omml_inline_aligned(
    latex: &str,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
) -> String {
    latex_to_omml_inline_with_text_font(latex, font_size_pt, color_hex, align, "+mn-lt")
}

/// Compile inline math with a DrawingML typeface for embedded prose.
pub fn latex_to_omml_inline_with_text_font(
    latex: &str,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
    text_font: &str,
) -> String {
    latex_to_omml_inline_with_fonts(
        latex,
        font_size_pt,
        color_hex,
        align,
        (text_font, "Cambria Math"),
    )
}

pub fn latex_to_omml_inline_with_fonts(
    latex: &str,
    font_size_pt: f32,
    color_hex: &str,
    align: presentlib_ir::HAlign,
    fonts: (&str, &str),
) -> String {
    let ast = parse_latex(latex);
    omml::to_omml_inline(&ast, font_size_pt, color_hex, align, fonts)
}

/// Parameters for rendering a LaTeX math expression into vector SVG.
#[derive(Debug, Clone, Copy)]
pub struct MathSvgParams<'a> {
    pub latex: &'a str,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font_size_pt: f32,
    pub color_css: &'a str,
}

/// Render a LaTeX math expression centered inside `(x, y, width, height)` as vector SVG.
pub fn render_math_svg_with_params(params: &MathSvgParams<'_>, out: &mut String) {
    render_math_svg_aligned(params, presentlib_ir::HAlign::Center, out);
}

pub fn render_math_svg_aligned(
    params: &MathSvgParams<'_>,
    align: presentlib_ir::HAlign,
    out: &mut String,
) {
    render_math_svg_with_text_font(params, align, "Arial", out);
}

/// Render display math with the font used for embedded prose.
pub fn render_math_svg_with_text_font(
    params: &MathSvgParams<'_>,
    align: presentlib_ir::HAlign,
    text_font: &str,
    out: &mut String,
) {
    render_math_svg_with_fonts(params, align, (text_font, svg::FONT_FAMILY), out);
}

pub fn svg_math_font(family: Option<&str>) -> std::borrow::Cow<'_, str> {
    family.map_or(std::borrow::Cow::Borrowed(svg::FONT_FAMILY), |family| {
        std::borrow::Cow::Owned(format!("'{family}', {}", svg::FONT_FAMILY))
    })
}

pub fn render_math_svg_with_fonts(
    params: &MathSvgParams<'_>,
    align: presentlib_ir::HAlign,
    (text_font, math_font): (&str, &str),
    out: &mut String,
) {
    let ast = parse_latex(params.latex);
    svg::render_svg_box(
        &svg::MathBoxParams {
            node: &ast,
            x: params.x,
            y: params.y,
            width: params.width,
            height: params.height,
            fs: params.font_size_pt,
            color_css: params.color_css,
            text_font,
            math_font,
        },
        align,
        out,
    );
}

/// Convert an inline LaTeX expression to a readable Unicode representation for measurement/plain text.
pub fn latex_to_inline_unicode(latex: &str) -> String {
    let ast = parse_latex(latex);
    svg::to_unicode_inline(&ast)
}

/// Shaping proxy for an inline formula. Word joiners keep it together when it fits on a line.
pub fn inline_math_for_shaping(latex: &str) -> String {
    let mut result = String::new();
    for ch in latex_to_inline_unicode(latex).chars() {
        if !result.is_empty() {
            result.push('\u{2060}');
        }
        result.push(if ch == ' ' { '\u{a0}' } else { ch });
    }
    result
}

/// Draw an inline formula at its shaped baseline and return the advance it used.
pub fn render_inline_math_svg(
    latex: &str,
    origin: (f32, f32),
    advance: f32,
    font_size: f32,
    color: &str,
    out: &mut String,
) -> f32 {
    render_inline_math_svg_with_text_font(latex, origin, advance, font_size, color, "Arial", out)
}

/// Draw inline math with the font used for embedded prose.
pub fn render_inline_math_svg_with_text_font(
    latex: &str,
    origin: (f32, f32),
    advance: f32,
    font_size: f32,
    color: &str,
    text_font: &str,
    out: &mut String,
) -> f32 {
    render_inline_math_svg_with_fonts(
        latex,
        origin,
        advance,
        font_size,
        color,
        (text_font, svg::FONT_FAMILY),
        out,
    )
}

pub fn render_inline_math_svg_with_fonts(
    latex: &str,
    origin: (f32, f32),
    advance: f32,
    font_size: f32,
    color: &str,
    fonts: (&str, &str),
    out: &mut String,
) -> f32 {
    svg::render_inline(
        &parse_latex(latex),
        origin,
        advance,
        font_size,
        color,
        fonts,
        out,
    )
}

/// Convert an inline LaTeX expression to SVG `<tspan>` markup with real superscript/subscript shifts.
pub fn latex_to_inline_svg_tspans(latex: &str, font_size_pt: f32) -> String {
    latex_to_inline_svg_tspans_with_text_font(latex, font_size_pt, "Arial")
}

/// Convert inline LaTeX into SVG tspans using the supplied font for embedded prose.
pub fn latex_to_inline_svg_tspans_with_text_font(
    latex: &str,
    font_size_pt: f32,
    text_font: &str,
) -> String {
    latex_to_inline_svg_tspans_with_fonts(latex, font_size_pt, (text_font, svg::FONT_FAMILY))
}

pub fn latex_to_inline_svg_tspans_with_fonts(
    latex: &str,
    font_size_pt: f32,
    fonts: (&str, &str),
) -> String {
    let ast = parse_latex(latex);
    svg::to_inline_svg_tspans(&ast, font_size_pt, fonts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_sizes_math_scripts_and_limits_from_full_size_runs() {
        let xml = latex_to_omml_inline(
            r"n^6+x_i+\sum_{j=0}^{15}j+\bigvee_{k=1}^{8}x+\underbrace{a}_{\text{time}}",
            28.0,
            "000000",
        );
        let (native, fallback) = xml.split_once("<mc:Fallback>").unwrap();
        for (tag, value) in [("sup", "6"), ("sub", "i"), ("sup", "15"), ("lim", "8")] {
            assert!(
                native.split(&format!("<m:{tag}>")).skip(1).any(|part| {
                    let contents = part.split_once(&format!("</m:{tag}>")).unwrap().0;
                    contents.contains(r#"sz="2800""#)
                        && contents.contains(&format!("<m:t>{value}</m:t>"))
                }),
                "missing full-size {tag} {value}"
            );
        }
        let label = native.rsplit("<m:lim>").next().unwrap();
        assert!(label.contains(r#"sz="2100""#) && label.contains("<m:nor/>"));
        assert!(fallback.contains(r#"sz="2800""#));
        assert!(fallback.contains(r#"baseline="30000""#));
        assert!(fallback.contains(r#"baseline="-25000""#));
    }

    #[test]
    fn number_grouping_keeps_commas_inside_three_digit_groups() {
        for (latex, expected) in [
            ("4,096", "4,096"),
            ("1,091,424", "1,091,424"),
            ("f(1,000)", "f(1,000)"),
            ("(1,2)", "(1,\u{2009}2)"),
            (r"\{0,1\}", "{0,\u{2009}1}"),
            ("(s,a,b)", "(s,\u{2009}a,\u{2009}b)"),
            ("n=4,5,6", "n\u{2005}=\u{2005}4,\u{2009}5,\u{2009}6"),
            ("4, 096", "4,\u{2009}096"),
            ("4,0960", "4,\u{2009}0960"),
        ] {
            assert_eq!(latex_to_inline_unicode(latex), expected, "{latex}");
        }
        let xml = latex_to_omml_inline("2^{12}=4,096", 28.0, "000000");
        assert!(xml.contains("<m:t>4,096</m:t>"));
    }

    #[test]
    fn native_equations_keep_upright_math_and_body_prose_distinct() {
        let latex = r"o\oplus m(x), a\times b, x\mapsto y, f(s,a,b), \log n, \max n, \operatorname{NAND} n, \mathrm{K} + 1";
        for xml in [
            latex_to_omml_inline(latex, 28.0, "000000"),
            latex_to_omml_display(latex, 28.0, "000000"),
        ] {
            let native = xml.split("</m:oMath>").next().unwrap();
            assert!(!native.contains("<m:nor"));
            for glyph in ["⊕", "×", "↦", ",", "log", "max", "NAND", "K", "1"] {
                assert!(native.contains(&format!("<m:t>{glyph}</m:t>")), "{glyph}");
            }
            assert!(native.contains(r#"<m:sty m:val="p"/>"#));
        }
        let themed = latex_to_omml_inline(r"\text{time}", 28.0, "000000");
        assert!(themed.contains("<m:nor/>"));
        assert_eq!(themed.matches(r#"typeface="+mn-lt""#).count(), 2);
        let explicit = latex_to_omml_display_with_text_font(
            r"O(\sqrt{N})\ \text{time}",
            28.0,
            "000000",
            presentlib_ir::HAlign::Left,
            "IBM Plex Sans Light",
        );
        assert_eq!(
            explicit
                .matches(r#"typeface="IBM Plex Sans Light""#)
                .count(),
            1
        );
        assert!(explicit.contains(r#"typeface="Cambria Math""#));
    }

    #[test]
    fn measures_equation_prose_in_its_surrounding_face() {
        let text = r"\text{iiiiiiii}";
        let (sans, _) = measure_math_with_text_font(text, 28.0, "Liberation Sans");
        let (mono, _) = measure_math_with_text_font(text, 28.0, "Liberation Mono");
        assert!(mono > sans + 50.0, "sans {sans} pt, mono {mono} pt");
    }

    #[test]
    fn spacing_distinguishes_binary_unary_and_punctuation() {
        assert_eq!(latex_to_inline_unicode(r"a\times b"), "a\u{205f}×\u{205f}b");
        assert_eq!(
            latex_to_inline_unicode(r"f(s,a,b)"),
            "f(s,\u{2009}a,\u{2009}b)"
        );
        assert_eq!(
            latex_to_inline_unicode(r"V\in\{+1,0,-1\}"),
            "V\u{2005}∈\u{2005}{+1,\u{2009}0,\u{2009}−1}"
        );
        assert_eq!(
            latex_to_inline_unicode(r"H=-A(G)"),
            "H\u{2005}=\u{2005}−A(G)"
        );
        assert_eq!(latex_to_inline_unicode(r"e^{-ir\theta}"), "e^−irθ");
        let source = r"a\,b\:c\>d\;e\quad f\!g";
        assert_eq!(
            latex_to_inline_unicode(source),
            "a\u{2009}b\u{205f}c\u{205f}d\u{2004}e\u{2003}fg"
        );
        let native = latex_to_omml_display(source, 28.0, "000000");
        for space in ["\u{2009}", "\u{205f}", "\u{2004}", "\u{2003}"] {
            assert!(native.contains(&format!("<m:t>{space}</m:t>")));
        }
        assert!(!native.contains('\u{200b}'));
        assert_eq!(latex_to_inline_unicode("a\u{2009}b"), "a\u{2009}b");
    }

    #[test]
    fn compiles_cases_frac_and_inline_relations() {
        let cases_tex = r"R(s) = \begin{cases} 2n - 1 & wr_x = bk_x \\ L_x + L_y & \text{otherwise} \end{cases}";
        let omml = latex_to_omml_display(cases_tex, 13.0, "000000");
        assert!(omml.contains("<m:oMathPara"));
        assert!(omml.contains("<m:begChr m:val=\"{\"/>"));
        assert!(omml.contains("<m:m>"));
        assert!(omml.contains("otherwise"));

        let mut svg_out = String::new();
        render_math_svg_with_params(
            &MathSvgParams {
                latex: cases_tex,
                x: 0.0,
                y: 0.0,
                width: 300.0,
                height: 60.0,
                font_size_pt: 13.0,
                color_css: "#000000",
            },
            &mut svg_out,
        );
        assert!(svg_out.contains("<path"));
        assert!(svg_out.contains("otherwise"));

        let inline = latex_to_omml_inline(r"R(s_{t+3}) < R(s_t) \land \Phi(s)", 12.0, "000000");
        assert!(inline.contains("<m:sSub>"));
        assert!(inline.contains("&lt;"));
        assert!(inline.contains("∧"));
        assert!(inline.contains("Φ"));
        assert!(inline.contains("baseline=\"-25000\""));
    }

    #[test]
    fn compiles_new_macros_nary_body_and_diagnostics() {
        let sum_omml = latex_to_omml_display(r"\sum_{i=0}^{15} x_{p,i} = 1", 12.0, "000000");
        assert!(sum_omml.contains("<m:nary>"));
        assert!(!sum_omml.contains("<m:e/>"));
        assert!(sum_omml.contains("x"));

        let ub = latex_to_omml_display(
            r"\underbrace{\text{Mate}(s_a)}_{\text{mate now}}",
            11.0,
            "000000",
        );
        assert!(ub.contains("<m:groupChr>"));
        assert!(ub.contains("<m:limLow>"));

        let al = latex_to_omml_display(
            r"\begin{aligned} a &= b \\ c &= d \end{aligned}",
            11.0,
            "000000",
        );
        assert!(al.contains("<m:eqArr>"));
        assert_eq!(al.matches("<m:t>&amp;</m:t>").count(), 2);

        let syms = latex_to_inline_unicode(
            r"\lceil \log_2 n \rceil \notin \mathbb{Z} \land \mathcal{A} \otimes \emptyset \mapsto \oplus",
        );
        assert!(syms.contains('⌈'));
        assert!(syms.contains('⌉'));
        assert!(syms.contains('∉'));
        assert!(syms.contains('ℤ'));
        assert!(syms.contains('𝒜'));
        assert!(syms.contains('⊗'));
        assert!(syms.contains('∅'));
        assert!(syms.contains('↦'));
        assert!(syms.contains('⊕'));

        let (_, unknowns) = parse_latex_with_diagnostics(r"x + \totallyUnknownMacro y");
        assert_eq!(unknowns, vec!["totallyUnknownMacro".to_string()]);

        let sum_no_sup = latex_to_omml_display(r"\sum_{i=0} x_i", 11.0, "000000");
        assert!(sum_no_sup.contains("<m:supHide m:val=\"on\"/>"));
        assert!(!sum_no_sup.contains("<m:subHide m:val=\"on\"/>"));

        let sum_no_sub = latex_to_omml_display(r"\sum^{n} x_i", 11.0, "000000");
        assert!(sum_no_sub.contains("<m:subHide m:val=\"on\"/>"));
        assert!(!sum_no_sub.contains("<m:supHide m:val=\"on\"/>"));

        let wedge_omml = latex_to_omml_display(r"\bigwedge_{b \in B} P(b)", 11.0, "000000");
        assert!(wedge_omml.contains("<m:limLow>"));
        assert!(wedge_omml.contains("⋀"));
    }

    #[test]
    fn alignment_tabs_are_separate_from_styled_runs() {
        let marker = "<m:r><m:t>&amp;</m:t></m:r>";
        for (source, counts) in [
            (r"A_0&=x\\A_{k+1}&=y", [1, 1]),
            (r"&a\\&\quad b", [1, 1]),
            (r"a&=b&c&=d\\x", [3, 1]),
        ] {
            let latex = format!(r"\begin{{aligned}}{source}\end{{aligned}}");
            let xml = latex_to_omml_display(&latex, 26.0, "000000");
            let (_, body) = xml.split_once("</m:eqArrPr><m:e>").unwrap();
            let (body, _) = body.split_once("</m:e></m:eqArr>").unwrap();
            let rows: Vec<_> = body.split("</m:e><m:e>").collect();
            assert_eq!(rows.len(), counts.len());
            for (row, count) in rows.iter().zip(counts) {
                assert_eq!(row.matches(marker).count(), count);
                assert!(!row.replace(marker, "").contains('&'));
            }
            if source.starts_with('&') {
                assert!(rows.iter().all(|row| row.starts_with(marker)));
            }
        }
    }

    #[test]
    fn nested_aligned_stays_linear_and_colors_are_xml_escaped() {
        let nested = format!(
            "{}x{}",
            r"\begin{aligned}".repeat(30),
            r"\end{aligned}".repeat(30)
        );
        let (w, h) = measure_math(&nested, 12.0);
        assert!(w.is_finite() && w > 0.0 && h.is_finite() && h > 0.0);

        let mut svg_out = String::new();
        render_math_svg_with_params(
            &MathSvgParams {
                latex: &nested,
                x: 0.0,
                y: 0.0,
                width: 400.0,
                height: 400.0,
                font_size_pt: 12.0,
                color_css: "red\" onload=\"alert(1)",
            },
            &mut svg_out,
        );
        assert!(!svg_out.contains("\" onload=\""));
        assert!(svg_out.contains("&quot;"));

        let omml = latex_to_omml_inline("x", 12.0, "000000\"/><a:evil x=\"");
        assert!(!omml.contains("<a:evil"));
        assert!(omml.contains("&quot;"));
    }
}
