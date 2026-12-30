use presentlib_layout::layout_deck;
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

#[test]
fn flex_main_axis_gaps_survive_auto_margin_distribution() {
    for (direction, writing_direction, margin, expected) in [
        ("row", "ltr", "left", [0.0, 60.0, 260.0]),
        ("row-reverse", "ltr", "right", [260.0, 200.0, 0.0]),
        ("row", "rtl", "right", [260.0, 200.0, 0.0]),
        ("column", "ltr", "top", [0.0, 60.0, 260.0]),
        ("column-reverse", "ltr", "bottom", [260.0, 200.0, 0.0]),
    ] {
        let html = format!(
            r#"<deck><style>
            #items {{ display: flex; width: 300pt; height: 300pt; flex-direction: {direction};
                direction: {writing_direction}; gap: 20pt; justify-content: center; }}
            #items > shape {{ flex: none; width: 40pt; height: 40pt; }}
            .last {{ margin-{margin}: auto; }}
            </style><slide><box id="items">
              <shape></shape><shape></shape><shape class="last"></shape>
            </box></slide></deck>"#
        );
        let deck = parse_deck_str(&html, None).unwrap();
        let laid = layout_deck(&style_deck(&deck));
        let container = &laid.slides[0].root.children[0];
        let positions: Vec<_> = container
            .children
            .iter()
            .map(|child| {
                if direction.starts_with("column") {
                    child.rect.y - container.rect.y
                } else {
                    child.rect.x - container.rect.x
                }
            })
            .collect();
        assert_eq!(positions, expected, "{direction} {writing_direction}");
    }
}

#[test]
fn wrapped_flex_lines_keep_their_own_gap_and_auto_margins() {
    let deck = parse_deck_str(
        r#"<deck><style>
        #items { display: flex; width: 200pt; height: 70pt;
            flex-direction: row; flex-wrap: wrap; gap: 20pt; align-content: start; }
        #items > shape { flex: none; width: 70pt; height: 25pt; }
        .end { margin-left: auto; }
        </style><slide><box id="items">
          <shape></shape><shape class="end"></shape><shape></shape><shape class="end"></shape>
        </box></slide></deck>"#,
        None,
    )
    .unwrap();
    let laid = layout_deck(&style_deck(&deck));
    let container = &laid.slides[0].root.children[0];
    let positions: Vec<_> = container
        .children
        .iter()
        .map(|child| {
            (
                child.rect.x - container.rect.x,
                child.rect.y - container.rect.y,
            )
        })
        .collect();
    assert_eq!(
        positions,
        [(0.0, 0.0), (130.0, 0.0), (0.0, 45.0), (130.0, 45.0)]
    );
}
