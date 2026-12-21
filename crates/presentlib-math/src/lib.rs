//! Pure-Rust LaTeX math compiler emitting native PowerPoint OMML (`<m:oMath>`) and vector SVG.

mod omml;
mod parser;
mod svg;

pub use parser::{MathNode, parse_latex, parse_latex_checked, parse_latex_with_diagnostics};

/// Measure a display LaTeX math expression in points `(width_pt, height_pt)`.
pub fn measure_math(latex: &str, font_size_pt: f32) -> (f32, f32) {
    let ast = parse_latex(latex);
    let b = svg::measure_node(&ast, font_size_pt);
    (b.width + 6.0, b.height() + 4.0)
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
    let ast = parse_latex(latex);
    omml::to_omml_display(&ast, font_size_pt, color_hex, align)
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
    let ast = parse_latex(latex);
    omml::to_omml_inline(&ast, font_size_pt, color_hex, align)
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
    svg::render_inline(&parse_latex(latex), origin, advance, font_size, color, out)
}

/// Convert an inline LaTeX expression to SVG `<tspan>` markup with real superscript/subscript shifts.
pub fn latex_to_inline_svg_tspans(latex: &str, font_size_pt: f32) -> String {
    let ast = parse_latex(latex);
    svg::to_inline_svg_tspans(&ast, font_size_pt)
}

#[cfg(test)]
mod tests {
    use super::*;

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
