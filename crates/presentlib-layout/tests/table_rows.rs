use presentlib_layout::{fit_table_row_heights, layout_deck};
use presentlib_parse::parse_deck_str;
use presentlib_style::style_deck;

#[test]
fn tall_table_rows_get_more_space() {
    let html = r#"<deck><slide><table style="width: 160pt; font-size: 13pt;">
      <tr><th>A</th><th>B</th></tr>
      <tr><td>A long description that wraps across many lines in a narrow column.</td><td>3</td></tr>
      <tr><td>C</td><td>4</td></tr>
    </table></slide></deck>"#;
    let laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    let table = &laid.slides[0].root.children[0];
    let heights = &table.table_row_heights_pt;
    assert_eq!(heights.len(), 3);
    assert!(heights[1] > heights[0]);
    assert!(heights[1] > heights[2]);
    let fitted = fit_table_row_heights(3, table.rect.height, heights);
    assert!((fitted.iter().sum::<f32>() - table.rect.height).abs() < 0.01);
}

#[test]
fn explicit_height_preserves_row_ratios_when_constrained() {
    let heights = fit_table_row_heights(2, 50.0, &[30.0, 70.0]);
    assert_eq!(heights, vec![15.0, 35.0]);
}

#[test]
fn measures_wrapped_rows_at_the_width_resolved_by_flex() {
    let html = r#"<deck><slide padding="40pt">
        <row gap="20pt" align="start">
          <column width="400pt"><p>Side note</p></column>
          <column flex="1"><table col-widths="1,3">
            <tr><td>Decade chart</td><td>A long description that wraps across several lines in the resolved column width with a useful amount of text to fit.</td></tr>
          </table></column>
        </row>
    </slide></deck>"#;
    let laid = layout_deck(&style_deck(&parse_deck_str(html, None).unwrap()));
    let table = &laid.slides[0].root.children[0].children[1].children[0];
    assert!(table.table_row_heights_pt[0] > 37.0);
    assert!((table.rect.height - table.table_row_heights_pt[0]).abs() <= 1.0);
}
