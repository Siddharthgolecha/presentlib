//! Font-family resolution contract shared by layout and SVG rendering.
//!
//! Layout measures text with a family name and the SVG renderer prints one. If they disagree the
//! preview wraps differently from the measured layout. Hosts can pass the same
//! [`FontResolver`] to both stages to pick a particular face. The `presentlib-fonts` crate
//! provides the standard implementation backed by the bundled fonts.
//!
//! The resolver never rewrites the document: PPTX output keeps the *requested* family because that
//! is the font PowerPoint users have.

use std::fmt::Debug;

use serde::{Deserialize, Serialize};

use crate::ThemeFont;

/// One candidate from an ordered CSS font-family list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FontChoice {
    pub family: String,
    pub theme: Option<ThemeFont>,
}

/// CSS generic family a resolved face belongs to; the last entry of an SVG `font-family` stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GenericFamily {
    SansSerif,
    Serif,
    Monospace,
}

impl GenericFamily {
    /// The CSS keyword.
    pub fn css(self) -> &'static str {
        match self {
            Self::SansSerif => "sans-serif",
            Self::Serif => "serif",
            Self::Monospace => "monospace",
        }
    }
}

/// Why a requested family resolved the way it did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ResolutionKind {
    /// The family is installed (bundled or user-added), matched case-insensitively.
    Installed,
    /// A well-known name mapped through the alias table (`Helvetica Neue` to a metric-compatible face).
    Alias,
    /// A CSS generic keyword (`sans-serif`, `monospace`, ...).
    Generic,
    /// Unknown family; the default sans face was used.
    Fallback,
}

/// The outcome of resolving one requested family name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Resolution {
    /// Family exactly as the document asked for it.
    pub requested: String,
    /// Installed family used for measuring and previews.
    pub actual: String,
    /// `true` when `actual` differs from `requested`.
    pub substituted: bool,
    pub kind: ResolutionKind,
    /// Generic family used as the final SVG fallback.
    pub generic: GenericFamily,
}

impl Resolution {
    /// The SVG/CSS `font-family` value: resolved family first (the one layout measured with), then
    /// the requested family when different, then the generic keyword. Names are quoted when they
    /// are not plain identifiers.
    pub fn css_stack(&self) -> String {
        let mut stack = css_family(&self.actual);
        if self.substituted && !is_generic_keyword(&self.requested) {
            stack.push_str(", ");
            stack.push_str(&css_family(&self.requested));
        }
        stack.push_str(", ");
        stack.push_str(self.generic.css());
        stack
    }
}

fn is_generic_keyword(name: &str) -> bool {
    matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "serif" | "sans-serif" | "monospace" | "cursive" | "fantasy" | "system-ui"
    )
}

/// A family name as a CSS `<family-name>`: bare when every word is an identifier, else quoted.
/// Quotes and backslashes inside the name are escaped; the caller XML-escapes the whole value.
pub fn css_family(name: &str) -> String {
    let bare = !name.is_empty()
        && name.split(' ').all(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        });
    if bare {
        name.to_string()
    } else {
        let mut escaped = String::with_capacity(name.len() + 2);
        escaped.push('"');
        for ch in name.chars() {
            match ch {
                '\0' | '\n' | '\r' | '\x0c' => escaped.push(' '),
                '\\' => escaped.push_str("\\\\"),
                '"' => escaped.push_str("\\\""),
                _ => escaped.push(ch),
            }
        }
        escaped.push('"');
        escaped
    }
}

/// Maps a requested family to one the host can actually shape. Implementations must be
/// deterministic and idempotent (resolving an `actual` family returns it unchanged).
pub trait FontResolver: Debug + Send + Sync {
    fn resolve(&self, requested: &str) -> Resolution;
}

/// A resolver that also treats the given families as installed.
///
/// Layout wraps the host's resolver with the deck's `@font-face` families (loaded into the font
/// database during layout, after the host built its catalog) so they are never substituted.
#[derive(Debug)]
pub struct WithLoadedFamilies<'a> {
    inner: &'a dyn FontResolver,
    loaded: Vec<String>,
}

impl<'a> WithLoadedFamilies<'a> {
    pub fn new<I, S>(inner: &'a dyn FontResolver, loaded: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            inner,
            loaded: loaded
                .into_iter()
                .map(|name| name.as_ref().trim().to_ascii_lowercase())
                .collect(),
        }
    }
}

impl FontResolver for WithLoadedFamilies<'_> {
    fn resolve(&self, requested: &str) -> Resolution {
        let mut resolution = self.inner.resolve(requested);
        if self.loaded.contains(&requested.trim().to_ascii_lowercase()) {
            resolution.actual = requested.trim().to_string();
            resolution.substituted = false;
            resolution.kind = ResolutionKind::Installed;
        }
        resolution
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolution(requested: &str, actual: &str, generic: GenericFamily) -> Resolution {
        Resolution {
            requested: requested.into(),
            actual: actual.into(),
            substituted: requested != actual,
            kind: ResolutionKind::Alias,
            generic,
        }
    }

    #[test]
    fn stack_lists_actual_requested_then_generic() {
        let r = resolution(
            "Helvetica Neue",
            "Liberation Sans",
            GenericFamily::SansSerif,
        );
        assert_eq!(r.css_stack(), "Liberation Sans, Helvetica Neue, sans-serif");
    }

    #[test]
    fn stack_quotes_non_identifier_names_and_skips_duplicates() {
        let r = resolution(
            "IBM Plex Sans 2",
            "Liberation Sans",
            GenericFamily::SansSerif,
        );
        assert_eq!(
            r.css_stack(),
            "Liberation Sans, \"IBM Plex Sans 2\", sans-serif"
        );
        let same = resolution("Carlito", "Carlito", GenericFamily::SansSerif);
        assert_eq!(same.css_stack(), "Carlito, sans-serif");
        let generic = resolution("monospace", "Liberation Mono", GenericFamily::Monospace);
        assert_eq!(generic.css_stack(), "Liberation Mono, monospace");
    }

    #[test]
    fn stack_escapes_quotes() {
        let r = resolution("A\"B", "Liberation Sans", GenericFamily::SansSerif);
        assert!(r.css_stack().contains("\"A\\\"B\""));
    }
}
