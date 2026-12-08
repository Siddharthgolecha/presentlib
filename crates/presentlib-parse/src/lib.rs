//! HTML slide document and CSS stylesheet parser for presentlib.

pub mod css;
pub mod html;

use std::path::Path;

use presentlib_ir::Deck;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("I/O error reading '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("HTML parse error at {line}:{col}: {message}")]
    Html {
        line: usize,
        col: usize,
        message: String,
    },
    #[error("CSS parse error: {0}")]
    Css(String),
    #[cfg(feature = "script")]
    #[error("Script error: {0}")]
    Script(#[from] presentlib_script::ScriptError),
}

/// Parse a slide deck from an HTML string with an optional base directory for `<link>` stylesheets.
pub fn parse_deck_str(source: &str, base_dir: Option<&Path>) -> Result<Deck, ParseError> {
    html::parse_deck(source, base_dir)
}

/// Load and parse a slide deck from an `.html` file on disk.
pub fn parse_deck_file(path: &Path) -> Result<Deck, ParseError> {
    let content = std::fs::read_to_string(path).map_err(|source| ParseError::Io {
        path: path.display().to_string(),
        source,
    })?;
    parse_deck_str(&content, path.parent())
}
