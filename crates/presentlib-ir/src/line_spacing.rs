//! How PowerPoint lays out lines of text, and how CSS `line-height` maps onto it.
//!
//! PowerPoint's single line spacing (`<a:spcPct val="100000"/>`) is 1.2 times the font size for
//! every font, and proportional spacing scales from it. Measured in PowerPoint for Mac with Arial
//! and Georgia at 24 and 66 pt, for lines `h` points apart (proportional or exact spacing) at font
//! size `f`:
//!
//! - the first baseline is `h - 0.23f` below the top of the text when `h <= 1.2f`, and `0.75h`
//!   when `h > 1.2f`, so PowerPoint puts the extra leading above the first line;
//! - the last baseline sits `0.23f` above the bottom of the text, whatever the spacing.
//!
//! With `line-height` divided by 1.2, those baselines land within about 0.05 em of CSS half-leading.
//! The PPTX writer, the decompiler and the SVG preview share this model, so a `line-height` puts
//! text on the same baselines in all three.

use crate::units::OOXML_PCT_UNITS;

/// PowerPoint's single line spacing, as a multiple of the font size.
pub const SINGLE_SPACING: f32 = 1.2;
/// Lines are never tighter than this multiple of the font size, in layout, preview or PPTX.
pub const MIN_LINE_HEIGHT: f32 = 0.25;
/// Space below the last baseline of a text body, as a multiple of the font size.
pub const LAST_LINE_DESCENT: f32 = 0.23;
/// First baseline as a fraction of the line pitch, when spacing is wider than single.
const OPEN_FIRST_BASELINE: f32 = 0.75;
/// Pitch tolerance, as a multiple of the font size, for spacing that is exactly single.
const SINGLE_TOLERANCE: f32 = 0.001;

/// `<a:spcPct val>` (1/100,000ths of single spacing) for a CSS `line-height` multiplier, no
/// tighter than [`MIN_LINE_HEIGHT`].
pub fn spc_pct_for_line_height(line_height: f32) -> i32 {
    (line_height.max(MIN_LINE_HEIGHT) / SINGLE_SPACING * OOXML_PCT_UNITS).round() as i32
}

/// The CSS `line-height` multiplier that an `<a:spcPct val>` renders as.
pub fn line_height_for_spc_pct(val: f32) -> f32 {
    val / OOXML_PCT_UNITS * SINGLE_SPACING
}

/// Distance from the top of a text body to its first baseline, for lines `pitch` points apart.
pub fn first_baseline(pitch: f32, font_size: f32) -> f32 {
    if pitch <= font_size * (SINGLE_SPACING + SINGLE_TOLERANCE) {
        (pitch - LAST_LINE_DESCENT * font_size).max(0.0)
    } else {
        OPEN_FIRST_BASELINE * pitch
    }
}

/// Height of `lines` lines `pitch` points apart, from the top of the text to the bottom of its last
/// line. Vertical anchoring centres or bottom-aligns this block.
pub fn text_block_height(lines: usize, pitch: f32, font_size: f32) -> f32 {
    if lines == 0 {
        return 0.0;
    }
    first_baseline(pitch, font_size) + (lines - 1) as f32 * pitch + LAST_LINE_DESCENT * font_size
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_line_height_maps_through_powerpoint_single_spacing() {
        assert_eq!(spc_pct_for_line_height(1.2), 100_000);
        assert_eq!(spc_pct_for_line_height(1.35), 112_500);
        assert_eq!(spc_pct_for_line_height(0.9), 75_000);
        assert_eq!(spc_pct_for_line_height(0.0), 20_833);
        assert!((line_height_for_spc_pct(112_500.0) - 1.35).abs() < 1e-6);
        assert!((line_height_for_spc_pct(100_000.0) - 1.2).abs() < 1e-6);
    }

    #[test]
    fn first_baseline_matches_powerpoint_measurements() {
        // Arial 66 pt in PowerPoint for Mac: 83.3%, 100%, 112.5% and 150% spacing.
        for (pct, measured) in [(0.8333, 51.0), (1.0, 64.0), (1.125, 67.5), (1.5, 89.0)] {
            let pitch = pct * SINGLE_SPACING * 66.0;
            let modelled = first_baseline(pitch, 66.0);
            assert!(
                (modelled - measured).abs() < 1.0,
                "{pct}: {modelled} vs {measured}"
            );
        }
    }
}
