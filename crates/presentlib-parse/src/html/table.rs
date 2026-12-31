use presentlib_ir::{
    HAlign, NodeKind, RawElement as Element, RawNode as DomNode, RichSpan, SourceBranch, TableCell,
    TableCellOverlay, VAlign,
};

use crate::css::parse_declarations;

use super::inline::{extract_rich_paragraphs_with_source, source_siblings};
use super::util::parse_f32_list;

/// Estimated text width per character, in relative column-width units.
const AUTO_WIDTH_PER_CHAR: f32 = 0.48;
/// Padding added to the estimated text width, in relative column-width units.
const AUTO_WIDTH_PADDING: f32 = 2.0;

/// Which span directions cover a grid position.
#[derive(Clone, Copy)]
struct Coverage {
    horizontal: bool,
    vertical: bool,
}

impl Coverage {
    /// Coverage of the position `row_offset` rows / `col_offset` columns from a cell's origin.
    fn at_offset(row_offset: usize, col_offset: usize) -> Self {
        Self {
            horizontal: col_offset > 0,
            vertical: row_offset > 0,
        }
    }
}

#[derive(Clone)]
pub(super) struct RawCell {
    source_path: Vec<SourceBranch>,
    spans: Vec<RichSpan>,
    header: bool,
    row_header: bool,
    align: Option<HAlign>,
    colspan: usize,
    rowspan: usize,
    fill: Option<String>,
    text_color: Option<String>,
    border_color: Option<String>,
    border_top: Option<String>,
    border_right: Option<String>,
    border_bottom: Option<String>,
    border_left: Option<String>,
    padding: Option<[f32; 4]>,
    valign: Option<VAlign>,
    paragraphs: Vec<Vec<RichSpan>>,
    overlays: Vec<TableCellOverlay>,
    nested: Option<FlatTable>,
    covered_h: bool,
    covered_v: bool,
}

impl RawCell {
    /// Empty filler cell for grid positions no source cell occupies.
    fn empty() -> Self {
        Self {
            source_path: Vec::new(),
            spans: Vec::new(),
            header: false,
            row_header: false,
            align: None,
            colspan: 1,
            rowspan: 1,
            fill: None,
            text_color: None,
            border_color: None,
            border_top: None,
            border_right: None,
            border_bottom: None,
            border_left: None,
            padding: None,
            valign: None,
            paragraphs: Vec::new(),
            overlays: Vec::new(),
            nested: None,
            covered_h: false,
            covered_v: false,
        }
    }

    /// Placeholder for a grid position covered by `self`'s col/row span.
    fn covered_placeholder(&self, coverage: Coverage) -> Self {
        Self {
            source_path: Vec::new(),
            spans: Vec::new(),
            header: self.header,
            row_header: self.row_header,
            align: self.align,
            colspan: 1,
            rowspan: 1,
            fill: self.fill.clone(),
            text_color: self.text_color.clone(),
            border_color: self.border_color.clone(),
            border_top: self.border_top.clone(),
            border_right: self.border_right.clone(),
            border_bottom: self.border_bottom.clone(),
            border_left: self.border_left.clone(),
            padding: self.padding,
            valign: self.valign,
            paragraphs: Vec::new(),
            overlays: Vec::new(),
            nested: None,
            covered_h: coverage.horizontal,
            covered_v: coverage.vertical,
        }
    }

