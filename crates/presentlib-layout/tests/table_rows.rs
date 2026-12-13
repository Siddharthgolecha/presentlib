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
