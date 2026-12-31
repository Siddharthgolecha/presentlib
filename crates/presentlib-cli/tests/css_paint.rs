use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use presentlib_decompile::{DecompileOptions, LayoutMode, decompile_pptx_bytes};
use presentlib_layout::{LayoutDeck, LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

fn example_assets() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

fn layout(html: &str, assets: &Path) -> LayoutDeck {
    layout_at_density(html, assets, None)
}

fn layout_at_density(html: &str, assets: &Path, image_density: Option<f32>) -> LayoutDeck {
    let deck = parse_deck_str(html, Some(assets)).unwrap();
    layout_deck_with(
        &style_deck(&deck),
        LayoutOptions {
            base_dir: Some(assets),
            image_density,
            ..Default::default()
        },
    )
}

fn slide_xml(bytes: &[u8]) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut xml = String::new();
    zip.by_name("ppt/slides/slide1.xml")
        .unwrap()
        .read_to_string(&mut xml)
        .unwrap();
    xml
}

#[test]
fn picture_art_direction_embeds_only_the_selected_candidate() {
    let assets = tempfile::tempdir().unwrap();
    let image = std::fs::read(example_assets().join("assets/sample.png")).unwrap();
    std::fs::write(assets.path().join("wide.png"), &image).unwrap();
    std::fs::write(assets.path().join("tall.png"), &image).unwrap();
    std::fs::write(assets.path().join("portrait.png"), &image).unwrap();
    std::fs::write(assets.path().join("portrait-2x.png"), &image).unwrap();
    for (size, selected) in [("16:9", "wide.png"), ("540x960", "portrait.png")] {
        let html = format!(
            r#"<deck size="{size}"><slide><picture width="200pt" height="100pt">
            <source type="image/avif" srcset="unsupported.avif" />
            <source media="(orientation: portrait)"
                    srcset="portrait.png 1x, portrait-2x.png 2x" />
            <source media="(orientation: landscape) and (min-width: 600pt)"
                    srcset="wide.png 1x, missing-density.png 2x" />
            <source media="(min-height: 1500pt)" srcset="missing-tall.png" />
            <img src="tall.png" alt="Library exterior" />
            </picture></slide></deck>"#,
        );
        let deck = layout(&html, assets.path());
        assert!(deck.diagnostics.is_empty(), "{:?}", deck.diagnostics);
        let svg = render_deck_svgs(
            &deck,
            SvgOptions {
                base_dir: Some(assets.path().to_path_buf()),
                ..Default::default()
            },
        );
        assert_eq!(svg[0].matches("data:image/png;base64,").count(), 1);
        let bytes = render_pptx_bytes(&deck, Some(assets.path())).unwrap();
        let xml = slide_xml(&bytes);
        assert_eq!(xml.matches("<p:pic>").count(), 1);
        assert!(xml.contains("Library exterior"));
        assert!(matches!(
            &deck.slides[0].root.children[0].node.kind,
            presentlib_ir::NodeKind::Image { src, .. } if src == selected
        ));
    }
}

#[test]
fn responsive_picture_candidates_use_layout_width_sizes_and_export_density() {
    let assets = tempfile::tempdir().unwrap();
    let image = std::fs::read(example_assets().join("assets/sample.png")).unwrap();
    for path in [
        "fallback.png",
        "small.png",
        "medium.png",
        "large.png",
        "standard.png",
        "retina.png",
    ] {
        std::fs::write(assets.path().join(path), &image).unwrap();
    }
    let html = r#"<deck><slide>
        <img src="fallback.png" srcset="large.png 400w, small.png 160w, medium.png 240w"
             style="width:120pt;height:60pt" />
        <img src="fallback.png" srcset="small.png 160w, medium.png 240w, large.png 400w"
             sizes="240pt" style="width:120pt;height:60pt" />
        <img src="fallback.png" srcset="retina.png 2x, standard.png 1x"
             style="width:120pt;height:60pt" />
    </slide></deck>"#;
    let deck = layout_at_density(html, assets.path(), None);
    let images: Vec<&str> = deck.slides[0]
        .root
        .children
        .iter()
        .map(|node| match &node.node.kind {
            presentlib_ir::NodeKind::Image { src, .. } => src.as_str(),
            _ => panic!("expected image node"),
        })
        .collect();
    assert_eq!(images, ["small.png", "large.png", "standard.png"]);

    let retina = layout_at_density(html, assets.path(), Some(2.0));
    assert!(matches!(
        &retina.slides[0].root.children[2].node.kind,
        presentlib_ir::NodeKind::Image { src, .. } if src == "retina.png"
    ));
}