    /// Style-only cell for a nested-table cell, inheriting unset styles from its `parent`.
    fn inherit_from_parent(&self, parent: &RawCell) -> Self {
        Self {
            source_path: self.source_path.clone(),
            spans: Vec::new(),
            header: self.header || parent.header,
            row_header: self.row_header || parent.row_header,
            align: self.align.or(parent.align),
            colspan: 1,
            rowspan: 1,
            fill: self.fill.clone().or_else(|| parent.fill.clone()),
            text_color: self
                .text_color
                .clone()
                .or_else(|| parent.text_color.clone()),
            border_color: self
                .border_color
                .clone()
                .or_else(|| parent.border_color.clone()),
            border_top: self
                .border_top
                .clone()
                .or_else(|| parent.border_top.clone()),
            border_right: self
                .border_right
                .clone()
                .or_else(|| parent.border_right.clone()),
            border_bottom: self
                .border_bottom
                .clone()
                .or_else(|| parent.border_bottom.clone()),
            border_left: self
                .border_left
                .clone()
                .or_else(|| parent.border_left.clone()),
            padding: self.padding.or(parent.padding),
            valign: self.valign.or(parent.valign),
            paragraphs: Vec::new(),
            overlays: self.overlays.clone(),
            nested: None,
            covered_h: false,
            covered_v: false,
        }
    }

    fn is_covered(&self) -> bool {
        self.covered_h || self.covered_v
    }
}

#[derive(Clone)]
pub(super) struct FlatTable {
    grid: Vec<Vec<RawCell>>,
    col_widths: Vec<f32>,
}

impl FlatTable {
    fn row_count(&self) -> usize {
        self.grid.len().max(1)
    }

    fn col_count(&self) -> usize {
        self.grid.first().map(|row| row.len()).unwrap_or(1).max(1)
    }
}

