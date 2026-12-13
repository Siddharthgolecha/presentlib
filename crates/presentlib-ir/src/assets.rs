//! Host-provided asset resolution (images, fonts, stylesheets, includes).
//!
//! Compiler stages never need to know *where* bytes come from. Native callers keep using the
//! filesystem ([`FsAssets`]); browsers, Python hosts and tests hand the compiler an in-memory
//! project ([`MemoryAssets`]). A future virtual filesystem only has to implement
//! [`AssetProvider`].
//!
//! Paths are project-relative, `/`-separated and case-sensitive. [`normalize_asset_path`] is the
//! single place that decides what a path means, so every provider rejects the same escapes.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use thiserror::Error;

/// Reads project files by project-relative path.
pub trait AssetProvider {
    /// File contents, or `None` when the asset does not exist or the path is not allowed.
    fn read(&self, path: &str) -> Option<Vec<u8>>;

    /// Whether [`AssetProvider::read`] would succeed.
    fn exists(&self, path: &str) -> bool {
        self.read(path).is_some()
    }

    /// UTF-8 text contents.
    fn read_text(&self, path: &str) -> Option<String> {
        String::from_utf8(self.read(path)?).ok()
    }
}

/// Why an asset could not be stored.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AssetError {
    #[error("invalid asset path '{0}': must be project-relative and stay inside the project")]
    InvalidPath(String),
    #[error("asset '{path}' is {size} bytes, over the {limit}-byte per-asset limit")]
    AssetTooLarge {
        path: String,
        size: usize,
        limit: usize,
    },
    #[error("project assets would use {total} bytes, over the {limit}-byte total limit")]
    TotalTooLarge { total: usize, limit: usize },
    #[error("project would contain {count} assets, over the {limit}-asset limit")]
    TooManyAssets { count: usize, limit: usize },
}

/// Normalise a project-relative path: `\` becomes `/`, `.` and empty segments disappear, `..`
/// pops a segment. Absolute paths, drive letters, URL schemes, NUL bytes and paths that climb out
/// of the project return `None`.
pub fn normalize_asset_path(path: &str) -> Option<String> {
    if path.is_empty() || path.contains('\0') {
        return None;
    }
    let path = path.replace('\\', "/");
    if path.starts_with('/') || path.contains("://") || path.starts_with("data:") {
        return None;
    }
    let mut parts: Vec<&str> = Vec::new();
    for (i, segment) in path.split('/').enumerate() {
        match segment {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s if i == 0 && s.len() == 2 && s.ends_with(':') => return None,
            s => parts.push(s),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Resolve `reference` (as written in a document) against the project-relative directory `dir`
/// of the file that contains it. `dir` is `""` for the project root.
pub fn resolve_relative(dir: &str, reference: &str) -> Option<String> {
    if dir.is_empty() {
        normalize_asset_path(reference)
    } else {
        normalize_asset_path(&format!("{dir}/{reference}"))
    }
}

/// Limits enforced by [`MemoryAssets`]. Defaults suit a browser tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssetLimits {
    pub max_asset_bytes: usize,
    pub max_total_bytes: usize,
    pub max_assets: usize,
}

impl Default for AssetLimits {
    fn default() -> Self {
        Self {
            max_asset_bytes: 16 * 1024 * 1024,
            max_total_bytes: 64 * 1024 * 1024,
            max_assets: 512,
        }
    }
}

/// An in-memory project: a map from normalised path to bytes. Cloning is cheap (bytes are shared).
#[derive(Debug, Clone, Default)]
pub struct MemoryAssets {
    files: BTreeMap<String, Arc<[u8]>>,
    total_bytes: usize,
    limits: AssetLimits,
}

impl MemoryAssets {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limits(limits: AssetLimits) -> Self {
        Self {
            limits,
            ..Self::default()
        }
    }

    /// Store `bytes` at `path`, replacing any previous file. Returns the normalised path.
    pub fn insert(&mut self, path: &str, bytes: Vec<u8>) -> Result<String, AssetError> {
        let key =
            normalize_asset_path(path).ok_or_else(|| AssetError::InvalidPath(path.to_string()))?;
        if bytes.len() > self.limits.max_asset_bytes {
            return Err(AssetError::AssetTooLarge {
                path: key,
                size: bytes.len(),
                limit: self.limits.max_asset_bytes,
            });
        }
        let previous = self.files.get(&key).map_or(0, |f| f.len());
        let count = self.files.len() + usize::from(previous == 0 && !self.files.contains_key(&key));
        if count > self.limits.max_assets {
            return Err(AssetError::TooManyAssets {
                count,
                limit: self.limits.max_assets,
            });
        }
        let total = self.total_bytes - previous + bytes.len();
        if total > self.limits.max_total_bytes {
            return Err(AssetError::TotalTooLarge {
                total,
                limit: self.limits.max_total_bytes,
            });
        }
        self.total_bytes = total;
        self.files.insert(key.clone(), Arc::from(bytes));
        Ok(key)
    }

    pub fn remove(&mut self, path: &str) -> bool {
        let Some(key) = normalize_asset_path(path) else {
            return false;
        };
        match self.files.remove(&key) {
            Some(old) => {
                self.total_bytes -= old.len();
                true
            }
            None => false,
        }
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.total_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    pub fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Normalised paths in sorted order.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(String::as_str)
    }

    /// Shared bytes without copying.
    pub fn get(&self, path: &str) -> Option<Arc<[u8]>> {
        self.files.get(&normalize_asset_path(path)?).cloned()
    }
}

impl AssetProvider for MemoryAssets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.get(path).map(|bytes| bytes.to_vec())
    }

    fn exists(&self, path: &str) -> bool {
        normalize_asset_path(path).is_some_and(|key| self.files.contains_key(&key))
    }
}

