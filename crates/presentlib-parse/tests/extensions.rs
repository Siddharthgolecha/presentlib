#![cfg(feature = "script")]

use presentlib_ir::NodeKind;
use presentlib_parse::{CompilerOptions, ExtensionRegistry, parse_deck_str_with_options};

#[test]
fn extension_calls_lower_and_transform_before_styles() {
    let mut extensions = ExtensionRegistry::default();
    extensions
        .register_function("sales.double", |value, _| {
            let input = value.as_i64().ok_or("expected integer")?;
            Ok(input.saturating_mul(2).into())
        })
        .unwrap();
    assert!(
        extensions
            .register_function("sales.double", |value, _| Ok(value))
            .is_err()
    );
    extensions
        .register_element("sales-kpi", |mut element| {
            element.tag = "p".into();
            Ok(element)
        })
        .unwrap();
    for (name, suffix) in [("sales.first", "one"), ("sales.second", "two")] {
        extensions
            .register_transform(name, move |nodes| {
                if let Some(presentlib_ir::RawNode::Element(deck)) = nodes.first_mut() {
                    deck.attrs
                        .entry("title".into())
                        .or_default()
                        .push_str(suffix);
                }
                Ok(())
            })
            .unwrap();
    }
    let options = CompilerOptions {
        extensions: Some(&extensions),
        ..Default::default()
    };
    let deck = parse_deck_str_with_options(
        r#"<deck><script>const q = presentlib.call("sales.double", 21)</script><slide><sales-kpi>{{ q }}</sales-kpi></slide></deck>"#,
        None, &options,
    ).unwrap();
    assert_eq!(deck.title.as_deref(), Some("onetwo"));
    let NodeKind::Text { paragraphs, .. } = &deck.slides[0].root.children()[0].kind else {
        panic!("custom element did not lower to text");
    };
    assert_eq!(paragraphs[0][0].text, "42");
    let error = parse_deck_str_with_options(
        "<deck>\n<script>presentlib.data('missing.provider')</script><slide/></deck>",
        None,
        &options,
    )
    .unwrap_err()
    .to_string();
    assert!(error.contains("<deck>:2:1"), "{error}");
    assert!(error.contains("missing.provider"), "{error}");
    let invalid = parse_deck_str_with_options(
        r#"<deck><script>presentlib.call("sales.double", {amount: NaN})</script><slide/></deck>"#,
        None,
        &options,
    )
    .unwrap_err()
    .to_string();
    assert!(
        invalid.contains("requires JSON-compatible arguments"),
        "{invalid}"
    );
}
