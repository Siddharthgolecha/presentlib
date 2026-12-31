//! Write a decompiled project through a directory handle.

use std::io::{self, Write};
use std::path::{Component, Path};

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use cap_tempfile::TempFile;

use crate::{
    DecompileError, DecompileOptions, DecompilePurpose, DecompileReport, decompile_project,
    verify_roundtrip,
};

pub(super) fn decompile_file(
    input: &Path,
    output_dir: &Path,
    opts: &DecompileOptions,
    purpose: DecompilePurpose,
) -> Result<DecompileReport, DecompileError> {
    let bytes = presentlib_ir::security::read_input(input)?;
    let mut project = decompile_project(&bytes, opts, purpose)?;

    std::fs::create_dir_all(output_dir)?;
    let output_dir = output_dir.canonicalize()?;
    let root = Dir::open_ambient_dir(&output_dir, cap_std::ambient_authority())?;

    write_project_file(&root, "deck.html", project.files.deck_html.as_bytes())?;
    write_project_file(&root, "styles.css", project.files.styles_css.as_bytes())?;
    if let Some(ov) = &project.files.exact_overrides_css {
        write_project_file(&root, "exact-overrides.css", ov.as_bytes())?;
    }
    if let Some(js) = &project.files.data_js {
        write_project_file(&root, "data.js", js.as_bytes())?;
    }
    for (rel, html) in &project.files.slide_files {
        write_project_file(&root, rel, html.as_bytes())?;
    }
    for asset in &project.assets {
        write_project_file(&root, &asset.rel_path, &asset.bytes)?;
    }

    if opts.verify_roundtrip {
        project.report.roundtrip = Some(verify_roundtrip(
            &output_dir.join("deck.html"),
            &project.parsed_slides,
        ));
    }
    Ok(project.report)
}

fn write_project_file(root: &Dir, rel: &str, bytes: &[u8]) -> Result<(), DecompileError> {
    let invalid = || DecompileError::InvalidPptx(format!("unsafe output path {rel:?}"));
    let mut components = Path::new(rel).components();
    let Some(Component::Normal(filename)) = components.next_back() else {
        return Err(invalid());
    };
    if rel.contains(['\\', ':'])
        || components
            .clone()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(invalid());
    }

    let mut dir = root.try_clone()?;
    for component in components {
        let name = component.as_os_str();
        dir = match dir.open_dir_nofollow(name) {
            Ok(child) => child,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                match dir.create_dir(name) {
                    Ok(()) => {}
                    Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(error.into()),
                }
                dir.open_dir_nofollow(name)?
            }
            Err(error) => return Err(error.into()),
        };
    }
    let permissions = match dir.symlink_metadata(filename) {
        Ok(meta) if meta.is_file() => Some(meta.permissions()),
        Ok(_) => return Err(invalid()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    // Replacing the directory entry leaves existing hard links and symlink targets untouched.
    let mut output = TempFile::new(&dir)?;
    output.write_all(bytes)?;
    if let Some(permissions) = permissions {
        output.as_file().set_permissions(permissions)?;
    }
    output.replace(filename)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_output_rejects_traversal() {
        let root = cap_tempfile::tempdir(cap_std::ambient_authority()).unwrap();
        for rel in [
            "../outside",
            "assets/../../outside",
            "/outside",
            r"assets\..\outside",
        ] {
            assert!(write_project_file(&root, rel, b"test").is_err());
        }
        write_project_file(&root, "assets/inside.bin", b"test").unwrap();
        assert_eq!(root.read("assets/inside.bin").unwrap(), b"test");
    }

    #[test]
    fn replacing_an_output_preserves_other_links_to_the_old_file() {
        let root = cap_tempfile::tempdir(cap_std::ambient_authority()).unwrap();
        root.write("original.txt", b"original").unwrap();
        root.hard_link("original.txt", &root, "deck.html").unwrap();

        write_project_file(&root, "deck.html", b"updated").unwrap();
        assert_eq!(root.read("original.txt").unwrap(), b"original");
        assert_eq!(root.read("deck.html").unwrap(), b"updated");
    }

    #[test]
    fn project_output_rejects_a_symlinked_destination() {
        let root = cap_tempfile::tempdir(cap_std::ambient_authority()).unwrap();
        root.write("outside.txt", b"keep").unwrap();
        root.symlink_file("outside.txt", "deck.html").unwrap();

        assert!(write_project_file(&root, "deck.html", b"replace").is_err());
        assert_eq!(root.read("outside.txt").unwrap(), b"keep");
    }
}
