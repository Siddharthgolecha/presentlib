//! The vendored font files, embedded with `include_bytes!` (feature `bundled`).
//!
//! Family, weight and style are read from the font files themselves when they are loaded into
//! the database, so only the bytes are listed here.

/// One embedded face.
pub(crate) struct BundledFace {
    pub data: &'static [u8],
}

macro_rules! face {
    ($file:literal) => {
        BundledFace {
            data: include_bytes!(concat!("../fonts/", $file)),
        }
    };
}

/// Every bundled face: Liberation Sans/Serif/Mono and Carlito/Caladea, four styles each.
pub(crate) static FACES: &[BundledFace] = &[
    face!("LiberationSans-Regular.ttf"),
    face!("LiberationSans-Bold.ttf"),
    face!("LiberationSans-Italic.ttf"),
    face!("LiberationSans-BoldItalic.ttf"),
    face!("LiberationSerif-Regular.ttf"),
    face!("LiberationSerif-Bold.ttf"),
    face!("LiberationSerif-Italic.ttf"),
    face!("LiberationSerif-BoldItalic.ttf"),
    face!("LiberationMono-Regular.ttf"),
    face!("LiberationMono-Bold.ttf"),
    face!("LiberationMono-Italic.ttf"),
    face!("LiberationMono-BoldItalic.ttf"),
    face!("Carlito-Regular.ttf"),
    face!("Carlito-Bold.ttf"),
    face!("Carlito-Italic.ttf"),
    face!("Carlito-BoldItalic.ttf"),
    face!("Caladea-Regular.ttf"),
    face!("Caladea-Bold.ttf"),
    face!("Caladea-Italic.ttf"),
    face!("Caladea-BoldItalic.ttf"),
];

/// Whether `data` is one of the embedded font files (compared by address, not content).
pub(crate) fn is_bundled_data(data: &[u8]) -> bool {
    FACES.iter().any(|face| {
        std::ptr::eq(face.data.as_ptr(), data.as_ptr()) && face.data.len() == data.len()
    })
}
