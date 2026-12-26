//! Placeholder text keeps the template's layout style, frame and chrome.

use super::template_fixture::styled_template_bytes;
use super::*;
use presentlib_ir::{Color, HAlign, VAlign};
use presentlib_layout::template_fidelity::template_fidelity_diagnostics;

fn styled_deck(html: &str) -> LayoutDeck {
    let mut deck = parse_deck_str(html, None).unwrap();
    deck.template_pkg = Some(std::sync::Arc::new(
        presentlib_parse::parse_template(&styled_template_bytes()).unwrap(),
    ));
    layout_deck(&style_deck(&deck))
}

fn slide_xml(laid: &LayoutDeck, slide: usize) -> String {
    let mut archive = open_zip(render_pptx_bytes(laid, None).unwrap());
    read_entry(&mut archive, &format!("ppt/slides/slide{slide}.xml"))
}

/// The `<p:sp>` holding `text`.
fn shape_with<'a>(xml: &'a str, text: &str) -> &'a str {
    xml.split("<p:sp>")
        .find(|sp| sp.contains(text))
        .unwrap_or_else(|| panic!("no shape with {text:?} in {xml}"))
}

#[test]
fn layout_text_styles_resolve_through_master_and_theme() {
    let template = presentlib_parse::parse_template(&styled_template_bytes()).unwrap();
    let layout = template.find_layout("Content").unwrap();
    let title = layout.placeholder("title").unwrap();
    assert_eq!(title.text.font_size_pt, Some(28.0));
    assert_eq!(title.text.bold, Some(false));
    assert_eq!(title.text.font_family.as_deref(), Some("Georgia"));
    assert_eq!(title.text.color, Some(Color::rgb(0x11, 0x11, 0x11)));
    assert_eq!(title.text.anchor, Some(VAlign::Bottom));
    assert_eq!(title.text.line_spacing_pct, Some(90_000));
    assert_eq!(title.text.insets_pt, Some([0.0; 4]));
    assert_eq!(
        (title.x_pt, title.y_pt, title.width_pt),
        (36.0, 36.0, 888.0)
    );

    let body = layout.placeholder("idx:13").unwrap();
    assert_eq!(body.text.font_size_pt, Some(20.0));
    assert_eq!(body.text.font_family.as_deref(), Some("Verdana"));
    assert_eq!(body.text.insets_pt, Some([7.2, 3.6, 7.2, 3.6]));

    let footer = layout.placeholder("footer").unwrap();
    assert_eq!(footer.default_text.as_deref(), Some("Corp Confidential"));
    assert_eq!(footer.text.font_size_pt, Some(10.0));
    assert_eq!(footer.text.color, Some(Color::rgb(0x44, 0x44, 0x44)));
    assert_eq!(footer.text.anchor, Some(VAlign::Middle));
    assert_eq!((footer.x_pt, footer.y_pt), (36.0, 492.0));

    let number = layout.placeholder("slide-number").unwrap();
    assert_eq!(number.text.font_size_pt, Some(12.0));
    assert_eq!(number.text.align, Some(HAlign::Right));
}

#[test]
fn placeholder_text_inherits_the_layout_instead_of_html_defaults() {
    let laid = styled_deck(
        r#"<deck><slide layout="Content">
            <h1 placeholder="title">Quarterly review</h1>
            <p placeholder="idx:13">Body copy</p>
        </slide></deck>"#,
    );
    let title = &laid.slides[0].root.children[0];
    assert_eq!(title.style.font_size, 28.0);
    assert!(!title.style.font_weight.is_bold());
    assert_eq!(title.style.font_family, "Georgia");
    assert_eq!(title.effective_font_size, 28.0);

    let xml = slide_xml(&laid, 1);
    for text in ["Quarterly review", "Body copy"] {
        let sp = shape_with(&xml, text);
        assert!(sp.contains("<p:spPr/>"), "{sp}");
        assert!(sp.contains("<a:bodyPr/>"), "{sp}");
        assert!(sp.contains(r#"<a:rPr lang="en-US" dirty="0"/>"#), "{sp}");
        for absent in [
            "sz=",
            " b=",
            "<a:latin",
            "<a:solidFill",
            "<a:lnSpc",
            "algn=",
            "txBox",
        ] {
            assert!(!sp.contains(absent), "{absent} in {sp}");
        }
    }
    assert!(template_fidelity_diagnostics(&laid).iter().all(|d| {
        d.message.contains("footer placeholder") || d.message.contains("slide-number placeholder")
    }));
}

#[test]
fn author_overrides_are_written_and_reported() {
    let laid = styled_deck(
        r#"<deck><style>.big { font-size: 40pt; }</style><slide layout="Content">
            <h1 class="big" placeholder="title" x="100pt" y="60pt" width="400pt" height="80pt">Moved</h1>
            <p placeholder="footer">Corp Confidential</p>
            <p placeholder="slide-number"><slide-number /></p>
        </slide></deck>"#,
    );
    let xml = slide_xml(&laid, 1);
    let title = shape_with(&xml, "Moved");
    assert!(title.contains(r#"sz="4000""#), "{title}");
    assert!(title.contains("<a:off"), "{title}");
    assert!(!shape_with(&xml, "Corp Confidential").contains("sz="));

    let warnings: Vec<_> = template_fidelity_diagnostics(&laid)
        .into_iter()
        .map(|d| d.message)
        .collect();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(
        warnings[0].contains("is at (100, 60) 400x80pt"),
        "{warnings:?}"
    );
    assert!(warnings[1].contains("font-size 40pt but layout 'Content' uses 28pt"));
}

#[test]
fn template_footers_add_layout_chrome_to_slides_that_lack_it() {
    let laid = styled_deck(
        r#"<deck footers="template">
            <slide layout="Content"><h1 placeholder="title">One</h1></slide>
            <slide layout="Content" no-footer><h1 placeholder="title">Two</h1></slide>
            <slide layout="Content"><h1 placeholder="title">Three</h1><p placeholder="footer">Own</p></slide>
        </deck>"#,
    );
    let first = slide_xml(&laid, 1);
    let footer = shape_with(&first, "Corp Confidential");
    assert!(
        footer.contains(r#"<p:ph type="ftr" idx="12"/>"#),
        "{footer}"
    );
    assert!(footer.contains("<p:spPr/>"), "{footer}");
    let number = shape_with(&first, r#"type="sldNum""#);
    assert!(number.contains(r#"type="slidenum""#), "{number}");

    let second = slide_xml(&laid, 2);
    assert!(!second.contains(r#"type="ftr""#) && !second.contains(r#"type="sldNum""#));

    let third = slide_xml(&laid, 3);
    assert_eq!(third.matches(r#"type="ftr""#).count(), 1);
    assert!(third.contains(">Own<") && !third.contains("Corp Confidential"));
    assert!(template_fidelity_diagnostics(&laid).is_empty());
}

#[test]
fn unknown_footers_value_is_reported_and_ignored() {
    let deck = parse_deck_str(r#"<deck footers="always"><slide/></deck>"#, None).unwrap();
    assert!(!deck.template_footers);
    assert!(
        deck.diagnostics
            .iter()
            .any(|d| d.message.contains("Unknown footers='always'"))
    );
}
