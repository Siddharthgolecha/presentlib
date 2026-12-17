//! Bundled fonts, a predictable family fallback table and user-font management for hosts that
//! have no system fonts (the browser build) or want reproducible text measurement.
//!
//! # Why this crate exists
//!
//! The layout engine measures text with `cosmic-text`, which needs a font database. On native
//! targets that is the operating system's; on `wasm32-unknown-unknown` there is none and shaping
//! text with an empty database traps. This crate supplies a database made only of embedded,
//! SIL-OFL licensed faces ([`bundled_font_system`]) and decides which of them a requested family
//! maps to ([`FontCatalog`], [`resolve_family`]).
//!
//! # Using it
//!
//! ```ignore
//! use presentlib_fonts::{FontCatalog, bundled_font_system};
//! use presentlib_ir::FontResolver;
//!
//! let mut fonts = bundled_font_system();           // no OS fonts, locale en-US
//! let catalog = FontCatalog::from_font_system(&fonts);
//! let layout = presentlib_layout::layout_deck_with(
//!     &styled,
//!     presentlib_layout::LayoutOptions {
//!         font_system: Some(&mut fonts),
//!         font_resolver: Some(&catalog),
//!         ..Default::default()
//!     },
//! );
//! // Render with the SAME font system and resolver (see `presentlib_svg::SvgOptions`).
//! ```
//!
//! # Where resolution happens
//!
//! Exactly one place decides what a requested family means: [`FontResolver::resolve`]
//! (implemented by [`FontCatalog`]). Layout calls it when measuring, the SVG renderer calls it when
//! printing `font-family`, and both receive the same catalog, so the preview always shows the face
//! that was measured. The document itself is never rewritten: the PPTX keeps the *requested*
//! family (`<a:latin typeface="Helvetica Neue"/>`) because that is what PowerPoint users have.
//! Without a resolver nothing changes and the requested family is used verbatim.
//!
//! # Features
//!
//! * `bundled` (default): embed the font files (about 2.9 MB). Without it only [`FontCatalog`],
//!   [`add_user_font`] and [`list_faces`] are available and the host supplies its own faces.

mod catalog;

#[cfg(feature = "bundled")]
mod bundled;

use std::sync::Arc;

use cosmic_text::FontSystem;
use cosmic_text::fontdb::{Database, FaceInfo, ID, Source, Style};
use cosmic_text::ttf_parser;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use catalog::FontCatalog;
#[cfg(feature = "bundled")]
pub use catalog::resolve_family;
pub use presentlib_ir::{FontResolver, GenericFamily, Resolution, ResolutionKind};

/// Largest accepted user font file.
pub const MAX_USER_FONT_BYTES: usize = 16 * 1024 * 1024;
/// Cumulative byte limit across all distinct user font files in a font system.
pub const MAX_USER_FONT_TOTAL_BYTES: usize = 64 * 1024 * 1024;
/// Most faces a host may add with [`add_user_font`].
pub const MAX_USER_FACES: usize = 64;

/// Where a face came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FaceSource {
    /// Embedded in this crate.
    Bundled,
    /// Added at run time with [`add_user_font`].
    User,
}

/// One face in a font database. Serialises to the playground's `FontInfo` shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontFace {
    pub family: String,
    /// CSS weight, 100 to 900.
    pub weight: u16,
    pub italic: bool,
    pub monospaced: bool,
    pub source: FaceSource,
    /// Size of the font file that holds this face.
    pub bytes: usize,
}

/// Why a user font was rejected.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FontError {
    #[error("the font file is empty")]
    Empty,
    #[error("the font file is {size} bytes, over the {limit}-byte limit")]
    TooLarge { size: usize, limit: usize },
    #[error("WOFF/WOFF2 files are not supported; upload the TrueType or OpenType (.ttf/.otf) file")]
    UnsupportedContainer,
    #[error("not a valid TrueType/OpenType font: {0}")]
    NotAFont(String),
    #[error("the font has no usable family name")]
    Unnamed,
    #[error("at most {limit} user faces can be added")]
    TooManyFaces { limit: usize },
}

/// A [`FontSystem`] holding only the bundled faces: no operating-system fonts, locale `en-US`,
/// and the generic `sans-serif`, `serif` and `monospace` families set to Liberation Sans, Serif and
/// Mono. Font bytes are shared with the binary, not copied.
#[cfg(feature = "bundled")]
pub fn bundled_font_system() -> FontSystem {
    FontSystem::new_with_locale_and_db("en-US".to_string(), bundled_database())
}

/// Load bundled fallback faces and, for local projects, the host's installed fonts.
#[cfg(feature = "bundled")]
pub fn preview_font_system() -> FontSystem {
    #[cfg(not(target_arch = "wasm32"))]
    if presentlib_ir::security::allows_filesystem_assets() {
        let mut db = bundled_database();
        db.load_system_fonts();
        let locale = sys_locale::get_locale().unwrap_or_else(|| "en-US".into());
        return FontSystem::new_with_locale_and_db(locale, db);
    }
    bundled_font_system()
}

/// The bundled faces as a plain `fontdb` database (for hosts that build their own `FontSystem`).
#[cfg(feature = "bundled")]
pub fn bundled_database() -> Database {
    let mut db = Database::new();
    db.set_sans_serif_family("Liberation Sans");
    db.set_serif_family("Liberation Serif");
    db.set_monospace_family("Liberation Mono");
    for face in bundled::FACES {
        db.load_font_source(Source::Binary(Arc::new(face.data)));
    }
    db
}

