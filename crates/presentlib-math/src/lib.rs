//! Pure-Rust LaTeX math compiler emitting native PowerPoint OMML (`<m:oMath>`) and vector SVG.

pub mod omml;
pub mod parser;
pub mod svg;

pub use parser::{MathNode, parse_latex};

/// Measure a display LaTeX math expression in points `(width_pt, height_pt)`.
pub fn measure_math(latex: &str, font_size_pt: f32) -> (f32, f32) {
    let ast = parse_latex(latex);
    let b = svg::measure_node(&ast, font_size_pt);
    (b.width + 6.0, b.height() + 4.0)
}

/// Compile LaTeX to native display PowerPoint OMML (`<a14:m><m:oMathPara>...</m:oMathPara></a14:m>`).
pub fn latex_to_omml_display(latex: &str, font_size_pt: f32, color_hex: &str) -> String {
    let ast = parse_latex(latex);
    omml::to_omml_display(&ast, font_size_pt, color_hex)
}

/// Compile LaTeX to native inline PowerPoint OMML (`<a14:m><m:oMath>...</m:oMath></a14:m>`).
pub fn latex_to_omml_inline(latex: &str, font_size_pt: f32, color_hex: &str) -> String {
    let ast = parse_latex(latex);
    omml::to_omml_inline(&ast, font_size_pt, color_hex)
}

/// Render a LaTeX math expression centered inside `(x, y, width, height)` as vector SVG.
#[allow(clippy::too_many_arguments)]
pub fn render_math_svg(
    latex: &str,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    font_size_pt: f32,
    color_css: &str,
    out: &mut String,
) {
    let ast = parse_latex(latex);
    svg::render_svg_box(&ast, x, y, width, height, font_size_pt, color_css, out);
}

/// Convert an inline LaTeX expression to a readable Unicode representation for SVG `<tspan>`.
pub fn latex_to_inline_unicode(latex: &str) -> String {
    let ast = parse_latex(latex);
    svg::to_unicode_inline(&ast)
}

pub(crate) fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(ch),
        }
    }
    out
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
        render_math_svg(cases_tex, 0.0, 0.0, 300.0, 60.0, 13.0, "#000000", &mut svg_out);
        assert!(svg_out.contains("<path"));
        assert!(svg_out.contains("otherwise"));

        let inline = latex_to_omml_inline(r"R(s_{t+3}) < R(s_t) \land \Phi(s)", 12.0, "000000");
        assert!(inline.contains("<m:sSub>"));
        assert!(inline.contains("&lt;"));
        assert!(inline.contains("∧"));
        assert!(inline.contains("Φ"));
    }
}

