use std::collections::HashMap;

use presentlib_ir::NoteBlock;

use crate::package::{PptxPackage, Relationship, resolve_rel_target};
use crate::text::parse_notes_blocks;
use crate::theme::PptxTheme;

pub(super) fn extract_notes(
    pkg: &mut PptxPackage<'_>,
    slide_path: &str,
    rels: &HashMap<String, Relationship>,
    theme: &PptxTheme,
) -> (Option<String>, Option<Vec<NoteBlock>>) {
    let Some(notes_path) = rels
        .values()
        .find(|r| r.rel_type.ends_with("/notesSlide"))
        .map(|r| resolve_rel_target(slide_path, &r.target))
    else {
        return (None, None);
    };
    let notes_rels = pkg.read_rels_for(&notes_path);
    let Ok(Some(notes_xml)) = pkg.read_xml(&notes_path) else {
        return (None, None);
    };
    let Some(sp_tree) = notes_xml.child("cSld").and_then(|c| c.child("spTree")) else {
        return (None, None);
    };
    let mut chunks = Vec::new();
    let mut blocks = Vec::new();
    for sp in sp_tree.children_named("sp") {
        let is_body = sp
            .child("nvSpPr")
            .and_then(|n| n.child("nvPr"))
            .and_then(|n| n.child("ph"))
            .and_then(|ph| ph.attr("type"))
            .is_some_and(|t| t == "body");
        if is_body && let Some(tx) = sp.child("txBody") {
            let text = tx.text_content().trim().to_string();
            if !text.is_empty() {
                chunks.push(text);
            }
            blocks.extend(parse_notes_blocks(tx, theme, &notes_rels));
        }
    }
    let plain = if chunks.is_empty() {
        None
    } else {
        Some(chunks.join("\n"))
    };
    let rich = if blocks.is_empty() {
        None
    } else {
        Some(blocks)
    };
    (plain, rich)
}
