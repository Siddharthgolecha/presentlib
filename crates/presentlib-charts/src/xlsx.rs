//! Minimal, spec-compliant OOXML `.xlsx` workbook generator for PowerPoint chart "Edit Data".

use std::io::{Cursor, Write};

use presentlib_ir::{ChartKind, ChartSpec, ErrorBarKind};
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use presentlib_ir::text::xml_escape;

use crate::ChartError;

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

fn inline_str_cell(col: usize, row: usize, text: &str) -> String {
    let r = format!("{}{}", col_letter(col), row);
    format!(
        "<c r=\"{r}\" t=\"inlineStr\"><is><t>{}</t></is></c>",
        xml_escape(text)
    )
}

fn num_cell(col: usize, row: usize, val: f32) -> String {
    let r = format!("{}{}", col_letter(col), row);
    format!("<c r=\"{r}\"><v>{val}</v></c>")
}

fn build_sheet1_xml(spec: &ChartSpec) -> String {
    let mut rows_xml = String::new();

    if matches!(spec.kind, ChartKind::Scatter | ChartKind::Bubble) {
        // Row 1: headers — for each series, X, Y (and Size for Bubble)
        let stride = if spec.kind == ChartKind::Bubble { 3 } else { 2 };
        let mut r1 = String::from("    <row r=\"1\">");
        for (s_idx, s) in spec.series.iter().enumerate() {
            let base = s_idx * stride;
            let name = if s.name.is_empty() {
                format!("Series {}", s_idx + 1)
            } else {
                s.name.clone()
            };
            r1.push_str(&inline_str_cell(base, 1, &format!("{name} X")));
            r1.push_str(&inline_str_cell(base + 1, 1, &name));
            if stride == 3 {
                r1.push_str(&inline_str_cell(base + 2, 1, &format!("{name} Size")));
            }
        }
        r1.push_str("</row>\n");
        rows_xml.push_str(&r1);

        let max_pts = spec
            .series
            .iter()
            .map(|s| s.values.len().max(s.x_values.len()))
            .max()
            .unwrap_or(0);
        for i in 0..max_pts {
            let row_num = i + 2;
            let mut r = format!("    <row r=\"{row_num}\">");
            for (s_idx, s) in spec.series.iter().enumerate() {
                let base = s_idx * stride;
                if let Some(&yv) = s.values.get(i) {
                    let xv = s.x_values.get(i).copied().unwrap_or((i + 1) as f32);
                    r.push_str(&num_cell(base, row_num, xv));
                    r.push_str(&num_cell(base + 1, row_num, yv));
                    if stride == 3 {
                        let sv = s.sizes.get(i).copied().unwrap_or(10.0);
                        r.push_str(&num_cell(base + 2, row_num, sv));
                    }
                }
            }
            r.push_str("</row>\n");
            rows_xml.push_str(&r);
        }
    } else {
        // Category-based charts: Col A = Category, Col B.. = Series values
        let mut r1 = String::from("    <row r=\"1\">");
        r1.push_str(&inline_str_cell(0, 1, "Category"));
        for (s_idx, s) in spec.series.iter().enumerate() {
            let name = if s.name.is_empty() {
                format!("Series {}", s_idx + 1)
            } else {
                s.name.clone()
            };
            r1.push_str(&inline_str_cell(s_idx + 1, 1, &name));
            if let Some(ErrorBarKind::Custom { .. }) = s.error_bars.as_ref().map(|b| &b.kind) {
                let custom_col = spec.series.len() + 1 + s_idx * 2;
                r1.push_str(&inline_str_cell(custom_col, 1, &format!("{name} Error +")));
                r1.push_str(&inline_str_cell(
                    custom_col + 1,
                    1,
                    &format!("{name} Error -"),
                ));
            }
        }
        r1.push_str("</row>\n");
        rows_xml.push_str(&r1);

        let max_rows = spec.categories.len().max(
            spec.series
                .iter()
                .map(|s| {
                    let custom_len = match s.error_bars.as_ref().map(|b| &b.kind) {
                        Some(ErrorBarKind::Custom { plus, minus }) => plus.len().max(minus.len()),
                        _ => 0,
                    };
                    s.values.len().max(custom_len)
                })
                .max()
                .unwrap_or(0),
        );
        for i in 0..max_rows {
            let row_num = i + 2;
            let mut r = format!("    <row r=\"{row_num}\">");
            let cat = spec
                .categories
                .get(i)
                .cloned()
                .unwrap_or_else(|| format!("Item {}", i + 1));
            r.push_str(&inline_str_cell(0, row_num, &cat));
            for (s_idx, s) in spec.series.iter().enumerate() {
                if let Some(&v) = s.values.get(i) {
                    r.push_str(&num_cell(s_idx + 1, row_num, v));
                }
                if let Some(ErrorBarKind::Custom { plus, minus }) =
                    s.error_bars.as_ref().map(|bars| &bars.kind)
                {
                    let custom_col = spec.series.len() + 1 + s_idx * 2;
                    if let Some(&v) = plus.get(i) {
                        r.push_str(&num_cell(custom_col, row_num, v));
                    }
                    if let Some(&v) = minus.get(i) {
                        r.push_str(&num_cell(custom_col + 1, row_num, v));
                    }
                }
            }
            r.push_str("</row>\n");
            rows_xml.push_str(&r);
        }
    }

    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
  <sheetData>
{rows_xml}  </sheetData>
</worksheet>
"#
    )
}