/// Every face in `font_system`, sorted by family, weight, then upright before italic.
pub fn list_faces(font_system: &FontSystem) -> Vec<FontFace> {
    let db = font_system.db();
    let mut faces: Vec<FontFace> = db
        .faces()
        .filter(|info| !info.families.is_empty())
        .map(|info| {
            let bytes = db
                .with_face_data(info.id, |data, _| data.len())
                .unwrap_or_default();
            describe(info, source_of(&info.source), bytes)
        })
        .collect();
    faces.sort_by(|a, b| {
        (a.family.as_str(), a.weight, a.italic).cmp(&(b.family.as_str(), b.weight, b.italic))
    });
    faces
}

fn source_of(source: &Source) -> FaceSource {
    #[cfg(feature = "bundled")]
    if let Source::Binary(data) = source
        && bundled::is_bundled_data((**data).as_ref())
    {
        return FaceSource::Bundled;
    }
    let _ = source;
    FaceSource::User
}

/// Validate a TrueType/OpenType file (or collection) and add all its faces to `font_system`.
///
/// Returns the faces the file provides. Adding the same bytes twice is a no-op. A new face replaces
/// any installed face with the same family, weight and style, so an uploaded "Carlito" overrides the
/// bundled one. Rebuild the [`FontCatalog`] afterwards so a new family resolves to itself.
///
/// # Errors
///
/// [`FontError`] for empty, oversize, WOFF, malformed or unnamed files, and when
/// [`MAX_USER_FACES`] would be exceeded. On error the font system is unchanged.
pub fn add_user_font(
    font_system: &mut FontSystem,
    bytes: &[u8],
) -> Result<Vec<FontFace>, FontError> {
    validate_font_bytes(bytes)?;

    let mut staged = Database::new();
    staged.load_font_source(Source::Binary(Arc::new(bytes.to_vec())));
    let incoming: Vec<FaceInfo> = staged.faces().cloned().collect();
    if incoming.is_empty() {
        return Err(FontError::NotAFont("no readable face".to_string()));
    }
    if incoming.iter().any(|face| face.families.is_empty()) {
        return Err(FontError::Unnamed);
    }
    let provided: Vec<FontFace> = incoming
        .iter()
        .map(|face| describe(face, FaceSource::User, bytes.len()))
        .collect();

    let db = font_system.db();
    let duplicate = db.faces().any(|old| {
        matches!(&old.source, Source::Binary(data)
            if source_of(&old.source) == FaceSource::User && (**data).as_ref() == bytes)
    });
    if duplicate {
        return Ok(provided);
    }
    let user_faces = db
        .faces()
        .filter(|face| source_of(&face.source) == FaceSource::User)
        .count();
    if user_faces + incoming.len() > MAX_USER_FACES {
        return Err(FontError::TooManyFaces {
            limit: MAX_USER_FACES,
        });
    }
    let existing_bytes = total_user_font_bytes(db);
    let next_total = existing_bytes.saturating_add(bytes.len());
    if next_total > MAX_USER_FONT_TOTAL_BYTES {
        return Err(FontError::TooLarge {
            size: next_total,
            limit: MAX_USER_FONT_TOTAL_BYTES,
        });
    }

    let db = font_system.db_mut();
    for face in &incoming {
        let replaced: Vec<ID> = db
            .faces()
            .filter(|old| same_face(old, face))
            .map(|old| old.id)
            .collect();
        for id in replaced {
            db.remove_face(id);
        }
    }
    db.load_font_source(Source::Binary(Arc::new(bytes.to_vec())));
    Ok(provided)
}

fn total_user_font_bytes(db: &Database) -> usize {
    let mut seen_ptrs = std::collections::HashSet::new();
    let mut total = 0usize;
    for face in db.faces() {
        if source_of(&face.source) != FaceSource::User {
            continue;
        }
        if let Source::Binary(data) = &face.source {
            let slice = (**data).as_ref();
            if seen_ptrs.insert(slice.as_ptr() as usize) {
                total = total.saturating_add(slice.len());
            }
        }
    }
    total
}

fn describe(info: &FaceInfo, source: FaceSource, bytes: usize) -> FontFace {
    FontFace {
        family: info
            .families
            .first()
            .map(|(name, _)| name.clone())
            .unwrap_or_default(),
        weight: info.weight.0,
        italic: info.style != Style::Normal,
        monospaced: info.monospaced,
        source,
        bytes,
    }
}

fn same_face(a: &FaceInfo, b: &FaceInfo) -> bool {
    let family = |face: &FaceInfo| face.families.first().map(|(n, _)| n.to_ascii_lowercase());
    a.weight == b.weight
        && (a.style != Style::Normal) == (b.style != Style::Normal)
        && family(a) == family(b)
}

fn validate_font_bytes(bytes: &[u8]) -> Result<(), FontError> {
    if bytes.is_empty() {
        return Err(FontError::Empty);
    }
    if bytes.len() > MAX_USER_FONT_BYTES {
        return Err(FontError::TooLarge {
            size: bytes.len(),
            limit: MAX_USER_FONT_BYTES,
        });
    }
    if bytes.starts_with(b"wOFF") || bytes.starts_with(b"wOF2") {
        return Err(FontError::UnsupportedContainer);
    }
    let count = ttf_parser::fonts_in_collection(bytes).unwrap_or(1);
    if count == 0 {
        return Err(FontError::NotAFont("no readable face".to_string()));
    }
    if count as usize > MAX_USER_FACES {
        return Err(FontError::TooManyFaces {
            limit: MAX_USER_FACES,
        });
    }
    for index in 0..count {
        ttf_parser::Face::parse(bytes, index)
            .map_err(|err| FontError::NotAFont(err.to_string()))?;
    }
    Ok(())
}

#[cfg(all(test, feature = "bundled"))]
mod tests;
