use presentlib_parse::parse_deck_str;

#[test]
fn static_disclosure_only_keeps_closed_summary_and_preserves_unmarked_content() {
    let source = r#"<deck><slide>
        <details static><summary>Closed summary</summary><p>Closed body</p><iframe /></details>
        <details static open><summary>Open summary</summary><p>Open body</p></details>
        <details static><p>Body without summary</p></details>
        <details><summary>Legacy summary</summary><p>Legacy body</p></details>
    </slide></deck>"#;
    let deck = parse_deck_str(source, None).unwrap();
    let output = serde_json::to_string(&deck.slides[0].root).unwrap();
    for present in ["Closed summary", "Open body", "Legacy body", "Details"] {
        assert!(output.contains(present), "{output}");
    }
    for absent in ["Closed body", "Body without summary"] {
        assert!(!output.contains(absent), "{output}");
    }
    assert_eq!(deck.diagnostics.len(), 2, "{:?}", deck.diagnostics);
    assert!(
        deck.diagnostics
            .iter()
            .all(|item| item.message.contains("expanded"))
    );
}
