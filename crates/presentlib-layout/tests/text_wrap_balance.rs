use presentlib_ir::NodeKind;
use presentlib_layout::{LayoutNode, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

fn by_id<'a>(node: &'a LayoutNode, id: &str) -> Option<&'a LayoutNode> {
    if node.node.id.as_deref() == Some(id) {
        return Some(node);
    }
    node.children.iter().find_map(|child| by_id(child, id))
}

#[test]
fn short_heading_balances_in_layout_and_preserves_the_authored_node() {
    let source = "alpha bravo charlie delta echo foxtrot golf hotel";
    let html = format!(
        r#"<deck><style>
            h1 {{ width:220pt; height:100pt; font-family:monospace; font-size:16pt;
                 line-height:20pt; text-wrap:balance; }}
        </style><slide>
            <h1 id="title">{source}</h1>
            <h1 id="explicit" wrap="true">{source}</h1>
        </slide></deck>"#
    );
    let deck = parse_deck_str(&html, None).unwrap();
    let laid = layout_deck(&style_deck(&deck));
    let title = by_id(&laid.slides[0].root, "title").unwrap();
    let explicit = by_id(&laid.slides[0].root, "explicit").unwrap();

    let NodeKind::Text { paragraphs, .. } = &title.node.kind else {
        panic!("the heading should remain an editable text node");
    };
    assert_eq!(paragraphs[0][0].text, source);
    assert!(matches!(
        &title.node.kind,
        NodeKind::Text { wrap: true, .. }
    ));
    assert!(matches!(
        &explicit.node.kind,
        NodeKind::Text { wrap: true, .. }
    ));
    assert!(title.text_usage.as_ref().unwrap().lines >= 2);
    assert!(explicit.text_usage.as_ref().unwrap().lines >= 2);
    let visible = title.visible_text.as_ref().expect("shared balanced text");
    let visible_text = visible[0]
        .iter()
        .map(|span| span.text.as_str())
        .collect::<String>();
    assert!(visible_text.contains('\n'));
    assert_eq!(visible_text.replace('\n', ""), source);
    assert!(
        !laid
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("text-wrap: balance")),
        "{:?}",
        laid.diagnostics
    );
}

#[test]
fn unsupported_balance_targets_report_a_diagnostic_without_added_breaks() {
    let html = r#"<deck><style>
        p { width:150pt; height:80pt; text-wrap:balance; }
        h1 { width:150pt; height:80pt; text-wrap:balance; }
        h2 { width:150pt; height:80pt; text-wrap:balance; }
    </style><slide>
        <p id="paragraph">A paragraph with a deliberately short wrapping example</p>
        <h1 id="columns" text-columns="2">A title with multiple native text columns</h1>
        <h2 id="nowrap" wrap="false">A title that explicitly disables wrapping</h2>
    </slide></deck>"#;
    let deck = parse_deck_str(html, None).unwrap();
    let laid = layout_deck(&style_deck(&deck));

    for id in ["paragraph", "columns", "nowrap"] {
        let node = by_id(&laid.slides[0].root, id).unwrap();
        assert!(
            node.visible_text.is_none(),
            "{id} unexpectedly got fixed breaks"
        );
    }
    assert_eq!(
        laid.diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message.contains("text-wrap: balance"))
            .count(),
        3
    );
}
