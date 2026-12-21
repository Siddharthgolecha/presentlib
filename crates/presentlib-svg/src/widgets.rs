//! Form-like widgets: `<progress>`, `<meter>`, checkbox and fieldset.

use presentlib_ir::{Color, NodeKind, RichSpan};
use presentlib_layout::LayoutNode;
use presentlib_style::Background;

use crate::renderer::SvgRenderer;

/// Numerical parameters and thresholds for `<meter>` widget rendering.
struct MeterParams {
    value: f32,
    min: f32,
    max: f32,
    low: Option<f32>,
    high: Option<f32>,
    optimum: Option<f32>,
}

impl MeterParams {
    fn ratio(&self) -> f32 {
        ((self.value - self.min) / (self.max - self.min).max(1e-6)).clamp(0.0, 1.0)
    }
}

/// A horizontal track with a proportionally filled bar, shared by progress and meter.
struct BarWidget {
    ratio: f32,
    track: Color,
    fill: Color,
}

impl SvgRenderer<'_> {
    /// Render a widget node; other kinds are ignored.
    pub(crate) fn emit_widget(&mut self, ln: &LayoutNode, opacity: &str) {
        match &ln.node.kind {
            NodeKind::Progress { value, max } => self.emit_progress_svg(ln, *value, *max, opacity),
            NodeKind::Meter {
                value,
                min,
                max,
                low,
                high,
                optimum,
            } => {
                let params = MeterParams {
                    value: *value,
                    min: *min,
                    max: *max,
                    low: *low,
                    high: *high,
                    optimum: *optimum,
                };
                self.emit_meter_svg(ln, &params, opacity);
            }
            NodeKind::Checkbox { checked, label } => {
                self.emit_checkbox_svg(ln, *checked, label, opacity);
            }
            NodeKind::Fieldset { legend, .. } => {
                self.emit_fieldset_svg(ln, legend.as_deref(), opacity);
            }
            _ => {}
        }
    }

    fn resolve_bar_track_color(&self, ln: &LayoutNode) -> Color {
        match &ln.style.background {
            Some(Background::Solid(c)) => *c,
            _ => self
                .theme
                .resolve_color("surface")
                .unwrap_or(Color::rgb(230, 233, 238)),
        }
    }

    fn resolve_meter_color(&self, params: &MeterParams) -> Color {
        let green = self
            .theme
            .resolve_color("green")
            .unwrap_or(Color::rgb(25, 128, 56));
        let orange = self
            .theme
            .resolve_color("orange")
            .unwrap_or(Color::rgb(255, 131, 43));
        let red = self
            .theme
            .resolve_color("red")
            .unwrap_or(Color::rgb(218, 30, 40));
        let in_low = params.low.is_some_and(|l| params.value < l);
        let in_high = params.high.is_some_and(|h| params.value > h);
        match params.optimum {
            Some(opt) if params.low.is_some_and(|l| opt < l) => {
                if in_low {
                    green
                } else if in_high {
                    red
                } else {
                    orange
                }
            }
            Some(opt) if params.high.is_some_and(|h| opt > h) => {
                if in_high {
                    green
                } else if in_low {
                    red
                } else {
                    orange
                }
            }
            _ => {
                if in_low || in_high {
                    orange
                } else {
                    green
                }
            }
        }
    }

    fn emit_progress_svg(&mut self, ln: &LayoutNode, value: Option<f32>, max: f32, opacity: &str) {
        let ratio = value
            .map(|v| (v / max.max(1e-6)).clamp(0.0, 1.0))
            .unwrap_or(0.35);
        let fill = ln
            .style
            .accent_color
            .or_else(|| self.theme.resolve_color("primary"))
            .unwrap_or(Color::DEFAULT_PRIMARY);
        let track = self.resolve_bar_track_color(ln);
        self.emit_bar_widget_svg(ln, &BarWidget { ratio, track, fill }, opacity);
    }

    fn emit_meter_svg(&mut self, ln: &LayoutNode, params: &MeterParams, opacity: &str) {
        let ratio = params.ratio();
        let fill = ln
            .style
            .accent_color
            .unwrap_or_else(|| self.resolve_meter_color(params));
        let track = self.resolve_bar_track_color(ln);
        self.emit_bar_widget_svg(ln, &BarWidget { ratio, track, fill }, opacity);
    }

    fn emit_bar_widget_svg(&mut self, ln: &LayoutNode, bar: &BarWidget, opacity: &str) {
        let r = ln.rect;
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(r.height * 0.5)
        } else {
            (r.height * 0.5).min(6.0)
        };
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rx:.2}" fill="{}"{opacity}/>"#,
            r.x,
            r.y,
            r.width.max(1.0),
            r.height.max(1.0),
            bar.track.to_css(),
        ));
        let fw = r.width * bar.ratio;
        if fw > 0.5 {
            self.out.push_str(&format!(
                r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="{rx:.2}" fill="{}"{opacity}/>"#,
                r.x,
                r.y,
                fw,
                r.height.max(1.0),
                bar.fill.to_css(),
            ));
        }
    }

    fn emit_checkbox_svg(
        &mut self,
        ln: &LayoutNode,
        checked: bool,
        label: &[RichSpan],
        opacity: &str,
    ) {
        let r = ln.rect;
        let box_size = 12.0f32.min(r.height.max(8.0));
        let box_y = r.y + ((r.height - box_size) / 2.0).max(0.0);
        let primary = ln
            .style
            .accent_color
            .or_else(|| self.theme.resolve_color("primary"))
            .unwrap_or(Color::DEFAULT_PRIMARY);
        let border = self
            .theme
            .resolve_color("border")
            .unwrap_or(Color::DEFAULT_BORDER);
        let rx = if ln.style.border_radius > 0.0 {
            ln.style.border_radius.min(box_size * 0.5)
        } else {
            2.2
        };
        let fill = if checked {
            primary.to_css()
        } else {
            self.theme.background.to_css()
        };
        let stroke = if checked {
            primary.to_css()
        } else {
            border.to_css()
        };
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{box_size:.2}" height="{box_size:.2}" rx="{rx:.2}" fill="{fill}" stroke="{stroke}" stroke-width="1.2"{opacity}/>"#,
            r.x, box_y
        ));
        if checked {
            self.out.push_str(&format!(
                r##"<text x="{:.2}" y="{:.2}" font-size="9" font-weight="700" fill="#FFFFFF" text-anchor="middle" dominant-baseline="central">✓</text>"##,
                r.x + box_size * 0.5,
                box_y + box_size * 0.52,
            ));
        }
        if !label.is_empty() {
            let mut lbl_ln = ln.clone();
            lbl_ln.rect.x = r.x + box_size + 6.0;
            lbl_ln.rect.width = (r.width - box_size - 6.0).max(10.0);
            lbl_ln.text_content_width = None;
            let paras = [label.to_vec()];
            self.emit_paragraphs_svg(&lbl_ln, &paras, true);
        }
    }

    fn emit_fieldset_svg(&mut self, ln: &LayoutNode, legend: Option<&[RichSpan]>, opacity: &str) {
        let r = ln.rect;
        let y_off = if legend.is_some() { 6.0 } else { 0.0 };
        let border = ln
            .style
            .border_color
            .or_else(|| self.theme.resolve_color("border"))
            .unwrap_or(Color::DEFAULT_BORDER);
        let bw = if ln.style.border_width > 0.0 {
            ln.style.border_width
        } else {
            1.0
        };
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{:.2}" height="{:.2}" rx="4" fill="none" stroke="{}" stroke-width="{bw:.2}"{opacity}/>"#,
            r.x,
            r.y + y_off,
            r.width.max(1.0),
            (r.height - y_off).max(1.0),
            border.to_css(),
        ));
        if let Some(spans) = legend
            && !spans.is_empty()
        {
            self.emit_fieldset_legend(ln, spans);
        }
        for child in &ln.children {
            self.emit_node(child);
        }
    }

    /// The legend's background notch and text, drawn over the fieldset's top border.
    fn emit_fieldset_legend(&mut self, ln: &LayoutNode, spans: &[RichSpan]) {
        let r = ln.rect;
        let text_len: usize = spans.iter().map(|s| s.text.chars().count()).sum();
        let lw = ((text_len as f32) * 7.2 + 12.0).clamp(32.0, (r.width - 20.0).max(32.0));
        self.out.push_str(&format!(
            r#"<rect x="{:.2}" y="{:.2}" width="{lw:.2}" height="14" fill="{}"/>"#,
            r.x + 10.0,
            r.y,
            self.theme.background.to_css(),
        ));
        let mut leg_ln = ln.clone();
        leg_ln.rect.x = r.x + 14.0;
        leg_ln.rect.y = r.y;
        leg_ln.rect.width = lw - 8.0;
        leg_ln.rect.height = 14.0;
        leg_ln.style.padding = Default::default();
        leg_ln.text_content_width = None;
        let paras = [spans.to_vec()];
        self.emit_paragraphs_svg(&leg_ln, &paras, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_layout::layout_deck;
    use presentlib_parse::parse_deck_str;
    use presentlib_style::style_deck;

    #[test]
    fn meter_ratio_calculation_and_clamping() {
        let params = MeterParams {
            value: 75.0,
            min: 0.0,
            max: 100.0,
            low: Some(25.0),
            high: Some(75.0),
            optimum: Some(50.0),
        };
        assert!((params.ratio() - 0.75).abs() < 1e-5);

        let over = MeterParams {
            value: 150.0,
            min: 0.0,
            max: 100.0,
            low: None,
            high: None,
            optimum: None,
        };
        assert!((over.ratio() - 1.0).abs() < 1e-5);

        let under = MeterParams {
            value: -10.0,
            min: 0.0,
            max: 100.0,
            low: None,
            high: None,
            optimum: None,
        };
        assert!((under.ratio() - 0.0).abs() < 1e-5);
    }

    #[test]
    fn renders_meter_and_progress_widgets_to_svg() {
        let html = r#"
        <deck>
          <slide>
            <progress value="50" max="100" />
            <meter value="80" min="0" max="100" low="30" high="70" optimum="90" />
            <meter value="20" min="0" max="100" low="30" high="70" optimum="10" />
            <meter value="85" min="0" max="100" low="30" high="70" optimum="10" />
          </slide>
        </deck>
        "#;
        let deck = parse_deck_str(html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let svgs = crate::render_deck_svgs(&laid, crate::SvgOptions::default());
        assert_eq!(svgs.len(), 1);
        let svg = &svgs[0];
        assert!(svg.contains("<rect"));
        // Resolved theme green (#198038) and red (#fa4d56)
        assert!(svg.to_ascii_lowercase().contains("#198038"));
        assert!(svg.to_ascii_lowercase().contains("#fa4d56"));
    }
}
