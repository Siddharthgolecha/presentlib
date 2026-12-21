use presentlib_ir::RichSpan;

use super::MIN_FONT_SIZE_PT;

/// Average glyph width as a fraction of the font size, used to estimate wrapping.
const AVG_CHAR_WIDTH_RATIO: f32 = 0.54;
/// Widest-word width ratios (fraction of font size per character) for the "word fits" check.
const TITLE_WORD_WIDTH_RATIO: f32 = 0.62;
const BODY_WORD_WIDTH_RATIO: f32 = 0.58;
/// Line-height multipliers for title and body text.
const TITLE_LINE_HEIGHT_RATIO: f32 = 1.25;
const BODY_LINE_HEIGHT_RATIO: f32 = 1.28;
/// Extra vertical space (pt) after each body paragraph.
const BODY_PARAGRAPH_GAP_PT: f32 = 2.0;
/// Tolerance when checking that the text fits before shrinking further.
const FIT_HEIGHT_TOLERANCE: f32 = 1.05;
const FIT_WORD_WIDTH_TOLERANCE: f32 = 1.02;
/// Tolerance beyond which text at the minimum scale is reported as overflowing.
const OVERFLOW_HEIGHT_TOLERANCE: f32 = 1.20;
const OVERFLOW_WORD_WIDTH_TOLERANCE: f32 = 1.25;
/// Autofit shrinks the font by this fraction of the base size per iteration.
const AUTOFIT_SCALE_STEP: f32 = 0.08;

pub(crate) fn is_breaking_space(ch: char) -> bool {
    ch.is_whitespace() && !matches!(ch, '\u{00a0}' | '\u{2007}' | '\u{202f}')
}

pub(super) fn estimate_wrapped_lines(text: &str, font_size_pt: f32, max_w: f32) -> usize {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0;
    }
    let avg_char_w = (font_size_pt * AVG_CHAR_WIDTH_RATIO).max(1.0);
    let chars_per_line = (max_w / avg_char_w).floor().max(1.0) as usize;
    let mut lines = 0usize;
    for raw_line in trimmed.split('\n') {
        let mut cur = 0usize;
        let mut line_count = 1usize;
        for word in raw_line
            .split(is_breaking_space)
            .filter(|word| !word.is_empty())
        {
            let wlen = word.chars().count();
            if cur == 0 {
                cur = wlen;
            } else if cur + 1 + wlen <= chars_per_line {
                cur += 1 + wlen;
            } else {
                line_count += 1;
                cur = wlen;
            }
            if cur > chars_per_line && !word.contains(['\u{00a0}', '\u{2007}', '\u{202f}']) {
                let extra = (cur - 1) / chars_per_line;
                line_count += extra;
                cur = ((cur - 1) % chars_per_line) + 1;
            }
        }
        lines += line_count;
    }
    lines.max(1)
}

pub(super) struct AutofitBox {
    pub(super) usable_w: f32,
    pub(super) usable_h: f32,
    pub(super) base_title_pt: f32,
    pub(super) base_body_pt: f32,
}

pub(super) fn autofit_text(
    title: &[RichSpan],
    body: &[Vec<RichSpan>],
    box_: AutofitBox,
) -> (f32, f32, bool) {
    let AutofitBox {
        usable_w,
        usable_h,
        base_title_pt,
        base_body_pt,
    } = box_;
    let title_str: String = title.iter().map(|s| s.text.as_str()).collect();
    let body_strs: Vec<String> = body
        .iter()
        .map(|p| p.iter().map(|s| s.text.as_str()).collect())
        .collect();
    if title_str.trim().is_empty() && body_strs.iter().all(|s| s.trim().is_empty()) {
        return (base_title_pt, base_body_pt, false);
    }

    let max_title_word = title_str
        .split(is_breaking_space)
        .filter(|word| !word.is_empty())
        .map(|s| s.chars().count())
        .max()
        .unwrap_or(0);
    let max_body_word = body_strs
        .iter()
        .flat_map(|s| s.split(is_breaking_space).filter(|word| !word.is_empty()))
        .map(|s| s.chars().count())
        .max()
        .unwrap_or(0);

    let w = usable_w.max(16.0);
    let h = usable_h.max(12.0);
    let mut scale = 1.0f32;
    let min_scale = (MIN_FONT_SIZE_PT / base_body_pt.max(MIN_FONT_SIZE_PT)).min(1.0);

    loop {
        let t_fs = (base_title_pt * scale).max(MIN_FONT_SIZE_PT);
        let b_fs = (base_body_pt * scale).max(MIN_FONT_SIZE_PT);
        let title_word_w = (max_title_word as f32) * t_fs * TITLE_WORD_WIDTH_RATIO;
        let body_word_w = (max_body_word as f32) * b_fs * BODY_WORD_WIDTH_RATIO;
        let words_fit_h = title_word_w <= w * FIT_WORD_WIDTH_TOLERANCE
            && body_word_w <= w * FIT_WORD_WIDTH_TOLERANCE;

        let mut req_h = 0.0f32;
        if !title_str.trim().is_empty() {
            let t_lines = estimate_wrapped_lines(&title_str, t_fs, w);
            req_h += (t_lines as f32) * t_fs * TITLE_LINE_HEIGHT_RATIO;
        }
        for bs in &body_strs {
            if !bs.trim().is_empty() {
                let b_lines = estimate_wrapped_lines(bs, b_fs, w);
                req_h += (b_lines as f32) * b_fs * BODY_LINE_HEIGHT_RATIO + BODY_PARAGRAPH_GAP_PT;
            }
        }
        if req_h <= h * FIT_HEIGHT_TOLERANCE && words_fit_h {
            return (t_fs, b_fs, false);
        }
        if scale <= min_scale + 0.001 {
            return (
                t_fs,
                b_fs,
                req_h > h * OVERFLOW_HEIGHT_TOLERANCE
                    || title_word_w > w * OVERFLOW_WORD_WIDTH_TOLERANCE,
            );
        }
        scale = (scale - AUTOFIT_SCALE_STEP).max(min_scale);
    }
}
