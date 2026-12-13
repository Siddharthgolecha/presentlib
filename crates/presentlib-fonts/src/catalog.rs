//! Predictable family fallback: the alias table and [`FontCatalog`], the standard [`FontResolver`].
//!
//! Resolution order for a requested family name (case-insensitive, quotes stripped):
//!
//! 1. an **installed** family (bundled or added with [`crate::add_user_font`]) is used as is;
//! 2. a CSS **generic** keyword (`sans-serif`, `monospace`, `system-ui`, ...) maps to the bundled
//!    sans / serif / mono face;
//! 3. a well-known **alias** (`Helvetica Neue`, `Menlo`, `Calibri`, ...) maps to a metric-compatible
//!    bundled face;
//! 4. anything else falls back to Liberation Sans.
//!
//! A target that is not installed (for example in a build without the `bundled` feature) is never
//! returned: the requested name is passed through unchanged so the host font database decides.

use std::collections::HashMap;

use cosmic_text::FontSystem;
use presentlib_ir::{FontResolver, GenericFamily, Resolution, ResolutionKind};

pub(crate) const SANS: &str = "Liberation Sans";
pub(crate) const SERIF: &str = "Liberation Serif";
pub(crate) const MONO: &str = "Liberation Mono";
pub(crate) const CALIBRI_METRIC: &str = "Carlito";
pub(crate) const CAMBRIA_METRIC: &str = "Caladea";

/// Names mapped to a bundled family. Lower case; compared after trimming and quote stripping.
const ALIASES: &[(&str, &str)] = &[
    // Sans-serif: Liberation Sans is metric-compatible with Arial and Helvetica.
    ("helvetica neue", SANS),
    ("helvetica", SANS),
    ("arial", SANS),
    ("arial nova", SANS),
    ("segoe ui", SANS),
    ("inter", SANS),
    ("roboto", SANS),
    ("sf pro", SANS),
    ("sf pro text", SANS),
    ("sf pro display", SANS),
    ("san francisco", SANS),
    ("verdana", SANS),
    ("tahoma", SANS),
    ("trebuchet ms", SANS),
    ("open sans", SANS),
    ("lato", SANS),
    ("noto sans", SANS),
    ("source sans pro", SANS),
    ("ibm plex sans", SANS),
    ("calibri light", CALIBRI_METRIC),
    // Metric-compatible Office families.
    ("calibri", CALIBRI_METRIC),
    ("cambria", CAMBRIA_METRIC),
    // Serif: Liberation Serif is metric-compatible with Times New Roman.
    ("times new roman", SERIF),
    ("times", SERIF),
    ("georgia", SERIF),
    ("garamond", SERIF),
    ("palatino", SERIF),
    ("palatino linotype", SERIF),
    ("book antiqua", SERIF),
    ("baskerville", SERIF),
    ("constantia", SERIF),
    ("ibm plex serif", SERIF),
    // Monospace: Liberation Mono is metric-compatible with Courier New.
    ("menlo", MONO),
    ("consolas", MONO),
    ("courier new", MONO),
    ("courier", MONO),
    ("monaco", MONO),
    ("sf mono", MONO),
    ("lucida console", MONO),
    ("cascadia code", MONO),
    ("cascadia mono", MONO),
    ("fira code", MONO),
    ("fira mono", MONO),
    ("jetbrains mono", MONO),
    ("source code pro", MONO),
    ("ibm plex mono", MONO),
    ("dejavu sans mono", MONO),
];

/// CSS generic keywords and the bundled family each one resolves to.
const GENERICS: &[(&str, &str)] = &[
    ("sans-serif", SANS),
    ("system-ui", SANS),
    ("ui-sans-serif", SANS),
    ("-apple-system", SANS),
    ("blinkmacsystemfont", SANS),
    ("cursive", SANS),
    ("fantasy", SANS),
    ("serif", SERIF),
    ("ui-serif", SERIF),
    ("monospace", MONO),
    ("ui-monospace", MONO),
];

/// What the catalog knows about one installed family.
#[derive(Debug, Clone)]
struct Installed {
    canonical: String,
    generic: GenericFamily,
}