pub(super) fn gcd(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

const MAX_TABLE_SPAN: usize = 64;
const MAX_TABLE_COLS: usize = 256;
const MAX_TABLE_ROWS: usize = 4096;
const MAX_TABLE_CELLS: usize = 20_000;

pub(super) fn checked_lcm(a: usize, b: usize) -> Option<usize> {
    (a / gcd(a, b)).checked_mul(b)
}

/// Column widths sized to the longest text in each column, spreading spanned cells evenly.
fn auto_col_widths(grid: &[Vec<RawCell>], n_cols: usize) -> Vec<f32> {
    let mut widths = vec![1.0f32; n_cols];
    for row in grid {
        let mut c = 0;
        while c < row.len() {
            let cell = &row[c];
            if !cell.is_covered() {
                let span = cell.colspan.max(1).min(n_cols - c);
                let text: String = cell.spans.iter().map(|s| s.text.as_str()).collect();
                let desired = (text.chars().count() as f32 * AUTO_WIDTH_PER_CHAR
                    + AUTO_WIDTH_PADDING)
                    .max(span as f32);
                let existing: f32 = widths[c..c + span].iter().sum();
                if desired > existing {
                    let bump = (desired - existing) / span as f32;
                    for w in &mut widths[c..c + span] {
                        *w += bump;
                    }
                }
            }
            c += cell.colspan.max(1);
        }
    }
    widths
}

pub(super) fn parse_raw_table(el: &Element) -> FlatTable {
    parse_table_at(el, &[])
}

fn parse_table_at(el: &Element, source_path: &[SourceBranch]) -> FlatTable {
    let auto_widths = el
        .attrs
        .get("col-widths")
        .is_some_and(|s| s.trim().eq_ignore_ascii_case("auto"));
    let mut col_widths = el
        .attrs
        .get("col-widths")
        .filter(|s| !s.trim().eq_ignore_ascii_case("auto"))
        .map(|s| parse_f32_list(s))
        .unwrap_or_default();
    if col_widths.is_empty() && !auto_widths {
        col_widths = parse_colgroup_widths(&el.children);
    }
    let mut raw_rows: Vec<Vec<RawCell>> = Vec::new();
    collect_raw_table_rows(&el.children, source_path, &mut raw_rows);

    let (grid, max_cols) = place_cells_in_grid(raw_rows);
    let n_cols = max_cols.max(1);
    let norm_grid = normalize_grid(grid, n_cols);
    let base_widths = if auto_widths {
        auto_col_widths(&norm_grid, n_cols)
    } else if col_widths.len() == n_cols {
        col_widths
    } else {
        vec![1.0; n_cols]
    };

    if norm_grid.iter().flatten().all(|c| c.nested.is_none()) {
        return FlatTable {
            grid: norm_grid,
            col_widths: base_widths,
        };
    }
    expand_nested_tables(norm_grid, base_widths)
}

/// Lay out cells on a grid, honouring colspan/rowspan. Returns the grid and widest column count.
fn place_cells_in_grid(raw_rows: Vec<Vec<RawCell>>) -> (Vec<Vec<Option<RawCell>>>, usize) {
    let mut grid: Vec<Vec<Option<RawCell>>> = Vec::new();
    let mut max_cols = 0usize;
    for (r_idx, r_cells) in raw_rows.into_iter().take(MAX_TABLE_ROWS).enumerate() {
        if grid.len() <= r_idx {
            grid.resize_with(r_idx + 1, Vec::new);
        }
        let mut c_idx = 0usize;
        for cell in r_cells {
            while grid[r_idx].get(c_idx).is_some_and(|s| s.is_some()) {
                c_idx += 1;
            }
            if c_idx >= MAX_TABLE_COLS {
                break;
            }
            let cs = cell
                .colspan
                .clamp(1, MAX_TABLE_SPAN)
                .min(MAX_TABLE_COLS - c_idx);
            let rs = cell
                .rowspan
                .clamp(1, MAX_TABLE_SPAN)
                .min(MAX_TABLE_ROWS - r_idx);
            let next_max_cols = max_cols.max(c_idx + cs);
            let next_max_rows = grid.len().max(r_idx + rs);
            if next_max_rows.saturating_mul(next_max_cols) > MAX_TABLE_CELLS {
                break;
            }
            max_cols = next_max_cols;
            for dr in 0..rs {
                let rr = r_idx + dr;
                if grid.len() <= rr {
                    grid.resize_with(rr + 1, Vec::new);
                }
                if grid[rr].len() < c_idx + cs {
                    grid[rr].resize(c_idx + cs, None);
                }
                for dc in 0..cs {
                    grid[rr][c_idx + dc] = Some(if dr == 0 && dc == 0 {
                        cell.clone()
                    } else {
                        cell.covered_placeholder(Coverage::at_offset(dr, dc))
                    });
                }
            }
            c_idx += cs;
        }
    }
    (grid, max_cols)
}

/// Pad every row to `n_cols`, filling holes with empty cells.
fn normalize_grid(grid: Vec<Vec<Option<RawCell>>>, n_cols: usize) -> Vec<Vec<RawCell>> {
    grid.into_iter()
        .map(|row| {
            (0..n_cols)
                .map(|c| {
                    row.get(c)
                        .and_then(|x| x.clone())
                        .unwrap_or_else(RawCell::empty)
                })
                .collect()
        })
        .collect()
}

fn parse_data_bar_overlay(el: &Element, color: Option<String>) -> TableCellOverlay {
    TableCellOverlay::DataBar {
        value: el
            .attrs
            .get("value")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0),
        min: el
            .attrs
            .get("min")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.0),
        max: el
            .attrs
            .get("max")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0),
        color,
        track: el.attrs.get("track").cloned(),
    }
}

/// `None` when the sparkline has no values.
fn parse_sparkline_overlay(el: &Element, color: Option<String>) -> Option<TableCellOverlay> {
    let values = el
        .attrs
        .get("values")
        .map(|s| parse_f32_list(s))
        .unwrap_or_default();
    if values.is_empty() {
        return None;
    }
    Some(TableCellOverlay::Sparkline {
        values,
        color,
        width: el
            .attrs
            .get("stroke-width")
            .and_then(|v| v.trim_end_matches("pt").parse().ok())
            .unwrap_or(1.5),
    })
}

