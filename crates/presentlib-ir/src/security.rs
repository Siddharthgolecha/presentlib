//! Shared input validation and bounded reads for presentation compilation.

use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Authored links may target a slide anchor or an explicit, approved URI scheme.
pub fn safe_hyperlink(href: &str) -> bool {
    if href.is_empty() || href.trim() != href || href.chars().any(char::is_control) {
        return false;
    }
    if href.starts_with('#') {
        return href.len() > 1;
    }
    let Some((scheme, rest)) = href.split_once(':') else {
        return false;
    };
    !rest.is_empty()
        && ["http", "https", "mailto", "tel"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
}

/// Resolve a regular file inside the canonical asset directory. This is not
/// race-free containment against an attacker who can modify the filesystem.
pub fn resolve_confined_path(base: Option<&Path>, path: &Path) -> io::Result<PathBuf> {
    let root = base
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .canonicalize()?;
    let file = root.join(path).canonicalize()?;
    if !file.starts_with(&root) || !file.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "asset is not a regular file inside the project directory",
        ));
    }
    Ok(file)
}

pub const MAX_ZIP_PART_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_ZIP_TOTAL_BYTES: u64 = 512 * 1024 * 1024;

/// Shared decompressed-byte budget. Charge actual reads, not only ZIP metadata.
pub fn read_zip_part(
    reader: impl Read,
    declared: u64,
    remaining: &mut u64,
) -> io::Result<Vec<u8>> {
    let limit = MAX_ZIP_PART_BYTES.min(*remaining);
    if declared > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ZIP decompression limit exceeded",
        ));
    }
    let mut bytes = Vec::with_capacity(declared.min(4 * 1024 * 1024) as usize);
    reader.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "ZIP decompression limit exceeded",
        ));
    }
    *remaining -= bytes.len() as u64;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyperlink_scheme_is_allowlisted() {
        for href in [
            "https://example.org",
            "HTTP://example.org",
            "mailto:a@b.test",
            "#slide-2",
        ] {
            assert!(safe_hyperlink(href));
        }
        for href in [
            "javascript:alert(1)",
            "data:text/html,test",
            "file:///tmp/a",
            "//host/a",
            " javaScript:x",
            "java\nscript:x",
            "",
        ] {
            assert!(!safe_hyperlink(href));
        }
    }

    #[test]
    fn zip_budget_checks_actual_bytes_and_metadata() {
        let mut remaining = 4;
        assert!(read_zip_part(&b"abc"[..], 3, &mut remaining).is_ok());
        assert_eq!(remaining, 1);
        assert!(read_zip_part(&b"ab"[..], 0, &mut remaining).is_err());
        assert!(read_zip_part(&b""[..], 2, &mut remaining).is_err());
    }
}
