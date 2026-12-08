//! OOXML `<p:txBody>` / `<a:txBody>` parser for paragraphs, rich runs, bullets, and typography.

use std::collections::HashMap;

use presentlib_ir::{BulletItem, BulletMarker, Color, HAlign, RichSpan, VAlign, Weight};

use crate::package::{EMU_PER_PT, Relationship};
use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;

#[derive(Debug, Clone)]
pub struct ParsedTextBody {
    pub paragraphs: Vec<Vec<RichSpan>>,
    pub is_bullets: bool,
    pub bullet_marker: BulletMarker,
    pub bullet_items: Vec<BulletItem>,
    pub font_family: Option<String>,
    pub font_size_pt: Option<f32>,
    pub font_weight: Option<Weight>,
    pub italic: bool,
    pub color: Option<Color>,
    pub text_align: Option<HAlign>,
    pub vertical_align: Option<VAlign>,
    pub line_height: Option<f32>,
    pub padding_pt: (f32, f32, f32, f32), // top, right, bottom, left
    pub wrap: bool,
    pub autofit: bool,
}

impl ParsedTextBody {
    pub fn is_empty(&self) -> bool {
        if self.is_bullets {
            return self.bullet_items.is_empty();
        }
        self.paragraphs
            .iter()
            .all(|p| p.iter().all(|s| s.text.trim().is_empty()))
    }