/// Reads from a directory on disk. Paths that would leave `root` are refused.
#[derive(Debug, Clone, Default)]
pub struct FsAssets {
    root: Option<PathBuf>,
}

impl FsAssets {
    /// Resolve paths against `root`; `None` resolves against the process working directory.
    pub fn new(root: Option<PathBuf>) -> Self {
        Self { root }
    }
}

impl AssetProvider for FsAssets {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        let key = normalize_asset_path(path)?;
        let full = match &self.root {
            Some(root) => root.join(key),
            None => PathBuf::from(key),
        };
        std::fs::read(full).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalises_relative_paths() {
        assert_eq!(normalize_asset_path("a/b.png").as_deref(), Some("a/b.png"));
        assert_eq!(
            normalize_asset_path("./a//b.png").as_deref(),
            Some("a/b.png")
        );
        assert_eq!(normalize_asset_path("a/../b.png").as_deref(), Some("b.png"));
        assert_eq!(normalize_asset_path("a\\b.png").as_deref(), Some("a/b.png"));
    }

    #[test]
    fn rejects_escapes_and_foreign_schemes() {
        for bad in [
            "",
            "/etc/passwd",
            "../x",
            "a/../../x",
            "C:/x",
            "https://x/y.png",
            "data:image/png;base64,AA",
            "a\0b",
            ".",
            "./",
        ] {
            assert_eq!(normalize_asset_path(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn resolves_relative_to_a_directory() {
        assert_eq!(
            resolve_relative("deck/parts", "../img/a.png").as_deref(),
            Some("deck/img/a.png")
        );
        assert_eq!(resolve_relative("", "a.png").as_deref(), Some("a.png"));
        assert_eq!(resolve_relative("deck", "../../a.png"), None);
    }

    #[test]
    fn memory_assets_round_trip_and_replace() {
        let mut assets = MemoryAssets::new();
        assert_eq!(
            assets.insert("./img/a.png", vec![1, 2, 3]).unwrap(),
            "img/a.png"
        );
        assert_eq!(assets.read("img/a.png"), Some(vec![1, 2, 3]));
        assert!(assets.exists("img/../img/a.png"));
        assets.insert("img/a.png", vec![9]).unwrap();
        assert_eq!(assets.total_bytes(), 1);
        assert!(assets.remove("img/a.png"));
        assert!(assets.is_empty());
        assert_eq!(assets.total_bytes(), 0);
    }

    #[test]
    fn memory_assets_enforce_limits() {
        let mut assets = MemoryAssets::with_limits(AssetLimits {
            max_asset_bytes: 4,
            max_total_bytes: 6,
            max_assets: 2,
        });
        assert!(matches!(
            assets.insert("big", vec![0; 5]),
            Err(AssetError::AssetTooLarge { .. })
        ));
        assets.insert("a", vec![0; 4]).unwrap();
        assert!(matches!(
            assets.insert("b", vec![0; 3]),
            Err(AssetError::TotalTooLarge { .. })
        ));
        assets.insert("b", vec![0; 2]).unwrap();
        assert!(matches!(
            assets.insert("c", vec![0]),
            Err(AssetError::TooManyAssets { .. })
        ));
        assert!(matches!(
            assets.insert("../c", vec![0]),
            Err(AssetError::InvalidPath(_))
        ));
        assets.insert("a", vec![0; 4]).unwrap();
    }

    #[test]
    fn fs_assets_refuse_to_leave_the_root() {
        let assets = FsAssets::new(Some(std::env::temp_dir()));
        assert_eq!(assets.read("../etc/passwd"), None);
        assert_eq!(assets.read("/etc/passwd"), None);
    }
}
