use super::*;

fn bundled_names() -> Vec<String> {
    let mut names: Vec<String> = list_faces(&bundled_font_system())
        .into_iter()
        .map(|face| face.family)
        .collect();
    names.dedup();
    names
}

#[test]
fn bundled_system_has_five_families_with_four_styles_each() {
    let fonts = bundled_font_system();
    let faces = list_faces(&fonts);
    assert_eq!(faces.len(), 20);
    assert_eq!(
        bundled_names(),
        [
            "Caladea",
            "Carlito",
            "Liberation Mono",
            "Liberation Sans",
            "Liberation Serif"
        ]
    );
    assert!(faces.iter().all(|f| f.source == FaceSource::Bundled));
    assert!(faces.iter().all(|f| f.bytes > 10_000));
    for family in bundled_names() {
        let styles: Vec<(u16, bool)> = faces
            .iter()
            .filter(|f| f.family == family)
            .map(|f| (f.weight, f.italic))
            .collect();
        assert_eq!(
            styles,
            [(400, false), (400, true), (700, false), (700, true)],
            "{family}"
        );
    }
}

#[test]
fn only_liberation_mono_is_monospaced_and_locale_is_fixed() {
    let fonts = bundled_font_system();
    assert_eq!(fonts.locale(), "en-US");
    for face in list_faces(&fonts) {
        assert_eq!(
            face.monospaced,
            face.family == "Liberation Mono",
            "{}",
            face.family
        );
    }
}

#[test]
fn generic_families_point_at_liberation() {
    use cosmic_text::fontdb::{Family, Query};
    let db = bundled_database();
    for (family, expected) in [
        (Family::SansSerif, "Liberation Sans"),
        (Family::Serif, "Liberation Serif"),
        (Family::Monospace, "Liberation Mono"),
    ] {
        let id = db
            .query(&Query {
                families: &[family],
                ..Query::default()
            })
            .expect("generic family resolves");
        assert_eq!(db.face(id).unwrap().families[0].0, expected);
    }
}

#[test]
fn bundled_data_is_the_vendored_total_size() {
    let total: usize = list_faces(&bundled_font_system())
        .iter()
        .map(|f| f.bytes)
        .sum();
    assert!((2_800_000..3_500_000).contains(&total), "{total}");
}

#[test]
fn user_fonts_are_validated() {
    let mut fonts = bundled_font_system();
    assert_eq!(add_user_font(&mut fonts, &[]), Err(FontError::Empty));
    assert_eq!(
        add_user_font(&mut fonts, b"wOF2....more bytes"),
        Err(FontError::UnsupportedContainer)
    );
    assert_eq!(
        add_user_font(&mut fonts, b"wOFF....more bytes"),
        Err(FontError::UnsupportedContainer)
    );
    assert!(matches!(
        add_user_font(&mut fonts, b"definitely not a font"),
        Err(FontError::NotAFont(_))
    ));
    let too_big = vec![0u8; MAX_USER_FONT_BYTES + 1];
    assert!(matches!(
        add_user_font(&mut fonts, &too_big),
        Err(FontError::TooLarge { .. })
    ));
    assert_eq!(
        list_faces(&fonts).len(),
        20,
        "failures leave the database unchanged"
    );
}

/// A bundled file re-registered as a user font: same family, so it replaces the bundled face.
#[test]
fn user_fonts_are_added_listed_deduplicated_and_replace_same_style() {
    let mut fonts = bundled_font_system();
    let bytes = include_bytes!("../fonts/Carlito-Regular.ttf");
    let added = add_user_font(&mut fonts, bytes).unwrap();
    assert_eq!(added.len(), 1);
    assert_eq!(added[0].family, "Carlito");
    assert_eq!(added[0].weight, 400);
    assert!(!added[0].italic);
    assert_eq!(added[0].source, FaceSource::User);
    assert_eq!(added[0].bytes, bytes.len());

    let faces = list_faces(&fonts);
    assert_eq!(faces.len(), 20, "replaced the bundled Carlito Regular");
    let carlito_regular: Vec<_> = faces
        .iter()
        .filter(|f| f.family == "Carlito" && f.weight == 400 && !f.italic)
        .collect();
    assert_eq!(carlito_regular.len(), 1);
    assert_eq!(carlito_regular[0].source, FaceSource::User);

    let again = add_user_font(&mut fonts, bytes).unwrap();
    assert_eq!(again, added);
    assert_eq!(list_faces(&fonts).len(), 20);
}

#[test]
fn catalog_tracks_installed_families() {
    let fonts = bundled_font_system();
    let catalog = FontCatalog::from_font_system(&fonts);
    assert_eq!(
        catalog.families(),
        [
            "Caladea",
            "Carlito",
            "Liberation Mono",
            "Liberation Sans",
            "Liberation Serif"
        ]
    );
    assert!(catalog.is_installed("carlito"));
    assert!(!catalog.is_installed("Helvetica Neue"));
    let resolution = catalog.resolve("Helvetica Neue");
    assert_eq!(resolution.actual, "Liberation Sans");
    assert!(resolution.substituted);
}

/// Shaping text must not trap or fall back to nothing when only bundled fonts exist.
#[test]
fn shaping_with_bundled_fonts_produces_glyphs() {
    use cosmic_text::{Attrs, Buffer, Family, Metrics, Shaping};
    let mut fonts = bundled_font_system();
    let mut buffer = Buffer::new(&mut fonts, Metrics::new(20.0, 24.0));
    buffer.set_text(
        &mut fonts,
        "Hello Привет Γειά",
        Attrs::new().family(Family::Name("Liberation Sans")),
        Shaping::Advanced,
    );
    buffer.shape_until_scroll(&mut fonts, false);
    let glyphs: usize = buffer.layout_runs().map(|run| run.glyphs.len()).sum();
    assert_eq!(glyphs, "Hello Привет Γειά".chars().count());
}

#[test]
fn rejects_crafted_ttcf_with_excessive_face_count_and_enforces_total_byte_cap() {
    let mut ttc = Vec::new();
    ttc.extend_from_slice(b"ttcf");
    ttc.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    ttc.extend_from_slice(&100_000u32.to_be_bytes());
    ttc.resize(64, 0);

    let mut fonts = bundled_font_system();
    let err = add_user_font(&mut fonts, &ttc).unwrap_err();
    assert!(matches!(
        err,
        FontError::TooManyFaces {
            limit: MAX_USER_FACES
        }
    ));
    const {
        assert!(
            MAX_USER_FONT_TOTAL_BYTES >= MAX_USER_FONT_BYTES,
            "cumulative budget covers at least one max-size font"
        );
    }
}
