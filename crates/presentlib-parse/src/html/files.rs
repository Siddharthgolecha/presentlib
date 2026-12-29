//! Where `<link rel="stylesheet">`, `<include>` and `<slide src>` read their files from.
//!
//! [`Files::fs`] is the historical behaviour (the filesystem, relative to an optional directory).
//! [`Files::project`] reads project-relative paths from a host-supplied [`AssetProvider`], which is
//! how the browser build compiles a project held in memory. Nested includes resolve relative to the
//! directory of the file that contains them in both modes.

use std::cell::Cell;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use presentlib_ir::{AssetProvider, resolve_relative};

use crate::{ParseError, TemplateError};

#[derive(Clone)]
pub(crate) struct Files<'a> {
    base_dir: Option<&'a Path>,
    from: Option<PathBuf>,
    project: Option<&'a dyn AssetProvider>,
    /// Project-relative directory of the current file (project mode only; `""` is the root).
    dir: String,
    remaining_source_bytes: Rc<Cell<u64>>,
}

/// A text file read through [`Files::read`], with the context its own references resolve in.
pub(super) struct Loaded<'a> {
    pub(super) content: String,
    /// Path as shown in diagnostics (the filesystem path, or the normalised project path).
    pub(super) path: PathBuf,
    files: Files<'a>,
}

impl<'a> Files<'a> {
    pub(crate) fn fs(base_dir: Option<&'a Path>) -> Self {
        Self {
            base_dir,
            from: None,
            project: None,
            dir: String::new(),
            remaining_source_bytes: Rc::new(Cell::new(
                presentlib_ir::security::limits().input_bytes,
            )),
        }
    }

    pub(super) fn source(&self, content: String, path: &Path) -> Loaded<'a> {
        Loaded {
            content,
            path: path.to_path_buf(),
            files: Self {
                from: path.parent().map(Path::to_path_buf),
                ..self.clone()
            },
        }
    }

    /// Project mode, positioned in the directory that contains `entry`.
    pub(crate) fn project(assets: &'a dyn AssetProvider, entry: &str) -> Self {
        Self {
            project: Some(assets),
            dir: parent_dir(&entry.replace('\\', "/")),
            ..Self::fs(None)
        }
    }

    /// Deepest element nesting the parser accepts for this source of files.
    pub(super) fn max_depth(&self) -> usize {
        presentlib_ir::security::limits()
            .html_depth
            .min(super::tokenizer::MAX_ELEMENT_DEPTH)
    }

    /// The filesystem directory, `None` in project mode.
    pub(super) fn base_dir(&self) -> Option<&'a Path> {
        self.base_dir
    }

    pub(super) fn is_project(&self) -> bool {
        self.project.is_some()
    }

    pub(super) fn available_media_source(
        &self,
        src: &str,
        source_file: Option<&Path>,
    ) -> Option<String> {
        if src.is_empty() || src.starts_with(['/', '\\']) || src.contains([':', '\0']) {
            return None;
        }
        let directory = match (self.project, source_file) {
            (Some(_), Some(path)) => parent_dir(path.to_str()?),
            (Some(_), None) => self.dir.clone(),
            (None, Some(path)) if path.is_absolute() => {
                let root = std::path::absolute(self.base_dir?).ok()?;
                path.parent()?
                    .strip_prefix(&root)
                    .ok()?
                    .to_str()?
                    .to_owned()
            }
            (None, _) => String::new(),
        };
        let resolved = resolve_relative(&directory, src)?;
        match self.project {
            Some(assets) => assets.exists(&resolved).then_some(resolved),
            None => presentlib_ir::security::read_asset(self.base_dir, Path::new(&resolved))
                .ok()
                .map(|_| resolved),
        }
    }

    pub(super) fn read_project_template(&self, path: &str) -> Result<Vec<u8>, TemplateError> {
        let assets = self.project.ok_or_else(|| TemplateError::Io {
            path: path.to_owned(),
            source: io::Error::new(io::ErrorKind::NotFound, "no project asset provider"),
        })?;
        self.read_project_bytes(assets, path)
            .map(|(_, bytes)| bytes)
            .map_err(|(path, source)| TemplateError::Io { path, source })
    }

    pub(super) fn charge_source_bytes(&self, bytes: usize) -> Result<(), ParseError> {
        let remaining = self
            .remaining_source_bytes
            .get()
            .checked_sub(bytes as u64)
            .ok_or_else(|| ParseError::Html {
                line: 1,
                col: 1,
                message: "combined deck sources exceed the configured byte limit".into(),
            })?;
        self.remaining_source_bytes.set(remaining);
        Ok(())
    }

    /// Read the UTF-8 file `src` refers to.
    pub(super) fn read(&self, src: &str) -> Result<Loaded<'a>, ParseError> {
        let loaded = match self.project {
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
                    files: Self {
                        from: path.parent().map(Path::to_path_buf),
                        ..self.clone()
                    },
                    path,
                })
            }
        }?;
        self.charge_source_bytes(loaded.content.len())?;
        Ok(loaded)
    }

    fn read_project(
        &self,
        assets: &'a dyn AssetProvider,
        src: &str,
    ) -> Result<Loaded<'a>, ParseError> {
        let (resolved, bytes) = self
            .read_project_bytes(assets, src)
            .map_err(|(path, source)| ParseError::Io { path, source })?;
        let content = String::from_utf8(bytes).map_err(|_| ParseError::Io {
            path: resolved.clone(),
            source: io::Error::new(
                io::ErrorKind::InvalidData,
                "the file is not valid UTF-8 text",
            ),
        })?;
        Ok(Loaded {
            content,
            files: Self {
                dir: parent_dir(&resolved),
                ..self.clone()
            },
            path: PathBuf::from(resolved),
        })
    }

    fn read_project_bytes(
        &self,
        assets: &dyn AssetProvider,
        src: &str,
    ) -> Result<(String, Vec<u8>), (String, io::Error)> {
        let error = |path: &str, kind, message| (path.to_owned(), io::Error::new(kind, message));
        let resolved = resolve_relative(&self.dir, src).ok_or_else(|| {
            error(
                src,
                io::ErrorKind::InvalidInput,
                "the path is not inside the project",
            )
        })?;
        let bytes = assets.read(&resolved).ok_or_else(|| {
            error(
                &resolved,
                io::ErrorKind::NotFound,
                "no such file in the project",
            )
        })?;
        if bytes.len() as u64 > presentlib_ir::security::limits().asset_bytes {
            return Err(error(
                &resolved,
                io::ErrorKind::InvalidData,
                "asset exceeds its configured byte limit",
            ));
        }
        Ok((resolved, bytes))
    }
}

impl<'a> Loaded<'a> {
    pub(super) fn is_project(&self) -> bool {
        self.files.is_project()
    }

    pub(super) fn read_relative(&self, src: &str) -> Result<Loaded<'a>, ParseError> {
        self.files.read(src)
    }

    /// The context for files this file refers to.
    pub(super) fn files(&self) -> &Files<'_> {
        &self.files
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
