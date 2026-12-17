//! Dedicated native OOXML SmartArt (`DrawingML Diagrams`) library for presentlib.
//!
//! Provides:
//! - A shared geometry & autofit layout engine across all 23 curated layouts (all 8 PowerPoint categories)
//! - QuickStyles (`flat`, `subtle`, `elevated`, `outline`, `gradient`) & Color Schemes
//! - Picture SmartArt & image-bearing nodes, Org Chart assistant nodes, rich inline text & hyperlinks
//! - Full 5-part (+ optional `drawingN.xml.rels`) native OOXML package generation
//! - Exact matching vector SVG rendering for live studio preview

mod layout;
mod ooxml;
mod svg;

pub use layout::{
    DiagramAddress, DiagramConnector, DiagramGeom, DiagramImage, DiagramShape, MIN_FONT_SIZE_PT,
    SmartArtLayoutResult, SmartArtLint, SmartArtStyleCtx, compute_layout,
};
pub use ooxml::{build_ooxml_smartart, build_ooxml_smartart_at_size};
pub use svg::{
    SmartArtSvgParams, render_animated_smartart_svg, render_smartart_svg_bounded,
    render_smartart_svg_with_params,
};

pub(crate) const MAX_SMARTART_DEPTH: usize = 64;
const ARROWHEAD_LENGTH_PT: f32 = 7.5;
const ARROWHEAD_WIDTH_PT: f32 = 8.4;

use presentlib_ir::{Color, SmartArtColorScheme, Theme};

/// Complete 5-part (+ optional `drawingN.xml.rels`) OOXML SmartArt payload ready to embed in `.pptx`.
#[derive(Debug, Clone)]
pub struct SmartArtPackage {
    pub data_xml: String,
    pub layout_xml: String,
    pub colors_xml: String,
    pub quick_style_xml: String,
    pub drawing_xml: String,
    /// Optional `ppt/diagrams/_rels/drawingN.xml.rels` when the diagram contains images or hyperlinks.
    pub drawing_rels_xml: Option<String>,
    /// Image relationships for the semantic points that PowerPoint uses to rebuild the diagram.
    pub data_rels_xml: Option<String>,
}

const DEFAULT_PALETTE: &[&str] = &[
    "primary", "purple", "teal", "navy", "orange", "red", "neutral",
];

pub(crate) fn resolve_palette_colors(theme: &Theme, spec_colors: &[String]) -> Vec<Color> {
    if !spec_colors.is_empty() {
        let cols: Vec<Color> = spec_colors
            .iter()
            .filter_map(|t| theme.resolve_color(t))
            .collect();
        if !cols.is_empty() {
            return cols;
        }
    }
    DEFAULT_PALETTE
        .iter()
        .filter_map(|t| theme.resolve_color(t))
        .collect()
}

pub(crate) struct ItemColorQuery<'a> {
    pub(crate) scheme: SmartArtColorScheme,
    pub(crate) explicit: Option<Color>,
    pub(crate) spec_colors: &'a [String],
    pub(crate) idx: usize,
    pub(crate) total: usize,
}

pub(crate) fn resolve_item_color(theme: &Theme, query: ItemColorQuery<'_>) -> Color {
    let ItemColorQuery {
        scheme,
        explicit,
        spec_colors,
        idx,
        total,
    } = query;
    if let Some(c) = explicit {
        return c;
    }
    let palette = resolve_palette_colors(theme, spec_colors);
    let base = palette.first().copied().unwrap_or(Color::DEFAULT_PRIMARY);
    let t = if total <= 1 {
        0.0
    } else {
        (idx as f32 / (total - 1) as f32).clamp(0.0, 1.0)
    };

    match scheme {
        SmartArtColorScheme::Colorful => {
            if palette.is_empty() {
                base
            } else {
                palette[idx % palette.len()]
            }
        }
        SmartArtColorScheme::Monochrome => {
            // Step from rich base color toward lighter tints
            tint_color(base, t * 0.58)
        }
        SmartArtColorScheme::AccentGradient => {
            let end = palette.get(1).copied().unwrap_or(Color::rgb(105, 41, 196));
            lerp_color(base, end, t)
        }
        SmartArtColorScheme::DarkOutline => {
            let c = if palette.is_empty() {
                base
            } else {
                palette[idx % palette.len()]
            };
            tint_color(c, 0.85)
        }
    }
}