fn parse_visual_overlay(child: &DomNode) -> Option<TableCellOverlay> {
    let DomNode::Element(el) = child else {
        return None;
    };
    let shallow;
    let target = if el.tag == "box" && !el.children.is_empty() {
        shallow = DomNode::Element(Element {
            children: Vec::new(),
            ..el.clone()
        });
        &shallow
    } else {
        child
    };
    let node = super::lower::lower_node(target).ok().flatten()?;
    matches!(
        &node.kind,
        NodeKind::Shape { .. }
            | NodeKind::Box { .. }
            | NodeKind::Icon { .. }
            | NodeKind::Image { .. }
            | NodeKind::Svg { .. }
            | NodeKind::Chart(_)
            | NodeKind::SmartArt(_)
    )
    .then(|| TableCellOverlay::Visual {
        node: Box::new(node),
    })
}

fn parse_cell_overlays(cell: &Element) -> Vec<TableCellOverlay> {
    const MAX_CELL_OVERLAYS: usize = 64;
    const MAX_CELL_OVERLAY_DEPTH: usize = 32;
    fn collect(nodes: &[DomNode], depth: usize, out: &mut Vec<TableCellOverlay>) {
        if depth >= MAX_CELL_OVERLAY_DEPTH || out.len() >= MAX_CELL_OVERLAYS {
            return;
        }
        for child in nodes {
            if out.len() >= MAX_CELL_OVERLAYS {
                break;
            }
            let DomNode::Element(el) = child else {
                continue;
            };
            let color = el
                .attrs
                .get("color")
                .or_else(|| el.attrs.get("bg"))
                .cloned();
            match el.tag.as_str() {
                "data-bar" => out.push(parse_data_bar_overlay(el, color)),
                "sparkline" => out.extend(parse_sparkline_overlay(el, color)),
                "box" => {
                    out.extend(parse_visual_overlay(child));
                    collect(&el.children, depth + 1, out);
                }
                "shape" | "icon" | "img" | "svg" | "chart" | "smartart" => {
                    out.extend(parse_visual_overlay(child));
                }
                _ => collect(&el.children, depth + 1, out),
            }
        }
    }
    let mut overlays = Vec::new();
    collect(&cell.children, 0, &mut overlays);
    overlays
}

/// Row/column subdivision factors and offsets needed to inline nested tables into one grid.
struct ExpansionPlan {
    row_mult: Vec<usize>,
    col_mult: Vec<usize>,
    row_off: Vec<usize>,
    col_off: Vec<usize>,
    total_r: usize,
    total_c: usize,
}

impl ExpansionPlan {
    fn try_new(grid: &[Vec<RawCell>], n_cols: usize) -> Option<Self> {
        let n_rows = grid.len();
        let mut col_mult = vec![1usize; n_cols];
        let mut row_mult = vec![1usize; n_rows];
        for (r, row) in grid.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                if let Some(sub) = &cell.nested {
                    if cell.colspan == 1 {
                        col_mult[c] = checked_lcm(col_mult[c], sub.col_count())?;
                    }
                    if cell.rowspan == 1 {
                        row_mult[r] = checked_lcm(row_mult[r], sub.row_count())?;
                    }
                }
            }
        }
        let total_r = row_mult
            .iter()
            .try_fold(0usize, |acc, &m| acc.checked_add(m))?;
        let total_c = col_mult
            .iter()
            .try_fold(0usize, |acc, &m| acc.checked_add(m))?;
        if total_r > MAX_TABLE_ROWS
            || total_c > MAX_TABLE_COLS
            || total_r.checked_mul(total_c)? > MAX_TABLE_CELLS
        {
            return None;
        }
        let row_off = prefix_offsets(&row_mult);
        let col_off = prefix_offsets(&col_mult);
        Some(Self {
            total_r,
            total_c,
            row_mult,
            col_mult,
            row_off,
            col_off,
        })
    }
}

fn prefix_offsets(mults: &[usize]) -> Vec<usize> {
    let mut acc = 0usize;
    mults
        .iter()
        .map(|&m| {
            let start = acc;
            acc += m;
            start
        })
        .collect()
}