/// The set of installed families plus the alias table: the standard [`FontResolver`].
///
/// Build one from the same [`FontSystem`] that layout and SVG use
/// ([`FontCatalog::from_font_system`]) so a resolved family always names a face that exists there.
/// Rebuild it after adding fonts; construction only walks the face list.
#[derive(Debug, Clone, Default)]
pub struct FontCatalog {
    installed: HashMap<String, Installed>,
}

impl FontCatalog {
    /// Catalog of every family currently in `font_system`.
    pub fn from_font_system(font_system: &FontSystem) -> Self {
        let mut installed: HashMap<String, Installed> = HashMap::new();
        for face in font_system.db().faces() {
            let Some((family, _)) = face.families.first() else {
                continue;
            };
            let generic = generic_of(family, face.monospaced);
            installed
                .entry(key(family))
                .and_modify(|known| {
                    if face.monospaced {
                        known.generic = GenericFamily::Monospace;
                    }
                })
                .or_insert(Installed {
                    canonical: family.clone(),
                    generic,
                });
        }
        Self { installed }
    }

    /// Catalog of the bundled families only.
    #[cfg(feature = "bundled")]
    pub fn bundled() -> Self {
        Self::from_font_system(&crate::bundled_font_system())
    }

    /// Whether `family` (case-insensitive) is installed.
    pub fn is_installed(&self, family: &str) -> bool {
        self.installed.contains_key(&key(family))
    }

    /// Installed family names, sorted.
    pub fn families(&self) -> Vec<&str> {
        let mut names: Vec<&str> = self
            .installed
            .values()
            .map(|i| i.canonical.as_str())
            .collect();
        names.sort_unstable();
        names
    }

    fn target(&self, name: &str) -> Option<&Installed> {
        self.installed.get(&key(name))
    }
}

impl FontResolver for FontCatalog {
    fn resolve(&self, requested: &str) -> Resolution {
        let wanted = key(requested);
        let (target, kind) = if let Some(installed) = self.installed.get(&wanted) {
            return Resolution {
                requested: requested.to_string(),
                actual: installed.canonical.clone(),
                substituted: false,
                kind: ResolutionKind::Installed,
                generic: installed.generic,
            };
        } else if let Some((_, to)) = GENERICS.iter().find(|(name, _)| *name == wanted) {
            (*to, ResolutionKind::Generic)
        } else if let Some((_, to)) = ALIASES.iter().find(|(name, _)| *name == wanted) {
            (*to, ResolutionKind::Alias)
        } else {
            (SANS, ResolutionKind::Fallback)
        };
        match self.target(target) {
            Some(installed) => Resolution {
                requested: requested.to_string(),
                actual: installed.canonical.clone(),
                substituted: true,
                kind,
                generic: installed.generic,
            },
            None => Resolution {
                requested: requested.to_string(),
                actual: requested.to_string(),
                substituted: false,
                kind: ResolutionKind::Installed,
                generic: guess_generic(&wanted),
            },
        }
    }
}

/// Resolve `requested` against the bundled families only.
///
/// Use [`FontCatalog::from_font_system`] when user fonts may be installed.
#[cfg(feature = "bundled")]
pub fn resolve_family(requested: &str) -> Resolution {
    use std::sync::OnceLock;
    static CATALOG: OnceLock<FontCatalog> = OnceLock::new();
    CATALOG.get_or_init(FontCatalog::bundled).resolve(requested)
}

fn key(name: &str) -> String {
    name.trim()
        .trim_matches(|c| c == '"' || c == '\'')
        .trim()
        .to_ascii_lowercase()
}

fn generic_of(family: &str, monospaced: bool) -> GenericFamily {
    if monospaced {
        GenericFamily::Monospace
    } else {
        guess_generic(&key(family))
    }
}

/// Generic family implied by a (lower-case) name, defaulting to sans-serif.
fn guess_generic(name: &str) -> GenericFamily {
    if GENERICS
        .iter()
        .chain(ALIASES)
        .find(|(alias, _)| *alias == name)
        .is_some_and(|(_, to)| *to == MONO)
        || name.contains("mono")
        || name.contains("courier")
    {
        GenericFamily::Monospace
    } else if name.contains("serif") && !name.contains("sans")
        || matches!(name, "cambria" | "caladea")
        || ALIASES
            .iter()
            .any(|(alias, to)| *alias == name && *to == SERIF)
    {
        GenericFamily::Serif
    } else {
        GenericFamily::SansSerif
    }
}

