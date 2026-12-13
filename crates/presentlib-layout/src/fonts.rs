//! Loading `@font-face` rules into the font database.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::load_font_faces;

/// The browser has no filesystem, so `@font-face` sources are never read.
#[cfg(target_arch = "wasm32")]
pub(crate) fn load_font_faces(
    rules: &[presentlib_ir::FontFaceRule],
    font_system: &mut cosmic_text::FontSystem,
    base_dir: Option<&std::path::Path>,
    diagnostics: &mut Vec<presentlib_ir::Diagnostic>,
) -> Vec<crate::LoadedFont> {
    let _ = (rules, font_system, base_dir, diagnostics);
    Vec::new()
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::Path;

    use cosmic_text::FontSystem;
    use presentlib_ir::{Diagnostic, DiagnosticLevel, FontFaceRule, Weight};

    use crate::LoadedFont;

    /// OS/2 `fsType` bit set when a font's license restricts embedding.
    const OS2_FSTYPE_RESTRICTED_LICENSE: u16 = 0x0002;
    /// Extension assumed when a font source path has none.
    const DEFAULT_FONT_EXTENSION: &str = "ttf";

    /// Size of the sfnt header preceding the table records.
    const SFNT_HEADER_LEN: usize = 12;
    /// Offset of the `numTables` field in the sfnt header.
    const SFNT_NUM_TABLES_OFFSET: usize = 4;
    /// Size of one sfnt table record (tag, checksum, offset, length).
    const TABLE_RECORD_LEN: usize = 16;
    const TABLE_TAG_LEN: usize = 4;
    /// Offset of the table's file offset within a table record.
    const TABLE_RECORD_OFFSET_FIELD: usize = 8;
    const OS2_TAG: &[u8; TABLE_TAG_LEN] = b"OS/2";
    /// Offset of `fsType` inside the OS/2 table.
    const OS2_FSTYPE_OFFSET: usize = 8;

    pub(crate) fn load_font_faces(
        rules: &[FontFaceRule],
        font_system: &mut FontSystem,
        base_dir: Option<&Path>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<LoadedFont> {
        let mut loaded = Vec::new();
        for rule in rules {
            let path = match presentlib_ir::security::resolve_confined_path(
                base_dir,
                Path::new(&rule.src),
            ) {
                Ok(path) => path,
                Err(err) => {
                    diagnostics.push(font_warning(format!(
                        "@font-face '{}' rejected '{}': {err}",
                        rule.family, rule.src
                    )));
                    continue;
                }
            };
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(err) => {
                    diagnostics.push(font_warning(format!(
                        "@font-face '{}' failed to read '{}': {err}",
                        rule.family, rule.src
                    )));
                    continue;
                }
            };
            if rule.embed {
                warn_if_embedding_restricted(rule, &bytes, diagnostics);
            }
            font_system.db_mut().load_font_data(bytes.clone());
            push_unique_font(&mut loaded, rule, &path, bytes);
        }
        loaded
    }

    fn font_warning(message: String) -> Diagnostic {
        Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: None,
            node_id: None,
            span: None,
            message,
        }
    }

    fn warn_if_embedding_restricted(
        rule: &FontFaceRule,
        bytes: &[u8],
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(fs_type) = read_ttf_os2_fstype(bytes) else {
            return;
        };
        if fs_type & OS2_FSTYPE_RESTRICTED_LICENSE != 0 {
            diagnostics.push(font_warning(format!(
                "@font-face '{}' ({}) has restricted embedding permissions (OS/2 fsType=0x{fs_type:04x}); PowerPoint may reject embedding",
                rule.family, rule.src
            )));
        }
    }

    /// Records the face unless the same family/weight/style was already loaded.
    fn push_unique_font(
        loaded: &mut Vec<LoadedFont>,
        rule: &FontFaceRule,
        path: &Path,
        bytes: Vec<u8>,
    ) {
        let weight = rule.weight.unwrap_or(Weight::Regular);
        let already_loaded = loaded.iter().any(|font| {
            font.family.eq_ignore_ascii_case(&rule.family)
                && font.weight == weight
                && font.italic == rule.italic
        });
        if already_loaded {
            return;
        }
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or(DEFAULT_FONT_EXTENSION)
            .to_ascii_lowercase();
        loaded.push(LoadedFont {
            family: rule.family.clone(),
            weight,
            italic: rule.italic,
            embed: rule.embed,
            ext,
            bytes,
        });
    }

    fn be_u16(bytes: &[u8], pos: usize) -> Option<u16> {
        let raw = bytes.get(pos..pos.checked_add(2)?)?;
        Some(u16::from_be_bytes(raw.try_into().ok()?))
    }

    fn be_u32(bytes: &[u8], pos: usize) -> Option<u32> {
        let raw = bytes.get(pos..pos.checked_add(4)?)?;
        Some(u32::from_be_bytes(raw.try_into().ok()?))
    }

    /// Reads the OS/2 `fsType` embedding flags straight from the sfnt table directory.
    fn read_ttf_os2_fstype(bytes: &[u8]) -> Option<u16> {
        let num_tables = usize::from(be_u16(bytes, SFNT_NUM_TABLES_OFFSET)?);
        bytes
            .get(SFNT_HEADER_LEN..)?
            .as_chunks::<TABLE_RECORD_LEN>()
            .0
            .iter()
            .take(num_tables)
            .filter(|record| record[..TABLE_TAG_LEN] == *OS2_TAG)
            .find_map(|record| {
                let table_offset = be_u32(record, TABLE_RECORD_OFFSET_FIELD)? as usize;
                be_u16(bytes, table_offset.checked_add(OS2_FSTYPE_OFFSET)?)
            })
    }
}
