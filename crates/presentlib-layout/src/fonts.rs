//! Loading `@font-face` rules into the font database, and reporting substituted families.

use std::collections::HashSet;
use std::path::Path;

use cosmic_text::FontSystem;
use presentlib_ir::{
    AssetSource, Diagnostic, DiagnosticLevel, FontFaceRule, FontResolver, Node, NodeKind,
    ResolutionKind, Weight,
};
use presentlib_style::{StyledDeck, StyledNode};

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

const MAX_FONT_FACES: usize = 32;

fn is_valid_sfnt_font(bytes: &[u8]) -> bool {
    if bytes.len() < SFNT_HEADER_LEN {
        return false;
    }
    match &bytes[..4] {
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" => true,
        b"ttcf" => {
            let num_fonts = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
            (1..=MAX_FONT_FACES as u32).contains(&num_fonts)
        }
        _ => false,
    }
}

/// Registers every readable `@font-face` source with `font_system`. Unreadable sources become
/// warnings. Sources are read through `assets`, so this also works without a filesystem.
pub(crate) fn load_font_faces(
    rules: &[FontFaceRule],
    font_system: &mut FontSystem,
    assets: AssetSource<'_>,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<LoadedFont> {
    let mut loaded = Vec::new();
    let max_total_bytes = presentlib_ir::security::limits().asset_bytes;
    let mut total_bytes = 0u64;
    for rule in rules {
        if loaded.len() >= MAX_FONT_FACES {
            diagnostics.push(font_warning(format!(
                "@font-face '{}' skipped: exceeds maximum of {MAX_FONT_FACES} faces",
                rule.family
            )));
            break;
        }
        let bytes = match assets.try_read(&rule.src) {
            Ok(bytes) => bytes,
            Err(err) => {
                diagnostics.push(font_warning(format!(
                    "@font-face '{}' failed to read '{}': {err}",
                    rule.family, rule.src
                )));
                continue;
            }
        };
        if !is_valid_sfnt_font(&bytes) {
            diagnostics.push(font_warning(format!(
                "@font-face '{}' skipped '{}': not a valid TrueType/OpenType font",
                rule.family, rule.src
            )));
            continue;
        }
        let next_total = total_bytes.saturating_add(bytes.len() as u64);
        if next_total > max_total_bytes {
            diagnostics.push(font_warning(format!(
                "@font-face '{}' skipped '{}': total font bytes exceed limit",
                rule.family, rule.src
            )));
            continue;
        }
        if rule.embed {
            warn_if_embedding_restricted(rule, &bytes, diagnostics);
        }
        let prev_len = loaded.len();
        push_unique_font(&mut loaded, rule, bytes);
        if let Some(added) = loaded.get(prev_len) {
            total_bytes = next_total;
            font_system.db_mut().load_font_data(added.bytes.clone());
        }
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
fn push_unique_font(loaded: &mut Vec<LoadedFont>, rule: &FontFaceRule, bytes: Vec<u8>) {
    let weight = rule.weight.unwrap_or(Weight::Regular);
    let already_loaded = loaded.iter().any(|font| {
        font.family.eq_ignore_ascii_case(&rule.family)
            && font.weight == weight
            && font.italic == rule.italic
    });
    if already_loaded {
        return;
    }
    let ext = Path::new(&rule.src)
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

/// Where a family was first requested, for the warning's location.
struct FirstUse<'a> {
    family: String,
    slide: Option<usize>,
    node: &'a Node,
}

/// Appends one `missing-font:` warning per requested family that `resolver` substitutes.
///
/// The message prefix is the stable contract: hosts derive the diagnostic code from it.
pub(crate) fn warn_substituted_fonts(
    styled: &StyledDeck,
    resolver: &dyn FontResolver,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut uses = Vec::new();
    for layout in &styled.layouts {
        collect_family_uses(
            &layout.root,
            None,
            &styled.theme.mono_font,
            resolver,
            &mut uses,
        );
    }
    for (idx, slide) in styled.slides.iter().enumerate() {
        collect_family_uses(
            &slide.root,
            Some(idx + 1),
            &styled.theme.mono_font,
            resolver,
            &mut uses,
        );
    }
    let mut seen = HashSet::new();
    for first in uses {
        if !seen.insert(first.family.to_ascii_lowercase()) {
            continue;
        }
        let resolution = resolver.resolve(&first.family);
        if !resolution.substituted {
            continue;
        }
        diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Warning,
            slide: first.slide,
            node_id: first.node.id.clone(),
            span: first.node.span,
            message: format!(
                "missing-font: '{}' is not installed here; text is measured and previewed with '{}' (the .pptx still names '{}')",
                resolution.requested, resolution.actual, resolution.requested
            ),
        });
    }
}

/// Every family a node tree asks for, in document order (inline `code` spans use the theme's
/// monospace font).
fn collect_family_uses<'a>(
    styled: &'a StyledNode,
    slide: Option<usize>,
    mono_font: &str,
    resolver: &dyn FontResolver,
    out: &mut Vec<FirstUse<'a>>,
) {
    if has_text(&styled.node.kind) {
        let family = styled.style.font_family.trim();
        if !family.is_empty()
            && (styled.style.font_fallbacks.is_empty()
                || (resolver.resolve(family).kind == ResolutionKind::Fallback
                    && styled.style.font_fallbacks.iter().all(|choice| {
                        resolver.resolve(&choice.family).kind == ResolutionKind::Fallback
                    })))
        {
            out.push(FirstUse {
                family: family.to_string(),
                slide,
                node: &styled.node,
            });
        }
        if has_code_span(&styled.node.kind) && !mono_font.trim().is_empty() {
            out.push(FirstUse {
                family: mono_font.trim().to_string(),
                slide,
                node: &styled.node,
            });
        }
    }
    for child in &styled.children {
        collect_family_uses(child, slide, mono_font, resolver, out);
    }
}

/// Whether the node draws text in its own font (so its family is actually used).
fn has_text(kind: &NodeKind) -> bool {
    matches!(
        kind,
        NodeKind::Text { .. }
            | NodeKind::Bullets { .. }
            | NodeKind::CodeBlock { .. }
            | NodeKind::Table { .. }
            | NodeKind::Shape { label: Some(_), .. }
            | NodeKind::Connector { label: Some(_), .. }
    )
}

fn has_code_span(kind: &NodeKind) -> bool {
    match kind {
        NodeKind::Text { paragraphs, .. } => paragraphs.iter().flatten().any(|span| span.code),
        NodeKind::Bullets { items, .. } => items
            .iter()
            .any(|item| item.spans.iter().any(|span| span.code)),
        _ => false,
    }
}
