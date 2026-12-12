//! Round-trip compiler verification: re-compiles decompiled HTML/CSS/JS through
//! `presentlib-parse` -> `presentlib-style` -> `presentlib-layout` -> `presentlib-pptx`
//! and measures text retention, layout diagnostics, and geometric drift.

use std::collections::HashSet;
use std::path::Path;

use presentlib_ir::NodeKind;
use presentlib_layout::{LayoutNode, Rect, layout_deck};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use serde::{Deserialize, Serialize};

use crate::slide::{ElementPayload, ParsedElement, ParsedSlide};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlideRoundTripMetrics {
    pub slide: usize,
    pub original_elements: usize,
    pub recompiled_elements: usize,
    pub text_retention_pct: f32,
    pub mean_pos_drift_pt: f32,
    pub max_pos_drift_pt: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoundTripReport {
    pub compile_ok: bool,
    pub error: Option<String>,
    pub original_slides: usize,
    pub recompiled_slides: usize,
    pub recompiled_pptx_bytes: usize,
    pub layout_warnings: Vec<String>,
    pub overall_text_retention_pct: f32,
    pub overall_mean_pos_drift_pt: f32,
    pub per_slide: Vec<SlideRoundTripMetrics>,
}

pub fn verify_roundtrip(deck_html_path: &Path, original_slides: &[ParsedSlide]) -> RoundTripReport {
    let deck = match parse_deck_file(deck_html_path) {
        Ok(d) => d,
        Err(e) => {
            return RoundTripReport {
                compile_ok: false,
                error: Some(format!("parse error: {e}")),
                original_slides: original_slides.len(),
                recompiled_slides: 0,
                recompiled_pptx_bytes: 0,
                layout_warnings: Vec::new(),
                overall_text_retention_pct: 0.0,
                overall_mean_pos_drift_pt: 0.0,
                per_slide: Vec::new(),
            };
        }
    };

    let styled = style_deck(&deck);
    let laid = layout_deck(&styled);

    let layout_warnings: Vec<String> = laid
        .diagnostics
        .iter()
        .map(|d| match d.slide {
            Some(s) => format!("[slide {}] {}", s + 1, d.message),
            None => d.message.clone(),
        })
        .collect();

    let pptx_bytes = match render_pptx_bytes(&laid, deck_html_path.parent()) {
        Ok(b) => b,
        Err(e) => {
            return RoundTripReport {
                compile_ok: false,
                error: Some(format!("pptx emit error: {e}")),
                original_slides: original_slides.len(),
                recompiled_slides: laid.slides.len(),
                recompiled_pptx_bytes: 0,
                layout_warnings,
                overall_text_retention_pct: 0.0,
                overall_mean_pos_drift_pt: 0.0,
                per_slide: Vec::new(),
            };
        }
    };

    let mut per_slide = Vec::new();
    let mut total_ret = 0.0f32;
    let mut total_drift = 0.0f32;

    for (idx, orig) in original_slides.iter().enumerate() {
        let mut orig_rects = Vec::new();
        let mut orig_words = Vec::new();
        collect_parsed_leaves(&orig.elements, &mut orig_rects, &mut orig_words);

        let (recomp_rects, recomp_words) = if let Some(ls) = laid.slides.get(idx) {
            let mut rr = Vec::new();
            let mut rw = Vec::new();
            collect_layout_leaves(&ls.root, &mut rr, &mut rw);
            (rr, rw)
        } else {
            (Vec::new(), Vec::new())
        };

        let text_retention_pct = compute_text_retention(&orig_words, &recomp_words);
        let (mean_pos_drift_pt, max_pos_drift_pt) = compute_rect_drift(&orig_rects, &recomp_rects);

        total_ret += text_retention_pct;
        total_drift += mean_pos_drift_pt;

        per_slide.push(SlideRoundTripMetrics {
            slide: idx + 1,
            original_elements: orig_rects.len(),
            recompiled_elements: recomp_rects.len(),
            text_retention_pct,
            mean_pos_drift_pt,
            max_pos_drift_pt,
        });
    }

    let n = per_slide.len().max(1) as f32;
    RoundTripReport {
        compile_ok: true,
        error: None,
        original_slides: original_slides.len(),
        recompiled_slides: laid.slides.len(),
        recompiled_pptx_bytes: pptx_bytes.len(),
        layout_warnings,
        overall_text_retention_pct: total_ret / n,
        overall_mean_pos_drift_pt: total_drift / n,
        per_slide,
    }
}

fn collect_parsed_leaves(els: &[ParsedElement], rects: &mut Vec<Rect>, words: &mut Vec<String>) {
    for el in els {
        match &el.payload {
            ElementPayload::Group { children } => collect_parsed_leaves(children, rects, words),
            ElementPayload::Text(tx) => {
                rects.push(el.rect);
                push_words(&tx.plain_text(), words);
            }
            ElementPayload::Shape { text, .. } => {
                rects.push(el.rect);
                if let Some(tx) = text {
                    push_words(&tx.plain_text(), words);
                }
            }
            ElementPayload::Table(tbl) => {
                rects.push(el.rect);
                for row in &tbl.rows {
                    for cell in row {
                        for s in &cell.spans {
                            push_words(&s.text, words);
                        }
                    }
                }
            }
            ElementPayload::Chart(spec) => {
                rects.push(el.rect);
                if let Some(t) = &spec.title {
                    push_words(t, words);
                }
            }
            ElementPayload::SmartArt(spec) => {
                rects.push(el.rect);
                collect_smartart_words(&spec.items, words);
            }
            ElementPayload::Image { .. }
            | ElementPayload::Media { .. }
            | ElementPayload::Divider { .. }
            | ElementPayload::Connector(_) => {
                rects.push(el.rect);
            }
        }
    }
}

fn collect_layout_leaves(node: &LayoutNode, rects: &mut Vec<Rect>, words: &mut Vec<String>) {
    match &node.node.kind {
        NodeKind::Row { .. }
        | NodeKind::Column { .. }
        | NodeKind::Grid { .. }
        | NodeKind::Stack { .. }
        | NodeKind::Diagram { .. } => {
            for c in &node.children {
                collect_layout_leaves(c, rects, words);
            }
        }
        NodeKind::Box { .. } => {
            if node.style.background.is_some() || node.style.border_width > 0.0 {
                rects.push(node.rect);
            }
            for c in &node.children {
                collect_layout_leaves(c, rects, words);
            }
        }
        NodeKind::Text { paragraphs, .. } => {
            rects.push(node.rect);
            for p in paragraphs {
                for s in p {
                    push_words(&s.text, words);
                }
            }
        }
        NodeKind::Bullets { items, .. } => {
            rects.push(node.rect);
            for item in items {
                for s in &item.spans {
                    push_words(&s.text, words);
                }
                for sub in &item.children {
                    for s in &sub.spans {
                        push_words(&s.text, words);
                    }
                }
            }
        }
        NodeKind::Shape { label, .. } => {
            rects.push(node.rect);
            if let Some(paras) = label {
                for p in paras {
                    for s in p {
                        push_words(&s.text, words);
                    }
                }
            }
        }
        NodeKind::Table { rows, .. } => {
            rects.push(node.rect);
            for row in rows {
                for cell in row {
                    for s in &cell.spans {
                        push_words(&s.text, words);
                    }
                }
            }
        }
        NodeKind::Chart(spec) => {
            rects.push(node.rect);
            if let Some(t) = &spec.title {
                push_words(t, words);
            }
        }
        NodeKind::SmartArt(spec) => {
            rects.push(node.rect);
            collect_smartart_words(&spec.items, words);
        }
        NodeKind::CodeBlock { code, .. } => {
            rects.push(node.rect);
            push_words(code, words);
        }
        NodeKind::Image { .. }
        | NodeKind::Svg { .. }
        | NodeKind::Icon { .. }
        | NodeKind::Media { .. }
        | NodeKind::Divider { .. }
        | NodeKind::Math { .. }
        | NodeKind::Connector { .. } => {
            rects.push(node.rect);
        }
        NodeKind::Zoom { .. } => rects.push(node.rect),
        NodeKind::Spacer => {}
    }
}

fn collect_smartart_words(items: &[presentlib_ir::SmartArtItem], out: &mut Vec<String>) {
    for item in items {
        for s in &item.title {
            push_words(&s.text, out);
        }
        for p in &item.body {
            for s in p {
                push_words(&s.text, out);
            }
        }
        collect_smartart_words(&item.children, out);
    }
}

fn push_words(text: &str, out: &mut Vec<String>) {
    for w in text.split_whitespace() {
        let cleaned = w.trim();
        if !cleaned.is_empty() {
            out.push(cleaned.to_ascii_lowercase());
        }
    }
}

fn compute_text_retention(orig: &[String], recomp: &[String]) -> f32 {
    if orig.is_empty() {
        return 100.0;
    }
    let recomp_set: HashSet<&str> = recomp.iter().map(|s| s.as_str()).collect();
    let matched = orig
        .iter()
        .filter(|w| recomp_set.contains(w.as_str()))
        .count();
    (matched as f32 / orig.len() as f32) * 100.0
}

fn compute_rect_drift(orig: &[Rect], recomp: &[Rect]) -> (f32, f32) {
    if orig.is_empty() || recomp.is_empty() {
        return (0.0, 0.0);
    }
    let mut sum = 0.0f32;
    let mut max_d = 0.0f32;
    for r in orig {
        let best = recomp
            .iter()
            .map(|c| {
                let dx = (r.x - c.x).abs();
                let dy = (r.y - c.y).abs();
                dx.hypot(dy)
            })
            .fold(f32::INFINITY, f32::min);
        if best.is_finite() {
            sum += best;
            max_d = max_d.max(best);
        }
    }
    (sum / orig.len() as f32, max_d)
}