pub(crate) fn contrasting_text(bg: Color) -> Color {
    let lum = 0.2126 * (bg.r as f32) + 0.7152 * (bg.g as f32) + 0.0722 * (bg.b as f32);
    if lum < 175.0 {
        Color::WHITE
    } else {
        Color::DEFAULT_TEXT
    }
}

pub(crate) fn tint_color(c: Color, factor: f32) -> Color {
    let f = factor.clamp(0.0, 1.0);
    let blend = |ch: u8| -> u8 {
        let v = (ch as f32) + (255.0 - ch as f32) * f;
        v.round().clamp(0.0, 255.0) as u8
    };
    Color::rgb(blend(c.r), blend(c.g), blend(c.b))
}

pub(crate) fn darken_color(c: Color, factor: f32) -> Color {
    let f = (1.0 - factor.clamp(0.0, 1.0)).max(0.0);
    Color::rgb(
        ((c.r as f32) * f).round().clamp(0.0, 255.0) as u8,
        ((c.g as f32) * f).round().clamp(0.0, 255.0) as u8,
        ((c.b as f32) * f).round().clamp(0.0, 255.0) as u8,
    )
}

pub(crate) fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| -> u8 {
        ((x as f32) * (1.0 - t) + (y as f32) * t)
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color::rgb(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b))
}

