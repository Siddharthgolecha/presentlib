//! Minimal, spec-compliant OOXML `.xlsx` workbook generator for PowerPoint chart "Edit Data".

use std::io::{Cursor, Write};

use presentlib_ir::{ChartKind, ChartSpec, ErrorBarKind};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use presentlib_ir::text::xml_escape;

use crate::{ChartError, DEFAULT_BUBBLE_SIZE, category_label, series_name};

/// Convert 0-based column index to Excel column letters (`0 -> A`, `25 -> Z`, `26 -> AA`).
pub fn col_letter(mut col: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push((b'A' + (col % 26) as u8) as char);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.into_iter().rev().collect()
}

/// Build an embedded `.xlsx` ZIP archive containing `Sheet1` populated with `spec`'s data.
pub fn build_chart_xlsx(spec: &ChartSpec) -> Result<Vec<u8>, ChartError> {
    let sheet_xml = build_sheet1_xml(spec);

    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut cursor);
        let opts =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);

        let mut add = |path: &str, content: &str| -> Result<(), ChartError> {
            zip.start_file(path, opts)?;
            zip.write_all(content.as_bytes())?;
            Ok(())
        };

        add(
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
  <Default Extension="xml" ContentType="application/xml"/>
  <Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
  <Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>
"#,
        )?;
        add(
            "_rels/.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>
"#,
        )?;
        add(
            "xl/workbook.xml",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
  <sheets>
    <sheet name="Sheet1" sheetId="1" r:id="rId1"/>
  </sheets>
</workbook>
"#,
        )?;
        add(
            "xl/_rels/workbook.xml.rels",
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
  <Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>
"#,
        )?;
        add("xl/worksheets/sheet1.xml", &sheet_xml)?;
        zip.finish()?;
    }
    Ok(cursor.into_inner())
}

/// A1-style reference for the 0-based `col` and 1-based `row`.
fn cell_ref(col: usize, row: usize) -> String {
    format!("{}{}", col_letter(col), row)
}

fn inline_str_cell(col: usize, row: usize, text: &str) -> String {
    let r = cell_ref(col, row);
    format!(
        "<c r=\"{r}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
        xml_escape(text)
    )
}

/// Numeric `<c>` element at 0-based `col` and 1-based `row`.
pub(crate) fn num_cell(col: usize, row: usize, val: f64) -> String {
    let r = cell_ref(col, row);
    if val.is_finite() {
        format!("<c r=\"{r}\"><v>{val}</v></c>")
    } else {
        format!("<c r=\"{r}\"/>")
    }
}

/// `<row>` element holding already-rendered `cells`.
fn row_xml(row_num: usize, cells: &str) -> String {
    format!("    <row r=\"{row_num}\">{cells}</row>\n")
}

/// Error columns follow all scatter X/Y data, with two columns per axis per series.
pub(crate) fn scatter_error_column(
    series_count: usize,
    series_index: usize,
    horizontal: bool,
) -> usize {
    series_count * 2 + series_index * 4 + usize::from(!horizontal) * 2
}