fn expand_nested_tables(norm_grid: Vec<Vec<RawCell>>, base_widths: Vec<f32>) -> FlatTable {
    let n_rows = norm_grid.len();
    let n_cols = base_widths.len();
    let Some(plan) = ExpansionPlan::try_new(&norm_grid, n_cols) else {
        return FlatTable {
            grid: norm_grid,
            col_widths: base_widths,
        };
    };
    let exp_widths = expanded_col_widths(&norm_grid, &base_widths, &plan.col_mult);

    let mut exp_grid: Vec<Vec<Option<RawCell>>> = vec![vec![None; plan.total_c]; plan.total_r];
    for (r, row) in norm_grid.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if cell.is_covered() {
                continue;
            }
            let span_r: usize = (r..(r + cell.rowspan).min(n_rows))
                .map(|rr| plan.row_mult[rr])
                .sum();
            let span_c: usize = (c..(c + cell.colspan).min(n_cols))
                .map(|cc| plan.col_mult[cc])
                .sum();
            let region = CellRegion {
                origin: (plan.row_off[r], plan.col_off[c]),
                span: (span_r, span_c),
            };
            match &cell.nested {
                Some(sub) => place_nested_cells(&mut exp_grid, &plan, region, cell, sub),
                None => place_spanned_cell(&mut exp_grid, &plan, region, cell),
            }
        }
    }

    let final_grid = exp_grid
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|c| c.unwrap_or_else(RawCell::empty))
                .collect()
        })
        .collect();

    FlatTable {
        grid: final_grid,
        col_widths: exp_widths,
    }
}

/// Column widths after subdividing each column `col_mult[c]` times.
fn expanded_col_widths(grid: &[Vec<RawCell>], base_widths: &[f32], col_mult: &[usize]) -> Vec<f32> {
    let mut exp_widths = Vec::with_capacity(col_mult.iter().sum());
    for (c, &w) in base_widths.iter().enumerate() {
        let m = col_mult[c];
        let nested_sub = grid
            .iter()
            .filter_map(|row| row[c].nested.as_ref())
            .find(|sub| sub.col_widths.len() == m);
        if let Some(sub) = nested_sub {
            let sw_sum: f32 = sub.col_widths.iter().sum::<f32>().max(0.001);
            for &sw in &sub.col_widths {
                exp_widths.push(w * (sw / sw_sum));
            }
        } else {
            for _ in 0..m {
                exp_widths.push(w / m as f32);
            }
        }
    }
    exp_widths
}

#[derive(Clone, Copy)]
struct CellRegion {
    origin: (usize, usize),
    span: (usize, usize),
}

/// Inline a nested table's cells into the expanded grid at `region.origin`.
fn place_nested_cells(
    exp_grid: &mut [Vec<Option<RawCell>>],
    plan: &ExpansionPlan,
    region: CellRegion,
    parent: &RawCell,
    sub: &FlatTable,
) {
    let (r0, c0) = region.origin;
    let (span_r, span_c) = region.span;
    let r_scale = (span_r / sub.row_count()).max(1);
    let c_scale = (span_c / sub.col_count()).max(1);
    for (sr, srow) in sub.grid.iter().enumerate() {
        for (sc, scell) in srow.iter().enumerate() {
            if scell.is_covered() {
                continue;
            }
            let rr0 = r0 + sr * r_scale;
            let cc0 = c0 + sc * c_scale;
            let cs = scell.colspan * c_scale;
            let rs = scell.rowspan * r_scale;
            let styled = scell.inherit_from_parent(parent);
            for dr in 0..rs {
                for dc in 0..cs {
                    let tr = rr0 + dr;
                    let tc = cc0 + dc;
                    if tr < plan.total_r && tc < plan.total_c {
                        exp_grid[tr][tc] = Some(if dr == 0 && dc == 0 {
                            RawCell {
                                spans: scell.spans.clone(),
                                colspan: cs,
                                rowspan: rs,
                                ..styled.clone()
                            }
                        } else {
                            RawCell {
                                covered_h: dc > 0,
                                covered_v: dr > 0,
                                overlays: Vec::new(),
                                ..styled.clone()
                            }
                        });
                    }
                }
            }
        }
    }
}

