//! Checks that a templated deck keeps to its corporate layouts: placeholders stay in the frame
//! and type size the layout gives them, and slides fill the footer and slide-number slots their
//! layout provides. `presentlib lint --template-fidelity` reports these.

use presentlib_ir::{Diagnostic, DiagnosticLevel, Node, NodeKind};
use presentlib_style::Display;

use crate::{LayoutDeck, LayoutNode, LayoutSlide, PlaceholderMatch, Rect};

/// Warnings for every slide of `deck` that departs from its template layout. Decks without a
/// template have none.
pub fn template_fidelity_diagnostics(deck: &LayoutDeck) -> Vec<Diagnostic> {
    let Some(tpl) = deck.template_pkg.as_deref() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for slide in &deck.slides {
        let Some(layout) = tpl.resolve_slide_layout(slide.layout.as_deref()) else {
            continue;
        };
        let mut bound = Vec::new();
        check_node(&slide.root, slide, &layout.name, &mut bound, &mut out);
        let root = &slide.root.node;
        if root.attrs.contains_key("no-footer") || root.attrs.contains_key("no-master") {
            continue;
        }
        for ph in &layout.placeholders {
            let what = match ph.ph_type.as_deref() {
                Some("ftr") => "footer",
                Some("sldNum") => "slide-number",
                _ => continue,
            };
            if bound
                .iter()
                .any(|(kind, idx)| *kind == ph.ph_type && *idx == ph.ph_idx)
            {
                continue;
            }
            out.push(warning(
                slide,
                root,
                format!(
                    "layout '{}' has a {what} placeholder ({}) that this slide leaves empty; \
                     bind it with placeholder=\"{what}\", add footers=\"template\" to <deck>, \
                     or mark the slide no-footer",
                    layout.name,
                    ph.binding_spec(),
                ),
            ));
        }
    }
    out
}

type Slot = (Option<String>, Option<String>);

fn check_node(
    ln: &LayoutNode,
    slide: &LayoutSlide,
    layout: &str,
    bound: &mut Vec<Slot>,
    out: &mut Vec<Diagnostic>,
) {
    if ln.style.display == Display::None {
        return;
    }
    if let Some(ph) = &ln.placeholder_match {
        bound.push((ph.ph_type.clone(), ph.ph_idx.clone()));
        check_placeholder(ln, ph, slide, layout, out);
    }
    for child in &ln.children {
        check_node(child, slide, layout, bound, out);
    }
}

fn check_placeholder(
    ln: &LayoutNode,
    ph: &PlaceholderMatch,
    slide: &LayoutSlide,
    layout: &str,
    out: &mut Vec<Diagnostic>,
) {
    let name = ln.node.placeholder.as_deref().unwrap_or("placeholder");
    // A table sizes its rows to their content inside the slot, so only its top edge and
    // width have to match.
    let rect = match ln.node.kind {
        NodeKind::Table { .. } => Rect {
            height: ph.layout_rect.map_or(ln.rect.height, |frame| frame.height),
            ..ln.rect
        },
        _ => ln.rect,
    };
    if let Some(frame) = ph.layout_rect
        && !ph.inherits_frame(rect)
    {
        out.push(warning(
            slide,
            &ln.node,
            format!(
                "placeholder '{name}' is at {} but layout '{layout}' puts it at {}; \
                 remove the authored position and size to keep the layout's frame",
                describe(ln.rect),
                describe(frame),
            ),
        ));
    }
    let text = matches!(
        ln.node.kind,
        NodeKind::Text { .. }
            | NodeKind::Bullets { .. }
            | NodeKind::Math { .. }
            | NodeKind::Shape { label: Some(_), .. }
    );
    if text
        && let Some(size) = ph.text.font_size_pt
        && (ln.style.font_size - size).abs() > 0.05
    {
        out.push(warning(
            slide,
            &ln.node,
            format!(
                "placeholder '{name}' sets font-size {}pt but layout '{layout}' uses {}pt; \
                 remove the font-size to keep the template's type scale",
                round(ln.style.font_size),
                round(size),
            ),
        ));
    }
}

fn round(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

fn describe(rect: Rect) -> String {
    format!(
        "({}, {}) {}x{}pt",
        round(rect.x),
        round(rect.y),
        round(rect.width),
        round(rect.height)
    )
}

fn warning(slide: &LayoutSlide, node: &Node, message: String) -> Diagnostic {
    Diagnostic {
        level: DiagnosticLevel::Warning,
        slide: Some(slide.index + 1),
        node_id: node.id.clone(),
        span: node.span,
        message,
    }
}