/// Scatter/bubble layout: per series, columns X, Y (and Size for bubbles).
fn scatter_rows_xml(spec: &ChartSpec) -> String {
    let has_size = spec.kind == ChartKind::Bubble;
    let stride = if has_size { 3 } else { 2 };

    let mut header = String::new();
    for (s_idx, s) in spec.series.iter().enumerate() {
        let base = s_idx * stride;
        let name = series_name(s, s_idx);
        header.push_str(&inline_str_cell(base, 1, &format!("{name} X")));
        header.push_str(&inline_str_cell(base + 1, 1, &name));
        if has_size {
            header.push_str(&inline_str_cell(base + 2, 1, &format!("{name} Size")));
        }
    }
    for (index, series) in spec.series.iter().enumerate() {
        for (horizontal, axis, bars) in [
            (true, "X", &series.x_error_bars),
            (false, "Y", &series.error_bars),
        ] {
            if matches!(
                bars.as_ref().map(|bars| &bars.kind),
                Some(ErrorBarKind::Custom { .. })
            ) {
                let column = scatter_error_column(spec.series.len(), index, horizontal);
                let name = series_name(series, index);
                header.push_str(&inline_str_cell(
                    column,
                    1,
                    &format!("{name} {axis} Error +"),
                ));
                header.push_str(&inline_str_cell(
                    column + 1,
                    1,
                    &format!("{name} {axis} Error -"),
                ));
            }
        }
    }
    let mut rows_xml = row_xml(1, &header);

    let max_pts = spec
        .series
        .iter()
        .map(|s| s.values.len().max(s.x_values.len()))
        .max()
        .unwrap_or(0);
    for i in 0..max_pts {
        let row_num = i + 2;
        let mut cells = String::new();
        for (s_idx, s) in spec.series.iter().enumerate() {
            let base = s_idx * stride;
            if let Some(&yv) = s.values.get(i) {
                let xv = s.x_values.get(i).copied().unwrap_or((i + 1) as f64);
                cells.push_str(&num_cell(base, row_num, xv));
                cells.push_str(&num_cell(base + 1, row_num, yv));
                if has_size {
                    let sv = s.sizes.get(i).copied().unwrap_or(DEFAULT_BUBBLE_SIZE);
                    cells.push_str(&num_cell(base + 2, row_num, sv));
                }
            }
        }
        for (index, series) in spec.series.iter().enumerate() {
            for (horizontal, bars) in [(true, &series.x_error_bars), (false, &series.error_bars)] {
                if let Some(ErrorBarKind::Custom { plus, minus }) =
                    bars.as_ref().map(|bars| &bars.kind)
                {
                    let column = scatter_error_column(spec.series.len(), index, horizontal);
                    if let Some(&value) = plus.get(i) {
                        cells.push_str(&num_cell(column, row_num, value));
                    }
                    if let Some(&value) = minus.get(i) {
                        cells.push_str(&num_cell(column + 1, row_num, value));
                    }
                }
            }
        }
        rows_xml.push_str(&row_xml(row_num, &cells));
    }
    rows_xml
}

/// The first workbook column allocated to one series' custom error magnitudes.
///
/// Column 0 holds the categories and columns `1..=series_count` hold the series values; each
/// series then owns a pair of columns (plus, minus) after those.
pub(crate) fn custom_error_column(series_count: usize, series_index: usize) -> usize {
    let first_error_column = series_count + 1;
    first_error_column + series_index * 2
}

/// Category layout: column A holds the category, columns B.. hold the series values.
fn category_rows_xml(spec: &ChartSpec) -> String {
    let mut header = inline_str_cell(0, 1, "Category");
    for (s_idx, s) in spec.series.iter().enumerate() {
        header.push_str(&inline_str_cell(s_idx + 1, 1, &series_name(s, s_idx)));
    }
    for (i, series) in spec.series.iter().enumerate() {
        if let Some(ErrorBarKind::Custom { .. }) = series.error_bars.as_ref().map(|bars| &bars.kind)
        {
            let col = custom_error_column(spec.series.len(), i);
            let name = series_name(series, i);
            header.push_str(&inline_str_cell(col, 1, &format!("{name} Error +")));
            header.push_str(&inline_str_cell(col + 1, 1, &format!("{name} Error -")));
        }
    }
    let mut rows_xml = row_xml(1, &header);

    let max_rows = spec.categories.len().max(
        spec.series
            .iter()
            .map(|s| s.values.len())
            .max()
            .unwrap_or(0),
    );
    for i in 0..max_rows {
        let row_num = i + 2;
        let mut cells = inline_str_cell(0, row_num, &category_label(&spec.categories, i));
        for (s_idx, s) in spec.series.iter().enumerate() {
            if let Some(&v) = s.values.get(i) {
                cells.push_str(&num_cell(s_idx + 1, row_num, v));
            }
        }
        for (s_idx, s) in spec.series.iter().enumerate() {
            if let Some(ErrorBarKind::Custom { plus, minus }) =
                s.error_bars.as_ref().map(|bars| &bars.kind)
            {
                let col = custom_error_column(spec.series.len(), s_idx);
                if let Some(&v) = plus.get(i) {
                    cells.push_str(&num_cell(col, row_num, v));
                }
                if let Some(&v) = minus.get(i) {
                    cells.push_str(&num_cell(col + 1, row_num, v));
                }
            }
        }
        rows_xml.push_str(&row_xml(row_num, &cells));
    }
    rows_xml
}

fn build_sheet1_xml(spec: &ChartSpec) -> String {
    let rows_xml = if matches!(spec.kind, ChartKind::Scatter | ChartKind::Bubble) {
        scatter_rows_xml(spec)
    } else {
        category_rows_xml(spec)
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
{rows_xml}  </sheetData>
</worksheet>
"#
    )
}