/// Place a plain (non-nested) cell, stretched to cover its subdivided span.
fn place_spanned_cell(
    exp_grid: &mut [Vec<Option<RawCell>>],
    plan: &ExpansionPlan,
    region: CellRegion,
    cell: &RawCell,
) {
    let (r0, c0) = region.origin;
    let (span_r, span_c) = region.span;
    for dr in 0..span_r {
        for dc in 0..span_c {
            let tr = r0 + dr;
            let tc = c0 + dc;
            if tr < plan.total_r && tc < plan.total_c {
                exp_grid[tr][tc] = Some(if dr == 0 && dc == 0 {
                    RawCell {
                        colspan: span_c,
                        rowspan: span_r,
                        ..cell.clone()
                    }
                } else {
                    cell.covered_placeholder(Coverage::at_offset(dr, dc))
                });
            }
        }
    }
}

pub(super) struct ParsedTable {
    pub(super) rows: Vec<Vec<TableCell>>,
    pub(super) col_widths: Vec<f32>,
    pub(super) caption: Option<Vec<Vec<RichSpan>>>,
    pub(super) footer_row_count: usize,
}

pub(super) fn parse_and_flatten_table(el: &Element) -> ParsedTable {
    let flat = parse_raw_table(el);
    let caption = parse_table_caption(&el.children);
    let footer_row_count = count_tfoot_rows(&el.children);
    let rows = flat
        .grid
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|c| TableCell {
                    source_path: c.source_path,
                    spans: c.spans,
                    header: c.header,
                    row_header: c.row_header,
                    align: c.align,
                    colspan: c.colspan,
                    rowspan: c.rowspan,
                    fill: c.fill,
                    text_color: c.text_color,
                    border_color: c.border_color,
                    border_top: c.border_top,
                    border_right: c.border_right,
                    border_bottom: c.border_bottom,
                    border_left: c.border_left,
                    padding: c.padding,
                    valign: c.valign,
                    overlays: c.overlays,
                    paragraphs: c.paragraphs,
                    merged_h: c.covered_h,
                    merged_v: c.covered_v,
                })
                .collect()
        })
        .collect();
    ParsedTable {
        rows,
        col_widths: flat.col_widths,
        caption,
        footer_row_count,
    }
}

fn parse_table_caption(children: &[DomNode]) -> Option<Vec<Vec<RichSpan>>> {
    for el in children.iter().filter_map(as_element) {
        if el.tag == "caption" {
            let paras = extract_rich_paragraphs_with_source(&el.children);
            if paras.iter().any(|p| !p.is_empty()) {
                return Some(paras);
            }
        }
    }
    None
}

fn count_tfoot_rows(children: &[DomNode]) -> usize {
    let mut count = 0usize;
    for el in children.iter().filter_map(as_element) {
        if el.tag == "tfoot" {
            count += el
                .children
                .iter()
                .filter_map(as_element)
                .filter(|c| c.tag == "tr")
                .count();
        }
    }
    count
}

fn parse_colgroup_widths(children: &[DomNode]) -> Vec<f32> {
    let mut widths = Vec::new();
    for el in children.iter().filter_map(as_element) {
        match el.tag.as_str() {
            "colgroup" => {
                let col_children: Vec<&Element> = el
                    .children
                    .iter()
                    .filter_map(as_element)
                    .filter(|c| c.tag == "col")
                    .collect();
                if col_children.is_empty() {
                    let span = parse_col_span(el);
                    let w = parse_col_width_weight(el).unwrap_or(1.0);
                    widths.extend(std::iter::repeat_n(w, span));
                } else {
                    for col in col_children {
                        let span = parse_col_span(col);
                        let w = parse_col_width_weight(col).unwrap_or(1.0);
                        widths.extend(std::iter::repeat_n(w, span));
                    }
                }
            }
            "col" => {
                let span = parse_col_span(el);
                let w = parse_col_width_weight(el).unwrap_or(1.0);
                widths.extend(std::iter::repeat_n(w, span));
            }
            _ => {}
        }
    }
    widths
}

