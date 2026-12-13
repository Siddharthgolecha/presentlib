//! Where `<link rel="stylesheet">`, `<include>` and `<slide src>` read their files from.
//!
//! [`Files::fs`] is the historical behaviour (the filesystem, relative to an optional directory).
//! [`Files::project`] reads project-relative paths from a host-supplied [`AssetProvider`], which is
//! how the browser build compiles a project held in memory. Nested includes resolve relative to the
//! directory of the file that contains them in both modes.

use std::io;
use std::path::{Path, PathBuf};

use presentlib_ir::{AssetProvider, resolve_relative};

use crate::ParseError;

#[derive(Clone)]
pub(crate) struct Files<'a> {
    base_dir: Option<&'a Path>,
    from: Option<PathBuf>,
    project: Option<&'a dyn AssetProvider>,
    /// Project-relative directory of the current file (project mode only; `""` is the root).
    dir: String,
}

/// A text file read through [`Files::read`], with the context its own references resolve in.
pub(super) struct Loaded<'a> {
    pub(super) content: String,
    /// Path as shown in diagnostics (the filesystem path, or the normalised project path).
    pub(super) path: PathBuf,
    base_dir: Option<&'a Path>,
    project: Option<&'a dyn AssetProvider>,
    dir: String,
}

impl<'a> Files<'a> {
    pub(crate) fn fs(base_dir: Option<&'a Path>) -> Self {
        Self {
            base_dir,
            from: None,
            project: None,
            dir: String::new(),
        }
    }

    /// Project mode, positioned in the directory that contains `entry`.
    pub(crate) fn project(assets: &'a dyn AssetProvider, entry: &str) -> Self {
        Self {
            base_dir: None,
            from: None,
            project: Some(assets),
            dir: parent_dir(&entry.replace('\\', "/")),
        }
    }

    /// Deepest element nesting the parser accepts for this source of files.
    pub(super) fn max_depth(&self) -> usize {
        if self.is_project() {
            super::tokenizer::MAX_ELEMENT_DEPTH
        } else {
            128
        }
    }

    /// The filesystem directory, `None` in project mode.
    pub(super) fn base_dir(&self) -> Option<&'a Path> {
        self.base_dir
    }

    pub(super) fn is_project(&self) -> bool {
        self.project.is_some()
    }

    /// Read the UTF-8 file `src` refers to.
    pub(super) fn read(&self, src: &str) -> Result<Loaded<'a>, ParseError> {
        match self.project {
            Some(assets) => self.read_project(assets, src),
            None => {
                let (path, bytes) = presentlib_ir::security::read_asset_from(
                    self.base_dir,
                    self.from.as_deref(),
                    Path::new(src),
                )
                .map_err(|source| ParseError::Io {
                    path: src.to_owned(),
                    source,
                })?;
                let content =
                    presentlib_ir::security::asset_text(&path, bytes).map_err(|source| {
                        ParseError::Io {
                            path: path.display().to_string(),
                            source,
                        }
                    })?;
                Ok(Loaded {
                    content,
                    base_dir: self.base_dir,
                    path,
                    project: None,
                    dir: String::new(),
                })
            }
        }
    }

    fn read_project(
        &self,
        assets: &'a dyn AssetProvider,
        src: &str,
    ) -> Result<Loaded<'a>, ParseError> {
        let io_error = |path: &str, kind: io::ErrorKind, message: &str| ParseError::Io {
            path: path.to_string(),
            source: io::Error::new(kind, message.to_string()),
        };
        let Some(resolved) = resolve_relative(&self.dir, src) else {
            return Err(io_error(
                src,
                io::ErrorKind::InvalidInput,
                "the path is not inside the project",
            ));
        };
        let Some(bytes) = assets.read(&resolved) else {
            return Err(io_error(
                &resolved,
                io::ErrorKind::NotFound,
                "no such file in the project",
            ));
        };
        if bytes.len() as u64 > presentlib_ir::security::limits().asset_bytes {
            return Err(io_error(
                &resolved,
                io::ErrorKind::InvalidData,
                "asset exceeds its configured byte limit",
            ));
        }
        let content = String::from_utf8(bytes).map_err(|_| {
            io_error(
                &resolved,
                io::ErrorKind::InvalidData,
                "the file is not valid UTF-8 text",
            )
        })?;
        Ok(Loaded {
            content,
            base_dir: None,
            dir: parent_dir(&resolved),
            path: PathBuf::from(resolved),
            project: Some(assets),
        })
    }
}

impl<'a> Loaded<'a> {
    pub(super) fn is_project(&self) -> bool {
        self.project.is_some()
    }

    /// The context for files this file refers to.
    pub(super) fn files(&self) -> Files<'_> {
        match self.project {
            Some(assets) => Files {
                base_dir: None,
                from: None,
                project: Some(assets),
                dir: self.dir.clone(),
            },
            None => Files {
                from: self.path.parent().map(Path::to_path_buf),
                ..Files::fs(self.base_dir)
            },
        }
    }
}

fn parent_dir(path: &str) -> String {
    path.rsplit_once('/')
        .map_or_else(String::new, |(dir, _)| dir.to_string())
}

#[cfg(test)]
mod tests {
    use presentlib_ir::MemoryAssets;

    use super::*;

    #[test]
    fn project_mode_resolves_relative_to_the_including_file() {
        let mut assets = MemoryAssets::new();
        assets.insert("parts/a.html", b"<p>a</p>".to_vec()).unwrap();
        assets.insert("shared.css", b"x{}".to_vec()).unwrap();
        let root = Files::project(&assets, "deck.html");
        let a = root.read("parts/a.html").unwrap();
        assert_eq!(a.path, PathBuf::from("parts/a.html"));
        let nested = a.files();
        assert!(nested.read("../shared.css").is_ok());
        assert!(matches!(nested.read("../../x"), Err(ParseError::Io { .. })));
        assert!(matches!(root.read("nope.css"), Err(ParseError::Io { .. })));
    }

    #[test]
    fn project_mode_rejects_non_text() {
        let mut assets = MemoryAssets::new();
        assets.insert("bin", vec![0xff, 0xfe, 0x00]).unwrap();
        let err = Files::project(&assets, "deck.html").read("bin").err();
        assert!(matches!(err, Some(ParseError::Io { .. })));
    }
}
