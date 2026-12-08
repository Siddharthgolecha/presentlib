//! Dedicated chart library for presentlib: unified OOXML `<c:chartSpace>`, embedded `.xlsx`
//! workbooks (for native PowerPoint "Edit Data"), and matching vector SVG renderers across all
//! 14 standard PowerPoint chart kinds.

pub mod ooxml;
pub mod svg;
pub mod xlsx;

pub use ooxml::build_ooxml_chart;
pub use svg::render_chart_svg;
pub use xlsx::build_chart_xlsx;

use presentlib_ir::{Color, Theme};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ChartError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("ZIP error: {0}")]
    Zip(#[from] zip::result::ZipError),
}

/// Complete OOXML chart payload ready to embed in a `.pptx` archive.
#[derive(Debug, Clone)]
pub struct ChartPackage {
    pub chart_xml: String,
    pub chart_rels_xml: String,
    pub xlsx_bytes: Vec<u8>,
}

const PALETTE: &[&str] = &["primary", "purple", "teal", "navy", "orange", "red", "neutral"];

pub(crate) fn resolve_palette(theme: &Theme, token: Option<&str>, idx: usize) -> Color {
    if let Some(t) = token
        && let Some(c) = theme.resolve_color(t)
    {
        return c;
    }
    theme
        .resolve_color(PALETTE[idx % PALETTE.len()])
        .unwrap_or(Color::rgb(15, 98, 254))
}

pub(crate) fn contrasting_text(bg: Color) -> Color {
    let lum = 0.2126 * (bg.r as f32) + 0.7152 * (bg.g as f32) + 0.0722 * (bg.b as f32);
    if lum < 185.0 {
        Color::WHITE
    } else {
        Color::rgb(22, 22, 22)
    }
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
    use std::io::Cursor;

    use presentlib_ir::{ChartKind, ChartSeries, ChartSpec, Theme};

    use super::*;

    #[test]
    fn builds_scatter_bubble_radar_and_valid_xlsx() {
        let theme = Theme::default_theme();
        for kind in [
            ChartKind::Column,
            ChartKind::StackedBar100,
            ChartKind::Doughnut,
            ChartKind::Scatter,
            ChartKind::Bubble,
            ChartKind::Radar,
        ] {
            let spec = ChartSpec {
                kind,
                categories: vec!["A".into(), "B".into(), "C".into()],
                series: vec![ChartSeries {
                    name: "S1".into(),
                    color: Some("primary".into()),
                    values: vec![10.0, 25.0, 15.0],
                    x_values: vec![1.0, 2.0, 3.0],
                    sizes: vec![5.0, 15.0, 10.0],
                    show_values: Some(true),
                    label_color: None,
                    format: None,
                }],
                ..Default::default()
            };
            let pkg = build_ooxml_chart(&spec, 1, &theme).unwrap();
            assert!(pkg.chart_xml.contains("<c:externalData r:id=\"rId1\">"));
            assert!(pkg.chart_rels_xml.contains("../embeddings/chart1.xlsx"));

            let mut archive = zip::ZipArchive::new(Cursor::new(pkg.xlsx_bytes)).unwrap();
            assert!(archive.by_name("xl/worksheets/sheet1.xml").is_ok());

            let mut svg_out = String::new();
            render_chart_svg(&spec, 0.0, 0.0, 300.0, 200.0, &theme, &mut svg_out);
            assert!(!svg_out.is_empty());
        }
    }
}