fn parse_col_span(el: &Element) -> usize {
    el.attrs
        .get("span")
        .and_then(|s| s.trim().parse::<usize>().ok())
        .unwrap_or(1)
        .clamp(1, 64)
}

fn parse_col_width_weight(el: &Element) -> Option<f32> {
    let raw = el.attrs.get("width").cloned().or_else(|| {
        el.attrs.get("style").and_then(|style| {
            parse_declarations(style)
                .into_iter()
                .rev()
                .find(|d| d.name == "width")
                .map(|d| d.value)
        })
    })?;
    let trimmed = raw.trim();
    if let Some(pct) = trimmed.strip_suffix('%') {
        return pct
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0);
    }
    if let Some(fr) = trimmed.strip_suffix("fr") {
        return fr
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite() && *v > 0.0);
    }
    presentlib_ir::units::parse_pt(trimmed)
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn collect_raw_table_rows(
    nodes: &[DomNode],
    ancestors: &[SourceBranch],
    out: &mut Vec<Vec<RawCell>>,
) {
    let siblings = source_siblings(nodes);
    let mut direct_group_start = None;
    for (index, el) in nodes.iter().filter_map(as_element).enumerate() {
        let mut source_path = ancestors.to_vec();
        source_path.push(SourceBranch {
            index,
            siblings: siblings.clone(),
        });
        match el.tag.as_str() {
            "thead" | "tbody" | "tfoot" => {
                resolve_zero_rowspans(out, direct_group_start.take());
                let group_start = out.len();
                collect_raw_table_rows(&el.children, &source_path, out);
                resolve_zero_rowspans(out, Some(group_start));
            }
            "tr" => {
                direct_group_start.get_or_insert(out.len());
                let cells = source_siblings(&el.children);
                let row: Vec<_> = el
                    .children
                    .iter()
                    .filter_map(as_element)
                    .enumerate()
                    .filter(|(_, cell)| matches!(cell.tag.as_str(), "td" | "th"))
                    .map(|(index, cell)| {
                        let mut path = source_path.clone();
                        path.push(SourceBranch {
                            index,
                            siblings: cells.clone(),
                        });
                        parse_raw_cell(cell, path)
                    })
                    .collect();
                out.push(row);
            }
            _ => {}
        }
    }
    resolve_zero_rowspans(out, direct_group_start);
}

/// Resolve HTML's `rowspan="0"` to the end of its row group, respecting the span cap.
fn resolve_zero_rowspans(rows: &mut [Vec<RawCell>], group_start: Option<usize>) {
    let Some(group_start) = group_start else {
        return;
    };
    let group_end = rows.len();
    for (row_index, row) in rows
        .iter_mut()
        .enumerate()
        .take(group_end)
        .skip(group_start)
    {
        let remaining_rows = (group_end - row_index).min(MAX_TABLE_SPAN);
        for cell in row {
            if cell.rowspan == 0 {
                cell.rowspan = remaining_rows;
            }
        }
    }
}

fn as_element(node: &DomNode) -> Option<&Element> {
    match node {
        DomNode::Element(el) => Some(el),
        DomNode::Text(_) | DomNode::LocatedText { .. } => None,
    }
}

fn parse_cell_halign(ce: &Element) -> Option<HAlign> {
    ce.attrs
        .get("align")
        .and_then(|a| match a.to_ascii_lowercase().as_str() {
            "center" => Some(HAlign::Center),
            "right" => Some(HAlign::Right),
            "left" => Some(HAlign::Left),
            _ => None,
        })
}

fn parse_cell_valign(ce: &Element) -> Option<VAlign> {
    match ce
        .attrs
        .get("valign")
        .map(|v| v.to_ascii_lowercase())
        .as_deref()
    {
        Some("top") => Some(VAlign::Top),
        Some("bottom") => Some(VAlign::Bottom),
        Some("middle") | Some("center") => Some(VAlign::Middle),
        _ => None,
    }
}