#[test]
fn css_polygon_clips_the_fitted_picture_and_preserves_its_source_crop() {
    let assets = example_assets();
    let html = r#"<deck><style>
        slide { padding: 0 }
        img { width: 200pt; height: 100pt; object-fit: cover; object-position: right bottom }
        #photo { clip-path: polygon(50% -20pt, 120% 50%, 50% 120pt, -20pt 50%); }
        #hidden { clip-path: polygon(120% 0, 150% 10%, 130% 20%); }
        #clear { clip-path: polygon(50% 0, 100% 50%, 0 50%); clip-path: none; }
    </style><slide>
        <img id="photo" src="assets/sample.png" crop="0.05 0.23 0.07 0.12"/>
        <img id="hidden" src="assets/sample.png"/>
        <img id="clear" src="assets/sample.png"/>
    </slide></deck>"#;
    let deck = layout(html, &assets);
    let children = &deck.slides[0].root.children;
    assert_eq!(children[0].image_content_rect.unwrap().width, 200.0);
    let mask = children[0].node.attrs.get("mask-polygon").unwrap();
    let mask = presentlib_ir::picture_mask::PictureMask::parse(mask).unwrap();
    assert_eq!(mask.points.len(), 8);
    assert!(mask.points.iter().filter(|&&(x, _)| x == 0).count() == 2);
    assert!(mask.points.iter().filter(|&&(_, y)| y == 0).count() == 2);
    assert!(children[0].image_src_rect.is_some());
    assert!(!children[2].node.attrs.contains_key("mask-polygon"));

    let bytes = render_pptx_bytes(&deck, Some(&assets)).unwrap();
    let xml = slide_xml(&bytes);
    assert_eq!(xml.matches("<p:pic>").count(), 2);
    assert_eq!(xml.matches("<a:custGeom>").count(), 1);
    assert!(xml.contains("<a:srcRect"));
    assert_eq!(xml.matches("<a:lnTo>").count(), 7);
    let svg = render_deck_svgs(
        &deck,
        SvgOptions {
            base_dir: Some(assets),
            ..Default::default()
        },
    );
    assert_eq!(svg[0].matches("<image ").count(), 2);
    assert!(svg[0].contains("<path d=\"M"));
    let decompiled = decompile_pptx_bytes(
        &bytes,
        &DecompileOptions {
            layout_mode: LayoutMode::Exact,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        decompiled
            .files
            .deck_html
            .contains(&format!(r#"mask-polygon="{}""#, mask.attribute()))
    );
    assert!(
        !decompiled
            .report
            .warnings
            .iter()
            .any(|warning| warning.ooxml_tag == "a:custGeom")
    );
}

#[test]
fn css_background_layers_stay_ordered_editable_and_geometry_matched() {
    let assets = example_assets();
    let html = r##"<deck><style>
        slide { padding: 0; background: linear-gradient(180deg, transparent, #114477), url("assets/sample.png") }
        .panel {
            width: 220pt; height: 100pt; border-radius: 8pt;
            background: linear-gradient(to right, transparent, #00000099), url("assets/sample.png");
            background-size: contain;
        }
        .badge {
            width: 80pt; height: 70pt;
            background-image: radial-gradient(circle, transparent, #248793), url("assets/sample.png");
        }
        .reset { background: white; }
    </style><slide>
        <box class="panel"><p>Editable headline</p></box>
        <shape kind="diamond" class="badge" />
        <box class="panel reset"/>
    </slide></deck>"##;
    let deck = layout(html, &assets);
    let bytes = render_pptx_bytes(&deck, Some(&assets)).unwrap();
    let xml = slide_xml(&bytes);
    let doc = roxmltree::Document::parse(&xml).unwrap();
    let layered: Vec<_> = doc
        .descendants()
        .filter(|node| node.has_tag_name("grpSp"))
        .collect();
    assert_eq!(layered.len(), 3);
    for group in layered {
        let layers: Vec<_> = group
            .children()
            .filter(|node| node.has_tag_name("sp"))
            .collect();
        let (picture, tint) = match layers.as_slice() {
            [picture, tint] => (*picture, *tint),
            [base, picture, tint] => {
                assert!(base.descendants().any(|n| n.has_tag_name("solidFill")));
                (*picture, *tint)
            }
            _ => panic!("unexpected number of background layers"),
        };
        assert!(picture.descendants().any(|n| n.has_tag_name("blipFill")));
        assert!(tint.descendants().any(|n| n.has_tag_name("gradFill")));
        let preset = |shape: roxmltree::Node<'_, '_>| {
            shape
                .descendants()
                .find(|n| n.has_tag_name("prstGeom"))
                .and_then(|n| n.attribute("prst"))
                .map(str::to_owned)
        };
        assert_eq!(preset(picture), preset(tint));
    }
    assert_eq!(xml.matches("<a:t>Editable headline</a:t>").count(), 1);

    let svg = render_deck_svgs(
        &deck,
        SvgOptions {
            base_dir: Some(assets),
            ..Default::default()
        },
    );
    let doc = roxmltree::Document::parse(&svg[0]).unwrap();
    let painted: Vec<_> = doc
        .descendants()
        .filter_map(|n| {
            if n.has_tag_name("image") {
                Some("image")
            } else if n
                .attribute("fill")
                .is_some_and(|fill| fill.starts_with("url(#grad_"))
            {
                Some("gradient")
            } else {
                None
            }
        })
        .collect();
    assert_eq!(
        painted,
        [
            "image", "gradient", "image", "gradient", "image", "gradient"
        ]
    );
    assert!(doc.descendants().any(|n| {
        n.has_tag_name("clipPath") && n.children().any(|c| c.has_tag_name("polygon"))
    }));
}

#[test]
fn css_corner_gradient_uses_magic_corner_on_non_square_editable_panel() {
    let assets = example_assets();
    let html = r#"<deck size="400x200"><style>
        slide { padding: 0 }
        .panel { width: 240pt; height: 120pt; background: linear-gradient(to right top, #ff0000, #0000ff); }
    </style><slide><div class="panel"/></slide></deck>"#;
    let deck = layout(html, &assets);
    let panel = &deck.slides[0].root.children[0];
    assert!(panel.rect.width > panel.rect.height, "{:?}", panel.rect);

    let svg = render_deck_svgs(&deck, SvgOptions::default());
    let width = panel.rect.width;
    let height = panel.rect.height;
    // CSS magic-corner projection for top-right on a non-square box.
    let norm = (width * width + height * height).sqrt();
    let dx = 100.0 * height * height / (norm * norm);
    let dy = 100.0 * width * width / (norm * norm);
    let expected = format!(
        "x1=\"{:.1}%\" y1=\"{:.1}%\" x2=\"{:.1}%\" y2=\"{:.1}%\"",
        50.0 - dx,
        50.0 + dy,
        50.0 + dx,
        50.0 - dy
    );
    assert!(svg[0].contains(&expected), "expected {expected}: {svg:?}");

    let bytes = render_pptx_bytes(&deck, Some(&assets)).unwrap();
    let xml = slide_xml(&bytes);
    let angle = height.atan2(width).to_degrees().rem_euclid(360.0);
    let ooxml_angle = ((angle - 90.0).rem_euclid(360.0) * 60_000.0).round() as i32;
    assert!(
        xml.contains(&format!("<a:lin ang=\"{ooxml_angle}\" scaled=\"1\"")),
        "angle {ooxml_angle}: {xml}"
    );
    assert!(xml.contains("<a:gradFill"));
    assert!(xml.contains("<p:sp>") && !xml.contains("<p:pic>"));
}

#[test]
fn native_corner_gradient_uses_slide_and_codeblock_dimensions() {
    let assets = example_assets();
    for (corner, expected_angle) in [
        ("bottom right", 63.435_f32),
        ("bottom left", 116.565),
        ("top left", 243.435),
        ("top right", 296.565),
    ] {
        let html = format!(
            r#"<deck size="400x200"><style>
            slide {{ padding: 0; background: linear-gradient(to {corner}, #ff0000, #0000ff); }}
            codeblock {{ width: 240pt; height: 120pt; flex-shrink: 0;
                         background: linear-gradient(to {corner}, #ff0000, #0000ff); }}
        </style><slide><codeblock>let value = 1;</codeblock></slide></deck>"#
        );
        let deck = layout(&html, &assets);
        assert_eq!((deck.width_pt, deck.height_pt), (400.0, 200.0));
        let xml = slide_xml(&render_pptx_bytes(&deck, Some(&assets)).unwrap());
        let doc = roxmltree::Document::parse(&xml).unwrap();
        for scope in ["bg", "sp"] {
            let angles: Vec<f32> = doc
                .descendants()
                .filter(|node| {
                    node.tag_name().name() == "lin"
                        && node
                            .ancestors()
                            .any(|ancestor| ancestor.tag_name().name() == scope)
                })
                .map(|node| node.attribute("ang").unwrap().parse::<f32>().unwrap() / 60_000.0)
                .collect();
            assert_eq!(angles.len(), 1, "{corner} {scope}: {angles:?}");
            assert!(
                (angles[0] - expected_angle).abs() < 0.01,
                "{corner} {scope}: {angles:?}"
            );
        }

        let codeblock = doc
            .descendants()
            .find(|node| {
                node.tag_name().name() == "sp"
                    && node.descendants().any(|descendant| {
                        descendant.tag_name().name() == "cNvPr"
                            && descendant.attribute("name") == Some("codeblock")
                    })
                    && node
                        .descendants()
                        .any(|descendant| descendant.tag_name().name() == "gradFill")
            })
            .expect("editable codeblock gradient shape");
        let ext = codeblock
            .descendants()
            .find(|node| node.tag_name().name() == "ext")
            .expect("codeblock shape extent");
        assert_eq!(
            ext.attribute("cx").unwrap().parse::<i64>().unwrap(),
            240 * 12_700
        );
        assert_eq!(
            ext.attribute("cy").unwrap().parse::<i64>().unwrap(),
            120 * 12_700
        );
    }
}