pub(crate) fn deterministic_guid(salt: u64, index: u64) -> String {
    fn mix(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^ (x >> 31)
    }
    let a = mix(salt ^ index.wrapping_mul(0x517C_C1B7_2722_0A95));
    let b = mix(a ^ 0xA5A5_5A5A_1234_5678);
    let p1 = (a >> 32) as u32;
    let p2 = ((a >> 16) & 0xFFFF) as u16;
    let p3 = ((a & 0x0FFF) | 0x4000) as u16;
    let p4 = (((b >> 48) & 0x3FFF) | 0x8000) as u16;
    let p5 = b & 0xFFFF_FFFF_FFFF;
    format!("{{{p1:08X}-{p2:04X}-{p3:04X}-{p4:04X}-{p5:012X}}}")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use presentlib_ir::{
        RichSpan, SmartArtColorScheme, SmartArtItem, SmartArtKind, SmartArtQuickStyle,
        SmartArtRole, SmartArtSpec, Theme,
    };

    use super::*;

    fn sample_items() -> Vec<SmartArtItem> {
        let mut bold_span = RichSpan::plain("Research");
        bold_span.bold = Some(true);
        let mut link_span = RichSpan::plain("docs");
        link_span.href = Some("https://example.com".into());

        vec![
            SmartArtItem {
                title: vec![RichSpan::plain("Discover")],
                body: vec![vec![bold_span, RichSpan::plain(" & "), link_span]],
                image: Some("examples/assets/sample.png".into()),
                children: vec![
                    SmartArtItem {
                        title: vec![RichSpan::plain("Chief of Staff")],
                        role: SmartArtRole::Assistant,
                        ..Default::default()
                    },
                    SmartArtItem {
                        title: vec![RichSpan::plain("Interviews")],
                        ..Default::default()
                    },
                    SmartArtItem {
                        title: vec![RichSpan::plain("Benchmarks")],
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
            SmartArtItem {
                title: vec![RichSpan::plain("Design")],
                body: vec![vec![RichSpan::plain("Architecture & prototype")]],
                href: Some("https://example.com/design".into()),
                ..Default::default()
            },
            SmartArtItem {
                title: vec![RichSpan::plain("Deliver")],
                body: vec![vec![RichSpan::plain("Build, test & launch")]],
                ..Default::default()
            },
        ]
    }

    #[test]
    fn all_23_layouts_and_styles_generate_valid_geometry_ooxml_and_svg() {
        let theme = Theme::default_theme();
        let style = SmartArtStyleCtx::from_theme(&theme);
        let all_kinds = [
            SmartArtKind::Chevron,
            SmartArtKind::ArrowProcess,
            SmartArtKind::Steps,
            SmartArtKind::Timeline,
            SmartArtKind::HorizontalList,
            SmartArtKind::VerticalList,
            SmartArtKind::AccentList,
            SmartArtKind::OrgChart,
            SmartArtKind::HorizontalHierarchy,
            SmartArtKind::Cycle,
            SmartArtKind::Radial,
            SmartArtKind::Matrix,
            SmartArtKind::TitledMatrix,
            SmartArtKind::Pyramid,
            SmartArtKind::InvertedPyramid,
            SmartArtKind::Funnel,
            SmartArtKind::Venn,
            SmartArtKind::Converging,
            SmartArtKind::Target,
            SmartArtKind::Equation,
            SmartArtKind::PictureStrips,
            SmartArtKind::CaptionedPictures,
            SmartArtKind::PictureAccent,
        ];

        let mut media_targets = HashMap::new();
        media_targets.insert(
            "examples/assets/sample.png".to_string(),
            "../media/image1.png".to_string(),
        );

        for (idx, kind) in all_kinds.into_iter().enumerate() {
            let quick_style = match idx % 5 {
                0 => SmartArtQuickStyle::Flat,
                1 => SmartArtQuickStyle::Subtle,
                2 => SmartArtQuickStyle::Elevated,
                3 => SmartArtQuickStyle::Outline,
                _ => SmartArtQuickStyle::Gradient,
            };
            let color_scheme = match idx % 4 {
                0 => SmartArtColorScheme::Colorful,
                1 => SmartArtColorScheme::Monochrome,
                2 => SmartArtColorScheme::AccentGradient,
                _ => SmartArtColorScheme::DarkOutline,
            };

            let spec = SmartArtSpec {
                kind,
                quick_style,
                color_scheme,
                x_axis: Some("Effort".into()),
                y_axis: Some("Impact".into()),
                items: sample_items(),
                ..Default::default()
            };
            let layout = compute_layout(&spec, 640.0, 260.0, &style, &theme);
            assert!(
                !layout.shapes.is_empty(),
                "expected shapes for layout {kind:?}"
            );
            for sh in &layout.shapes {
                assert!(sh.w > 0.0 && sh.h > 0.0 && sh.x.is_finite() && sh.y.is_finite());
                assert!(sh.font_size_pt >= MIN_FONT_SIZE_PT);
            }

            let pkg = build_ooxml_smartart(&spec, &layout, "rId7", &media_targets, &theme);
            assert!(pkg.data_xml.contains("<dgm:dataModel"));
            assert!(pkg.data_xml.contains("relId=\"rId7\""));
            assert!(pkg.data_xml.contains("type=\"asst\""));
            assert!(pkg.drawing_xml.contains("<dsp:drawing"));
            assert!(
                pkg.drawing_rels_xml.is_some(),
                "expected drawing rels for images/links in {kind:?}"
            );

            let mut defs = String::new();
            let mut def_counter = 0usize;
            let mut svg_out = String::new();
            render_smartart_svg_with_params(
                &SmartArtSvgParams {
                    spec: &spec,
                    layout: &layout,
                    x: 10.0,
                    y: 20.0,
                    width: 640.0,
                    height: 260.0,
                    base_dir: None,
                    assets: presentlib_ir::AssetSource::default(),
                    font_resolver: None,
                    theme: &theme,
                },
                &mut defs,
                &mut def_counter,
                &mut svg_out,
            );
            assert!(svg_out.contains("presentlib-smartart"));
            assert!(svg_out.contains("Discover"));
        }
    }

    #[test]
    fn powerpoint_keeps_the_drawing_text_when_it_lays_a_diagram_out_again() {
        // PowerPoint lays SmartArt out again from the data model and the layout definition. Without
        // the drawing's text sizes there, it used its own default and broke labels between letters.
        let theme = Theme::default_theme();
        let style = SmartArtStyleCtx::from_theme(&theme);
        let spec = SmartArtSpec {
            kind: SmartArtKind::Chevron,
            items: ["HTML", "Layout", "PPTX"]
                .map(|title| SmartArtItem {
                    title: vec![RichSpan::plain(title)],
                    ..Default::default()
                })
                .to_vec(),
            ..Default::default()
        };
        let layout = compute_layout(&spec, 324.0, 88.0, &style, &theme);
        let pkg = build_ooxml_smartart(&spec, &layout, "rId6", &HashMap::new(), &theme);

        assert_eq!(pkg.data_xml.matches(r#"custT="1""#).count(), 3);
        for shape in &layout.shapes {
            let size = format!(
                r#"sz="{}""#,
                presentlib_ir::units::pt_to_hundredths(shape.title_size_pt)
            );
            assert!(pkg.data_xml.contains(&size), "{size}: {}", pkg.data_xml);
            assert!(pkg.drawing_xml.contains(&size));
        }
        // Presentation points name the layout node they belong to.
        assert_eq!(pkg.data_xml.matches(r#"presName="node""#).count(), 3);
        assert!(pkg.layout_xml.contains(r#"<dgm:layoutNode name="node""#));
        // Items start at the drawing's size and shrink only to fit.
        assert!(
            pkg.layout_xml
                .contains(r#"type="primFontSz" for="ch" forName="node" op="equ""#)
        );
        assert!(
            pkg.layout_xml
                .contains(r#"<dgm:rule type="primFontSz" val="5"/>"#)
        );
        // The steps keep the drawing's flat-backed first step and its shallow tips. PowerPoint's
        // default chevron leaves a short label only a few points of width.
        let adj = layout
            .shapes
            .iter()
            .find_map(|shape| {
                let marker = r#"<a:gd name="adj" fmla="val "#;
                let at = pkg.drawing_xml.find(&format!(r#"name="{}""#, shape.name))?;
                let rest = &pkg.drawing_xml[at..];
                let start = rest.find(marker)? + marker.len();
                rest[start..].split('"').next()?.parse::<f64>().ok()
            })
            .expect("chevron tip in the drawing");
        for prst in ["homePlate", "chevron"] {
            let shape = format!(
                r#"<dgm:shape type="{prst}"><dgm:adjLst><dgm:adj idx="1" val="{}"/>"#,
                adj / 100_000.0
            );
            assert!(
                pkg.layout_xml.contains(&shape),
                "{shape}: {}",
                pkg.layout_xml
            );
        }
    }

    #[test]
    fn lints_empty_and_matrix_overflow() {
        let theme = Theme::default_theme();
        let style = SmartArtStyleCtx::from_theme(&theme);

        let empty = SmartArtSpec::default();
        let res = compute_layout(&empty, 400.0, 200.0, &style, &theme);
        assert!(res.diagnostics.iter().any(|d| d.is_error));

        let big_matrix = SmartArtSpec {
            kind: SmartArtKind::Matrix,
            items: (0..5)
                .map(|i| SmartArtItem {
                    title: vec![RichSpan::plain(format!("Q{}", i + 1))],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let res = compute_layout(&big_matrix, 400.0, 260.0, &style, &theme);
        assert!(
            res.diagnostics
                .iter()
                .any(|d| d.message.contains("2x2 Matrix"))
        );
    }

    #[test]
    fn deep_hierarchy_and_many_timeline_items_do_not_crash() {
        let theme = Theme::default_theme();
        let style = SmartArtStyleCtx::from_theme(&theme);

        // 1. Timeline with many items on a compact box
        let timeline = SmartArtSpec {
            kind: SmartArtKind::Timeline,
            gap_pt: Some(f32::INFINITY),
            items: (0..25)
                .map(|i| SmartArtItem {
                    title: vec![RichSpan::plain(format!("M{i}"))],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        let tl_res = compute_layout(&timeline, 320.0, 200.0, &style, &theme);
        assert!(!tl_res.shapes.is_empty());
        assert!(
            tl_res
                .shapes
                .iter()
                .all(|s| s.x.is_finite() && s.w.is_finite())
        );

        // 2. Deep hierarchy exceeding MAX_SMARTART_DEPTH stops cleanly without stack overflow
        let mut leaf = SmartArtItem {
            title: vec![RichSpan::plain("leaf".to_string())],
            ..Default::default()
        };
        for d in 0..120 {
            leaf = SmartArtItem {
                title: vec![RichSpan::plain(format!("lvl{d}"))],
                children: vec![leaf],
                ..Default::default()
            };
        }
        let org = SmartArtSpec {
            kind: SmartArtKind::OrgChart,
            items: vec![leaf],
            ..Default::default()
        };
        let org_res = compute_layout(&org, 640.0, 360.0, &style, &theme);
        assert_eq!(org_res.shapes.len(), MAX_SMARTART_DEPTH);
        let media = HashMap::new();
        let pkg = build_ooxml_smartart(&org, &org_res, "rId1", &media, &theme);
        assert!(pkg.data_xml.contains("<dgm:pt"));
    }
}