/// CSS-like 1, 2 or 4 value padding (points), as `[top, right, bottom, left]`.
fn parse_cell_padding(ce: &Element) -> Option<[f32; 4]> {
    ce.attrs.get("padding").and_then(|s| {
        let v: Vec<f32> = s
            .split_whitespace()
            .filter_map(|x| x.trim_end_matches("pt").parse().ok())
            .collect();
        match v.as_slice() {
            [a] => Some([*a; 4]),
            [v, h] => Some([*v, *h, *v, *h]),
            [t, r, b, l] => Some([*t, *r, *b, *l]),
            _ => None,
        }
    })
}

/// A `colspan`/`rowspan` attribute, clamped to `[1, MAX_TABLE_SPAN]`.
/// Preserve zero for `rowspan`, where it means the end of the current row group.
fn parse_span_attr(ce: &Element, key: &str) -> usize {
    let span = ce
        .attrs
        .get(key)
        .and_then(|v| v.trim().parse::<usize>().ok());
    if key == "rowspan" && span == Some(0) {
        0
    } else {
        span.unwrap_or(1).clamp(1, MAX_TABLE_SPAN)
    }
}

/// A cell holds either a nested table or rich-text paragraphs.
fn parse_cell_content(
    ce: &Element,
    source_path: &[SourceBranch],
) -> (Vec<Vec<RichSpan>>, Option<FlatTable>) {
    let nested_el = ce
        .children
        .iter()
        .filter_map(as_element)
        .enumerate()
        .find(|(_, el)| el.tag == "table");
    if let Some((index, table)) = nested_el {
        let mut path = source_path.to_vec();
        path.push(SourceBranch {
            index,
            siblings: source_siblings(&ce.children),
        });
        (Vec::new(), Some(parse_table_at(table, &path)))
    } else {
        (extract_rich_paragraphs_with_source(&ce.children), None)
    }
}

fn parse_raw_cell(ce: &Element, source_path: Vec<SourceBranch>) -> RawCell {
    let header = ce.tag == "th";
    let row_header = header
        && ce
            .attrs
            .get("scope")
            .is_some_and(|scope| matches!(scope.to_ascii_lowercase().as_str(), "row" | "rowgroup"));
    let align = parse_cell_halign(ce);
    let colspan = parse_span_attr(ce, "colspan");
    let rowspan = parse_span_attr(ce, "rowspan");
    let mut fill = ce
        .attrs
        .get("bg")
        .or_else(|| ce.attrs.get("background"))
        .cloned();
    let mut text_color = ce.attrs.get("color").cloned();
    let mut border_color = ce.attrs.get("border-color").cloned();
    let border_top = ce.attrs.get("border-top-color").cloned();
    let border_right = ce.attrs.get("border-right-color").cloned();
    let border_bottom = ce.attrs.get("border-bottom-color").cloned();
    let border_left = ce.attrs.get("border-left-color").cloned();
    let valign = parse_cell_valign(ce);
    let padding = parse_cell_padding(ce);
    if let Some(style) = ce.attrs.get("style") {
        for decl in parse_declarations(style) {
            match decl.name.to_ascii_lowercase().as_str() {
                "background" | "background-color" | "bg" => {
                    fill = Some(decl.value);
                }
                "color" => text_color = Some(decl.value),
                "border-color" => border_color = Some(decl.value),
                _ => {}
            }
        }
    }
    let (paragraphs, nested) = parse_cell_content(ce, &source_path);
    let spans = paragraphs.iter().flatten().cloned().collect();
    let overlays = parse_cell_overlays(ce);
    RawCell {
        source_path,
        spans,
        header,
        row_header,
        align,
        colspan,
        rowspan,
        fill,
        text_color,
        border_color,
        border_top,
        border_right,
        border_bottom,
        border_left,
        padding,
        valign,
        paragraphs,
        overlays,
        nested,
        covered_h: false,
        covered_v: false,
    }
}
