use std::io::Cursor;
use std::path::{Path, PathBuf};

use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy, read_asset};
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_str;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

#[test]
fn untrusted_decks_are_static_and_use_only_virtual_assets() {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join("disk.html"), "<p>Disk content</p>").unwrap();
    let options = CompileOptions {
        security: SecurityPolicy::untrusted(),
        virtual_assets: [
            ("slides/one.html", r#"<include src="../parts/body.html"/>"#),
            ("parts/body.html", r#"<p id="label">Virtual content</p><image src="tile.svg" width="24pt" height="24pt"/>"#),
            ("slides/deck.css", "#label { color: #163072 }"),
            ("tile.svg", r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>"#),
        ].into_iter().map(|(path, content)| (PathBuf::from(path), content.as_bytes().into())).collect(),
        ..CompileOptions::default()
    };
    options.run(|| {
        let html = r#"<deck><script>throw new Error('templates are disabled');</script>
          <link href="slides/deck.css" rel="stylesheet"/><slide src="slides/one.html"/></deck>"#;
        let deck = parse_deck_str(html, None).unwrap();
        let layout = layout_deck_with(&style_deck(&deck), LayoutOptions::default());
        let svg = &render_deck_svgs(&layout, SvgOptions::default())[0];
        assert!(svg.contains("Virtual content") && svg.contains("#163072"));
        assert!(svg.contains("data:image/svg+xml;base64,"));
        let bytes = render_pptx_bytes(&layout, None).unwrap();
        let mut pkg = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert!(pkg.by_name("ppt/media/image2.svg").is_ok());
        assert!(read_asset(Some(temp.path()), Path::new("disk.html")).is_err());
        assert!(
            parse_deck_str(
                r#"<deck><include src="disk.html"/></deck>"#,
                Some(temp.path())
            )
            .is_err()
        );
    });
    assert!(read_asset(Some(temp.path()), Path::new("disk.html")).is_ok());
}

#[test]
fn restricted_profiles_cannot_opt_into_external_assets_or_network_images() {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    let outside = temp.path().join("shared");
    std::fs::create_dir(&project).unwrap();
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("theme.css"), ".card { color: red }").unwrap();
    let path = Path::new("../shared/theme.css");
    assert!(read_asset(Some(&project), path).is_err());
    assert!(
        SecurityPolicy::restricted()
            .with_external_asset_root(outside.clone())
            .is_err()
    );
    assert!(
        SecurityPolicy::untrusted()
            .with_network_image_references()
            .is_err()
    );
    CompileOptions {
        security: SecurityPolicy::trusted_local()
            .with_external_asset_root(outside)
            .unwrap(),
        ..CompileOptions::default()
    }
    .run(|| assert!(read_asset(Some(&project), path).is_ok()));
    assert!(read_asset(Some(&project), path).is_err());
}

#[test]
fn compiler_budgets_apply_to_html_assets_and_archive_parts() {
    let options = CompileOptions {
        limits: ResourceLimits {
            html_depth: 2,
            asset_bytes: 4,
            zip_part_bytes: 4,
            ..ResourceLimits::default()
        },
        virtual_assets: [(PathBuf::from("deck.css"), b"six bytes".as_slice().into())].into(),
        ..CompileOptions::default()
    };
    options.run(|| {
        let html = "<deck><slide><box><box/></box></slide></deck>";
        assert!(
            parse_deck_str(html, None)
                .unwrap_err()
                .to_string()
                .contains("nesting")
        );
        assert!(read_asset(None, Path::new("deck.css")).is_err());
        let mut remaining = 1_000;
        assert!(presentlib_ir::security::read_zip_part(&b"short"[..], 2, &mut remaining).is_err());
        assert_eq!(remaining, 1_000);
    });
}

#[test]
fn restricted_layout_does_not_call_the_host_diagram_provider() {
    use presentlib_layout::diagram::{DiagramProvider, DiagramRequest, RenderedDiagram};
    use presentlib_layout::layout_deck_with_diagram_provider;

    struct Provider;
    impl DiagramProvider for Provider {
        fn render(&self, _: &str, _: &DiagramRequest<'_>) -> Result<RenderedDiagram, String> {
            panic!("restricted input reached an external provider");
        }
    }

    CompileOptions {
        security: SecurityPolicy::restricted(),
        ..CompileOptions::default()
    }
    .run(|| {
        let deck = parse_deck_str(
            r#"<deck><slide><diagram engine="custom">A to B</diagram></slide></deck>"#,
            None,
        )
        .unwrap();
        let layout = layout_deck_with_diagram_provider(
            &style_deck(&deck),
            LayoutOptions::default(),
            Some(&Provider),
        );
        assert!(layout.diagnostics.iter().any(|diagnostic| {
            diagnostic
                .message
                .contains("external diagram providers are disabled")
        }));
    });
}