#[cfg(all(test, feature = "bundled"))]
mod tests {
    use super::*;

    fn actual(requested: &str) -> (String, bool, ResolutionKind) {
        let r = resolve_family(requested);
        (r.actual, r.substituted, r.kind)
    }

    #[test]
    fn aliases_map_to_metric_compatible_bundled_faces() {
        for (requested, expected) in [
            ("Helvetica Neue", "Liberation Sans"),
            ("Helvetica", "Liberation Sans"),
            ("Arial", "Liberation Sans"),
            ("Segoe UI", "Liberation Sans"),
            ("Inter", "Liberation Sans"),
            ("IBM Plex Sans", "Liberation Sans"),
            ("Calibri", "Carlito"),
            ("Cambria", "Caladea"),
            ("Times New Roman", "Liberation Serif"),
            ("Georgia", "Liberation Serif"),
            ("Menlo", "Liberation Mono"),
            ("Consolas", "Liberation Mono"),
            ("Courier New", "Liberation Mono"),
            ("Monaco", "Liberation Mono"),
        ] {
            let (actual, substituted, kind) = actual(requested);
            assert_eq!(actual, expected, "{requested}");
            assert!(substituted, "{requested}");
            assert_eq!(kind, ResolutionKind::Alias, "{requested}");
        }
    }

    #[test]
    fn generic_keywords_and_unknown_families_fall_back_predictably() {
        assert_eq!(actual("sans-serif").0, "Liberation Sans");
        assert_eq!(actual("system-ui").0, "Liberation Sans");
        assert_eq!(actual("serif").0, "Liberation Serif");
        assert_eq!(actual("monospace").0, "Liberation Mono");
        let (name, substituted, kind) = actual("Totally Unknown Font");
        assert_eq!(name, "Liberation Sans");
        assert!(substituted);
        assert_eq!(kind, ResolutionKind::Fallback);
    }

    #[test]
    fn installed_families_resolve_to_themselves_case_insensitively() {
        let r = resolve_family("  \"liberation SANS\" ");
        assert_eq!(r.actual, "Liberation Sans");
        assert!(!r.substituted);
        assert_eq!(r.kind, ResolutionKind::Installed);
        assert!(!resolve_family("Carlito").substituted);
    }

    #[test]
    fn generics_follow_the_resolved_face() {
        assert_eq!(resolve_family("Menlo").generic, GenericFamily::Monospace);
        assert_eq!(resolve_family("Georgia").generic, GenericFamily::Serif);
        assert_eq!(resolve_family("Cambria").generic, GenericFamily::Serif);
        assert_eq!(
            resolve_family("Helvetica").generic,
            GenericFamily::SansSerif
        );
        assert_eq!(resolve_family("Calibri").generic, GenericFamily::SansSerif);
    }

    #[test]
    fn resolution_is_idempotent() {
        for requested in ["Helvetica Neue", "Menlo", "Nope", "serif"] {
            let first = resolve_family(requested);
            let second = resolve_family(&first.actual);
            assert_eq!(second.actual, first.actual);
            assert!(!second.substituted);
        }
    }

    #[test]
    fn css_stack_for_a_substitution() {
        assert_eq!(
            resolve_family("Helvetica Neue").css_stack(),
            "Liberation Sans, Helvetica Neue, sans-serif"
        );
        assert_eq!(
            resolve_family("Menlo").css_stack(),
            "Liberation Mono, Menlo, monospace"
        );
        assert_eq!(
            resolve_family("Liberation Serif").css_stack(),
            "Liberation Serif, serif"
        );
    }

    #[test]
    fn missing_targets_pass_the_requested_name_through() {
        let empty = FontCatalog::default();
        let r = empty.resolve("Helvetica Neue");
        assert_eq!(r.actual, "Helvetica Neue");
        assert!(!r.substituted);
    }
}