    pub fn plain_text(&self) -> String {
        if self.is_bullets {
            return self
                .bullet_items
                .iter()
                .map(|b| {
                    b.spans
                        .iter()
                        .map(|s| s.text.as_str())
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("\n");
        }
        self.paragraphs
            .iter()
            .map(|p| p.iter().map(|s| s.text.as_str()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

pub fn parse_text_body(
    tx_body: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
    rels: &HashMap<String, Relationship>,
) -> ParsedTextBody {
    let mut vertical_align = None;
    let mut padding_pt = (0.0, 0.0, 0.0, 0.0);
    let mut wrap = true;
    let mut autofit = false;

    if let Some(body_pr) = tx_body.child("bodyPr") {
        if let Some(anchor) = body_pr.attr("anchor") {
            vertical_align = match anchor {
                "t" => Some(VAlign::Top),
                "ctr" => Some(VAlign::Middle),
                "b" => Some(VAlign::Bottom),
                _ => None,
            };
        }
        if body_pr
            .attr("wrap")
            .is_some_and(|w| w.eq_ignore_ascii_case("none"))
        {
            wrap = false;
        }
        if body_pr.child("normAutofit").is_some() {
            autofit = true;
        }
        let l = body_pr
            .attr_i64("lIns")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(0.0);
        let t = body_pr
            .attr_i64("tIns")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(0.0);
        let r = body_pr
            .attr_i64("rIns")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(0.0);
        let b = body_pr
            .attr_i64("bIns")
            .map(|v| v as f32 / EMU_PER_PT)
            .unwrap_or(0.0);
        padding_pt = (t, r, b, l);
    }

    let mut paragraphs: Vec<Vec<RichSpan>> = Vec::new();
    let mut raw_bullets: Vec<(usize, BulletMarker, Vec<RichSpan>)> = Vec::new();
    let mut first_align: Option<HAlign> = None;
    let mut first_line_height: Option<f32> = None;

    // Track dominant run style across the text body
    let mut first_font_family: Option<String> = None;
    let mut first_font_size: Option<f32> = None;
    let mut first_bold: Option<bool> = None;
    let mut first_italic = false;
    let mut first_color: Option<Color> = None;

    for p in tx_body.children_named("p") {
        let ppr = p.child("pPr");
        let mut p_bullet: Option<BulletMarker> = None;
        let mut p_lvl: usize = 0;

        if let Some(ppr) = ppr {
            if first_align.is_none()
                && let Some(algn) = ppr.attr("algn")
            {
                first_align = match algn {
                    "ctr" => Some(HAlign::Center),
                    "r" => Some(HAlign::Right),
                    "just" => Some(HAlign::Justify),
                    "l" => Some(HAlign::Left),
                    _ => None,
                };
            }
            if first_line_height.is_none()
                && let Some(ln_spc) = ppr.child("lnSpc")
                && let Some(spc_pct) = ln_spc.child("spcPct")
                && let Some(val) = spc_pct.attr_f32("val")
            {
                first_line_height = Some((val / 100_000.0).clamp(0.8, 3.0));
            }
            if let Some(lvl) = ppr.attr_i64("lvl") {
                p_lvl = lvl.max(0) as usize;
            }
            if ppr.child("buNone").is_none() {
                if let Some(bu_char) = ppr.child("buChar") {
                    let ch = bu_char.attr("char").unwrap_or("•");
                    p_bullet = Some(if ch == "-" || ch == "–" || ch == "—" {
                        BulletMarker::Dash
                    } else {
                        BulletMarker::Bullet
                    });
                } else if ppr.child("buAutoNum").is_some() {
                    p_bullet = Some(BulletMarker::Number);
                }
            }
        }

        let def_rpr = ppr.and_then(|ppr| ppr.child("defRPr"));
        let mut spans: Vec<RichSpan> = Vec::new();

        for child in p.children_elements() {
            match child.local_name.as_str() {
                "r" => {
                    let rpr = child.child("rPr").or(def_rpr);
                    let text = child
                        .child("t")
                        .map(|t| t.text_content())
                        .unwrap_or_default();
                    if text.is_empty() {
                        continue;
                    }

                    let mut bold = None;
                    let mut italic = None;
                    let mut underline = None;
                    let mut span_color = None;
                    let mut href = None;
                    let mut superscript = false;
                    let mut subscript = false;

                    if let Some(rpr) = rpr {
                        if let Some(b) = rpr.attr("b") {
                            let is_b = b == "1" || b.eq_ignore_ascii_case("true");
                            if first_bold.is_none() {
                                first_bold = Some(is_b);
                            }
                            if Some(is_b) != first_bold {
                                bold = Some(is_b);
                            }
                        }
                        if let Some(i) = rpr.attr("i") {
                            let is_i = i == "1" || i.eq_ignore_ascii_case("true");
                            if !first_italic && spans.is_empty() && paragraphs.is_empty() {
                                first_italic = is_i;
                            }
                            if is_i != first_italic {
                                italic = Some(is_i);
                            }
                        }
                        if let Some(u) = rpr.attr("u")
                            && u != "none"
                        {
                            underline = Some(true);
                        }
                        if first_font_size.is_none()
                            && let Some(sz) = rpr.attr_f32("sz")
                        {
                            first_font_size = Some(sz / 100.0);
                        }
                        if first_font_family.is_none()
                            && let Some(latin) = rpr.child("latin")
                            && let Some(tf) = latin.attr("typeface")
                            && !tf.is_empty()
                            && !tf.starts_with('+')
                        {
                            first_font_family = Some(tf.to_string());
                        }
                        if let Some(solid) = rpr.child("solidFill")
                            && let Some(c) = theme.resolve_color_with_map(solid, clr_map_ovr)
                        {
                            if first_color.is_none() {
                                first_color = Some(c);
                            } else if first_color != Some(c) {
                                span_color = Some(c.to_css());
                            }
                        }
                        if let Some(bl) = rpr.attr_i64("baseline") {
                            if bl > 0 {
                                superscript = true;
                            } else if bl < 0 {
                                subscript = true;
                            }
                        }
                        if let Some(hlink) = rpr.child("hlinkClick")
                            && let Some(rid) = hlink.attr("r:id").or_else(|| hlink.attr("id"))
                            && let Some(rel) = rels.get(rid)
                            && rel.external
                        {
                            href = Some(rel.target.clone());
                        }
                    }

                    spans.push(RichSpan {
                        bold,
                        italic,
                        underline,
                        color: span_color,
                        href,
                        superscript,
                        subscript,
                        ..RichSpan::plain(text)
                    });
                }
                "fld" => {
                    // Slide number or date field
                    let text = child
                        .child("t")
                        .map(|t| t.text_content())
                        .unwrap_or_default();
                    if !text.is_empty() {
                        spans.push(RichSpan::plain(text));
                    }
                }
                "br" => {
                    spans.push(RichSpan::plain("\n"));
                }
                _ => {}
            }
        }

        if let Some(marker) = p_bullet {
            if !spans.is_empty() {
                raw_bullets.push((p_lvl, marker, spans.clone()));
            }
        }
        paragraphs.push(spans);
    }

    // Remove trailing empty paragraphs that PowerPoint adds for cursor placement
    while paragraphs.len() > 1
        && paragraphs
            .last()
            .is_some_and(|p| p.iter().all(|s| s.text.trim().is_empty()))
    {
        paragraphs.pop();
    }

    let non_empty_para_count = paragraphs
        .iter()
        .filter(|p| p.iter().any(|s| !s.text.trim().is_empty()))
        .count();
    let is_bullets = !raw_bullets.is_empty() && raw_bullets.len() * 2 >= non_empty_para_count.max(1);
    let bullet_marker = raw_bullets
        .first()
        .map(|(_, m, _)| *m)
        .unwrap_or(BulletMarker::Bullet);
    let bullet_items = if is_bullets {
        build_bullet_tree(&raw_bullets)
    } else {
        Vec::new()
    };

    let font_weight = first_bold.map(|b| if b { Weight::Bold } else { Weight::Regular });

    ParsedTextBody {
        paragraphs,
        is_bullets,
        bullet_marker,
        bullet_items,
        font_family: first_font_family,
        font_size_pt: first_font_size,
        font_weight,
        italic: first_italic,
        color: first_color,
        text_align: first_align,
        vertical_align,
        line_height: first_line_height,
        padding_pt,
        wrap,
        autofit,
    }
}

fn build_bullet_tree(items: &[(usize, BulletMarker, Vec<RichSpan>)]) -> Vec<BulletItem> {
    let mut roots: Vec<BulletItem> = Vec::new();
    for (lvl, _, spans) in items {
        let item = BulletItem {
            spans: spans.clone(),
            children: Vec::new(),
        };
        if *lvl == 0 || roots.is_empty() {
            roots.push(item);
        } else if let Some(last) = roots.last_mut() {
            last.children.push(item);
        }
    }
    roots
}
