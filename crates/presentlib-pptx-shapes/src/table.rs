//! Native OOXML `<a:tbl>` table emitter.

use std::collections::HashMap;

use presentlib_ir::theme::TablePalette;
use presentlib_ir::units::pt_to_emu;
use presentlib_ir::{
    Color, HAlign, Node, NodeKind, ShapeKind, TableBorder, TableCell, TableCellOverlay, Theme,
};
use presentlib_layout::table_overlays::{data_bar_frames, overlay_color, sparkline_points};
use presentlib_layout::{
    LayoutNode, Rect, TableCaption, fit_table_row_heights, resolve_table_cell_frames,
    table_cell_font_size,
};
use presentlib_style::Background;
use presentlib_xml::El;

use crate::text_body::{RunStyle, build_rich_run_xml, end_paragraph_properties};
use presentlib_pptx_core::SlideEmitter;
use presentlib_pptx_core::drawingml::graphic_frame_with_placeholder;
use presentlib_pptx_core::parts::SlideRel;

const TABLE_URI: &str = "http://schemas.openxmlformats.org/drawingml/2006/table";
/// Smallest table frame size (pt).
const MIN_TABLE_WIDTH_PT: f32 = 40.0;
const MIN_TABLE_HEIGHT_PT: f32 = 20.0;
/// Cell border width in EMU (0.5pt).
const CELL_BORDER_EMU: i64 = 6350;
/// Cell margins in EMU.
const CELL_MARGIN_X_EMU: i64 = 76_200;
const CELL_MARGIN_Y_EMU: i64 = 38_100;

/// A table node's content and presentation.
pub struct TableParams<'a> {
    pub rows: &'a [Vec<TableCell>],
    pub col_widths: &'a [f32],
    pub borders: TableBorder,
    pub header_fill: Option<&'a str>,
    pub zebra: bool,
    pub caption: Option<&'a [Vec<presentlib_ir::RichSpan>]>,
    pub footer_row_count: usize,
}

fn solid_fill(color: Color) -> El {
    let (tag, val) = color.ooxml_element();
    El::new("a:solidFill").child(El::new(tag).attr("val", val))
}

/// Column widths in EMU, proportional to `weights` (equal when the count does not match).
fn column_widths_emu(col_widths: &[f32], cols: usize, total_emu: i64) -> Vec<i64> {
    let fractions = presentlib_ir::table_column_fractions(col_widths, cols);
    let mut out: Vec<i64> = fractions
        .iter()
        .map(|w| ((total_emu as f64) * (*w as f64)).round() as i64)
        .collect();
    let correction = total_emu - out.iter().sum::<i64>();
    if let Some(last) = out.last_mut() {
        *last += correction;
    }
    out
}

fn border_line(tag: &'static str, color: Color) -> El {
    El::new(tag)
        .attr("w", CELL_BORDER_EMU)
        .child(solid_fill(color))
}

fn cell_borders(
    borders: TableBorder,
    color: Color,
    cell: Option<&TableCell>,
    theme: &Theme,
) -> Vec<El> {
    let line = |side: &'static str, value: Option<&str>| {
        value
            .and_then(|v| theme.resolve_color(v))
            .map(|c| border_line(side, c))
    };
    let mut out = Vec::new();
    for (name, value, enabled) in [
        (
            "a:lnL",
            cell.and_then(|c| c.border_left.as_deref()),
            borders == TableBorder::All,
        ),
        (
            "a:lnR",
            cell.and_then(|c| c.border_right.as_deref()),
            borders == TableBorder::All,
        ),
        (
            "a:lnT",
            cell.and_then(|c| c.border_top.as_deref()),
            borders == TableBorder::All,
        ),
        (
            "a:lnB",
            cell.and_then(|c| c.border_bottom.as_deref()),
            borders != TableBorder::None,
        ),
    ] {
        if let Some(e) = line(name, value) {
            out.push(e);
        } else if enabled {
            out.push(border_line(name, color));
        } else {
            // An omitted edge inherits the PowerPoint table style's border.
            out.push(El::new(name).child(El::new("a:noFill")));
        }
    }
    out
}

/// Whether a cell is styled as a header cell.
#[derive(Clone, Copy, PartialEq, Eq)]
enum CellRole {
    Header,
    Body,
}

/// Whether a cell shows its text (merged-away cells do not).
#[derive(Clone, Copy, PartialEq, Eq)]
enum SpanVisibility {
    Visible,
    Hidden,
}

/// One cell together with the facts derived from it that several emitters need.
struct CellView<'a> {
    cell: Option<&'a TableCell>,
    role: CellRole,
    spans: SpanVisibility,
    /// `algn` attribute value of the cell's paragraphs.
    align: HAlign,
}

impl<'a> CellView<'a> {
    fn of(cell: Option<&'a TableCell>, rtl: bool) -> Self {
        let merged = cell.is_some_and(|c| c.merged_h || c.merged_v);
        let role = if cell.is_some_and(|c| c.header) {
            CellRole::Header
        } else {
            CellRole::Body
        };
        let align = match cell.and_then(|c| c.align) {
            Some(HAlign::Center) => HAlign::Center,
            Some(HAlign::Right) => HAlign::Right,
            None if rtl => HAlign::Right,
            _ => HAlign::Left,
        };
        Self {
            cell,
            role,
            spans: if merged {
                SpanVisibility::Hidden
            } else {
                SpanVisibility::Visible
            },
            align,
        }
    }
}

/// Everything needed to render the cells of one table.
struct TableRenderCtx<'a> {
    ln: &'a LayoutNode,
    theme: &'a Theme,
    borders: TableBorder,
    zebra: bool,
    palette: TablePalette,
    slide_targets: &'a HashMap<String, usize>,
    custom_show_targets: &'a HashMap<String, usize>,
}

impl TableRenderCtx<'_> {
    fn cell_fill(&self, cell: Option<&TableCell>, role: CellRole, row_idx: usize) -> El {
        let explicit = cell
            .and_then(|c| c.fill.as_deref())
            .and_then(|t| self.theme.resolve_color(t));
        if let Some(color) = explicit {
            solid_fill(color)
        } else if role == CellRole::Header && cell.is_none_or(|cell| !cell.row_header) {
            solid_fill(self.palette.header_fill)
        } else if self.zebra && row_idx % 2 == 1 {
            solid_fill(self.palette.zebra_fill)
        } else {
            El::new("a:noFill")
        }
    }

    /// Text style of a cell's runs: the table's size, face and colour, bold in headers.
    fn run_style(&self, cell: Option<&TableCell>, role: CellRole, align: HAlign) -> RunStyle<'_> {
        let default_color = cell
            .and_then(|c| c.text_color.as_deref())
            .and_then(|t| self.theme.resolve_color(t))
            .unwrap_or(self.ln.style.color);
        RunStyle {
            font_size_pt: self.ln.style.font_size,
            bold: role == CellRole::Header,
            italic: self.ln.style.italic,
            color: default_color,
            opacity: self.ln.style.opacity,
            font_family: &self.ln.style.font_family,
            font_theme: self.ln.style.font_theme,
            math_in_title: false,
            letter_spacing_pt: self.ln.style.letter_spacing,
            text_transform: self.ln.style.text_transform,
            text_decoration: self.ln.style.text_decoration,
            align,
            slide: None,
            slide_targets: Some(self.slide_targets),
            custom_show_targets: Some(self.custom_show_targets),
            inherited: None,
            authored: presentlib_style::AuthoredText::default(),
        }
    }

    fn cell_runs(
        &self,
        cell: &TableCell,
        role: CellRole,
        align: HAlign,
        rels: &mut Vec<SlideRel>,
    ) -> String {
        let run_style = self.run_style(Some(cell), role, align);
        cell.spans
            .iter()
            .map(|sp| {
                if sp.lang.is_none()
                    && let Some(lang) = &self.ln.style.lang
                {
                    let mut span = sp.clone();
                    span.lang = Some(lang.clone());
                    build_rich_run_xml(&span, &run_style, self.theme, rels)
                } else {
                    build_rich_run_xml(sp, &run_style, self.theme, rels)
                }
            })
            .collect()
    }

    fn cell_paragraphs(cell: Option<&TableCell>) -> Vec<Vec<presentlib_ir::RichSpan>> {
        cell.map(|c| {
            if !c.paragraphs.is_empty() {
                c.paragraphs.clone()
            } else {
                vec![c.spans.clone()]
            }
        })
        .unwrap_or_else(|| vec![Vec::new()])
    }

    fn cell_tx_body(&self, view: &CellView<'_>, rels: &mut Vec<SlideRel>) -> El {
        let paras = Self::cell_paragraphs(view.cell);
        // Every paragraph mark gets the cell's text size, so an empty cell (for example one
        // that holds a sparkline) is no taller than a cell with text.
        let run_style = self.run_style(view.cell, view.role, view.align);
        let rtl = self.ln.style.dir == presentlib_ir::TextDir::Rtl;
        El::new("a:txBody")
            .child(El::new("a:bodyPr"))
            .child(El::new("a:lstStyle"))
            .children(paras.iter().map(|para| {
                let end_style = RunStyle {
                    font_size_pt: table_cell_font_size(
                        std::slice::from_ref(para),
                        run_style.font_size_pt,
                    ),
                    ..run_style
                };
                let end_mark = end_paragraph_properties(&end_style, self.ln.style.lang.as_deref());
                let runs = match view.cell {
                    Some(c) if view.spans == SpanVisibility::Visible => self.cell_runs(
                        &TableCell {
                            spans: para.clone(),
                            ..c.clone()
                        },
                        view.role,
                        view.align,
                        rels,
                    ),
                    _ => String::new(),
                };
                El::new("a:p")
                    .child(
                        El::new("a:pPr")
                            .attr("algn", crate::text_body::drawingml_alignment(view.align))
                            .attr_opt("rtl", rtl.then_some(1))
                            .child(crate::text_body::mixed_line_spacing(
                                &self.ln.style,
                                para,
                                end_style.font_size_pt,
                            )),
                    )
                    .raw(runs)
                    .child(end_mark)
            }))
    }

    fn cell_properties(&self, view: &CellView<'_>, border_color: Color, row_idx: usize) -> El {
        let cell = view.cell;
        let pad = cell.and_then(|c| c.padding).unwrap_or([
            CELL_MARGIN_Y_EMU as f32 / presentlib_ir::units::EMU_PER_PT,
            CELL_MARGIN_X_EMU as f32 / presentlib_ir::units::EMU_PER_PT,
            CELL_MARGIN_Y_EMU as f32 / presentlib_ir::units::EMU_PER_PT,
            CELL_MARGIN_X_EMU as f32 / presentlib_ir::units::EMU_PER_PT,
        ]);
        let anchor = match cell.and_then(|c| c.valign) {
            Some(presentlib_ir::VAlign::Top) => "t",
            Some(presentlib_ir::VAlign::Bottom) => "b",
            _ => "ctr",
        };
        let lines = cell_borders(self.borders, border_color, cell, self.theme);
        El::new("a:tcPr")
            .attr("marL", pt_to_emu(pad[3]))
            .attr("marR", pt_to_emu(pad[1]))
            .attr("marT", pt_to_emu(pad[0]))
            .attr("marB", pt_to_emu(pad[2]))
            .attr("anchor", anchor)
            .children(lines)
            .child(self.cell_fill(cell, view.role, row_idx))
    }

    fn cell(&self, cell: Option<&TableCell>, row_idx: usize, rels: &mut Vec<SlideRel>) -> El {
        let view = CellView::of(cell, self.ln.style.dir == presentlib_ir::TextDir::Rtl);
        let merged_h = cell.is_some_and(|c| c.merged_h);
        let merged_v = cell.is_some_and(|c| c.merged_v);
        let spans_visible = view.spans == SpanVisibility::Visible;
        let colspan = cell.map(|c| c.colspan.max(1)).unwrap_or(1);
        let rowspan = cell.map(|c| c.rowspan.max(1)).unwrap_or(1);
        let border_color = cell
            .and_then(|c| c.border_color.as_deref())
            .and_then(|t| self.theme.resolve_color(t))
            .unwrap_or(self.palette.border);

        let tx_body = self.cell_tx_body(&view, rels);
        let tc_pr = self.cell_properties(&view, border_color, row_idx);

        El::new("a:tc")
            .attr_opt(
                "gridSpan",
                (colspan > 1 && spans_visible).then_some(colspan),
            )
            .attr_opt("rowSpan", (rowspan > 1 && spans_visible).then_some(rowspan))
            .attr_opt("hMerge", merged_h.then_some(1))
            .attr_opt("vMerge", merged_v.then_some(1))
            .child(tx_body)
            .child(tc_pr)
    }
}

/// Extent of the table's graphic frame in EMU, after the minimum-size rules.
struct TableFrame {
    cx: i64,
    cy: i64,
}

impl TableFrame {
    fn of(ln: &LayoutNode) -> Self {
        Self {
            cx: pt_to_emu(ln.rect.width.max(MIN_TABLE_WIDTH_PT)),
            cy: pt_to_emu(ln.rect.height.max(MIN_TABLE_HEIGHT_PT)),
        }
    }

    /// Table frames keep their own extent rules, so position them explicitly (pt).
    fn rect(&self, ln: &LayoutNode) -> Rect {
        Rect {
            x: ln.rect.x,
            y: ln.rect.y,
            width: self.cx as f32 / presentlib_ir::units::EMU_PER_PT,
            height: self.cy as f32 / presentlib_ir::units::EMU_PER_PT,
        }
    }
}

/// The `<a:tbl>` element: grid plus one `<a:tr>` per row.
fn build_table(
    em: &mut SlideEmitter<'_>,
    ctx: &TableRenderCtx<'_>,
    params: &TableParams<'_>,
    frame: &TableFrame,
) -> El {
    let rows = params.rows;
    let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
    let heights = fit_table_row_heights(
        rows.len(),
        frame.cy as f32 / presentlib_ir::units::EMU_PER_PT,
        &ctx.ln.table_row_heights_pt,
    );
    let row_heights = column_widths_emu(&heights, rows.len(), frame.cy);
    let grid = El::new("a:tblGrid").children(
        column_widths_emu(params.col_widths, cols, frame.cx)
            .into_iter()
            .map(|w| El::new("a:gridCol").attr("w", w)),
    );
    let mut tbl = El::new("a:tbl")
        .child(
            El::new("a:tblPr")
                .attr_opt(
                    "rtl",
                    (ctx.ln.style.dir == presentlib_ir::TextDir::Rtl).then_some(1),
                )
                .attr("firstRow", 1)
                .attr_opt("lastRow", (params.footer_row_count > 0).then_some(1))
                .attr("bandRow", 0),
        )
        .child(grid);
    for (row_idx, row) in rows.iter().enumerate() {
        let cells: Vec<El> = (0..cols)
            .map(|c_idx| ctx.cell(row.get(c_idx), row_idx, &mut em.rels))
            .collect();
        tbl = tbl.child(
            El::new("a:tr")
                .attr("h", row_heights[row_idx])
                .children(cells),
        );
    }
    tbl
}

/// Emits the overlays of every cell, positioned inside the table frame.
fn emit_table_overlays(
    em: &mut SlideEmitter<'_>,
    ln: &LayoutNode,
    params: &TableParams<'_>,
    frame_rect: Rect,
) {
    let cell_frames = resolve_table_cell_frames(ln, params.rows, params.col_widths, frame_rect);
    for (row, frames) in params.rows.iter().zip(cell_frames) {
        for (cell, frame) in row.iter().zip(frames) {
            if let Some(rect) = frame {
                emit_cell_overlays(em, ln, cell, rect);
            }
        }
    }
}

pub fn emit_table(em: &mut SlideEmitter<'_>, ln: &LayoutNode, params: &TableParams<'_>) {
    if params.rows.is_empty() {
        return;
    }
    let id = em.alloc_id();
    let caption = params.caption.filter(|paragraphs| !paragraphs.is_empty());
    let caption_geometry = TableCaption::new(ln.rect, ln.style.caption_side);
    let captioned_table;
    let table_ln = if caption.is_some() {
        captioned_table = LayoutNode {
            rect: caption_geometry.grid_rect(),
            ..ln.clone()
        };
        &captioned_table
    } else {
        ln
    };
    let frame = TableFrame::of(table_ln);
    let ctx = TableRenderCtx {
        ln: table_ln,
        theme: em.theme,
        borders: params.borders,
        zebra: params.zebra,
        palette: TablePalette::resolve(em.theme, params.header_fill),
        slide_targets: em.slide_targets,
        custom_show_targets: em.custom_show_targets,
    };
    let tbl = build_table(em, &ctx, params, &frame);

    let locks = El::new("a:graphicFrameLocks").attr("noGrp", 1);
    let graphic_data = El::new("a:graphicData").attr("uri", TABLE_URI).child(tbl);
    let frame_rect = frame.rect(table_ln);
    em.out.push_str(&graphic_frame_with_placeholder(
        El::new("p:cNvPr").attr("id", id).attr("name", "table"),
        frame_rect,
        Some(locks),
        graphic_data,
        ln.placeholder_match.as_ref(),
    ));
    // Overlays and the caption are separate shapes; they animate with the table.
    let first_companion = em.next_id;
    emit_table_overlays(em, table_ln, params, frame_rect);
    if let Some(cap_paras) = caption {
        let mut cap_ln = ln.clone();
        cap_ln.placeholder_match = None;
        cap_ln.rect = caption_geometry.rect(frame_rect);
        cap_ln.style.font_size = (ln.style.font_size * 0.85).max(10.0);
        cap_ln.style.background = None;
        cap_ln.style.border_width = 0.0;
        let cap_id = em.alloc_id();
        crate::shapes::emit_text_shape(em, cap_id, &cap_ln, cap_paras, true);
    }
    if em.next_id > first_companion {
        em.companion_ids
            .insert(id, (first_companion..em.next_id).collect());
    }
}

/// A solid, borderless overlay shape filling `rect`.
fn emit_overlay_shape(
    em: &mut SlideEmitter<'_>,
    parent: &LayoutNode,
    rect: Rect,
    shape: ShapeKind,
    color: Color,
) {
    let mut ln = parent.clone();
    ln.placeholder_match = None;
    ln.rect = rect;
    ln.node = Node::new("table-overlay", NodeKind::Shape { shape, label: None });
    ln.children.clear();
    ln.style.background = Some(Background::Solid(color));
    ln.style.border_color = Some(color);
    ln.style.border_width = 0.0;
    ln.style.rotate_deg = 0.0;
    let id = em.alloc_id();
    crate::shapes::emit_geom_shape(em, id, &ln, shape, None);
}

fn emit_shape_overlay(
    em: &mut SlideEmitter<'_>,
    parent: &LayoutNode,
    rect: Rect,
    shape: ShapeKind,
    color: Color,
) {
    let inset = 0.2;
    let shape_rect = Rect {
        x: rect.x + rect.width * inset,
        y: rect.y + rect.height * inset,
        width: rect.width * (1.0 - 2.0 * inset),
        height: rect.height * (1.0 - 2.0 * inset),
    };
    emit_overlay_shape(em, parent, shape_rect, shape, color);
}

fn emit_cell_overlays(
    em: &mut SlideEmitter<'_>,
    parent: &LayoutNode,
    cell: &TableCell,
    rect: Rect,
) {
    let theme = em.theme;
    for overlay in &cell.overlays {
        match overlay {
            TableCellOverlay::Visual { node } => emit_cell_visual(em, parent, node, rect),
            TableCellOverlay::DataBar {
                value,
                min,
                max,
                color,
                track,
            } => {
                let frames = data_bar_frames(rect, *value, *min, *max);
                if let Some(track) = track.as_deref().and_then(|c| theme.resolve_color(c)) {
                    emit_overlay_shape(em, parent, frames.track, ShapeKind::Rect, track);
                }
                let fill = overlay_color(theme, color.as_deref());
                emit_overlay_shape(em, parent, frames.fill, ShapeKind::Rect, fill);
            }
            TableCellOverlay::Sparkline {
                values,
                color,
                width,
            } => {
                let stroke = overlay_color(theme, color.as_deref());
                emit_sparkline(em, parent, rect, values, stroke, *width);
            }
            TableCellOverlay::Shape { shape, color } => {
                let color = overlay_color(theme, color.as_deref());
                emit_shape_overlay(em, parent, rect, *shape, color);
            }
        }
    }
}

fn emit_cell_visual(em: &mut SlideEmitter<'_>, parent: &LayoutNode, node: &Node, rect: Rect) {
    let mut child = parent.clone();
    child.placeholder_match = None;
    child.rect = Rect {
        x: rect.x + rect.width * 0.1,
        y: rect.y + rect.height * 0.1,
        width: rect.width * 0.8,
        height: rect.height * 0.8,
    };
    child.node = node.clone();
    child.children.clear();
    let visual_fill = node
        .attrs
        .get("bg")
        .map(String::as_str)
        .or_else(|| node.attrs.get("background").map(String::as_str))
        .or_else(|| {
            matches!(&node.kind, NodeKind::Shape { .. })
                .then(|| node.attrs.get("color").map(String::as_str))
                .flatten()
        })
        .and_then(|s| em.theme.resolve_color(s));
    child.style.background = visual_fill.map(Background::Solid);
    if let Some(c) = node
        .attrs
        .get("color")
        .and_then(|s| em.theme.resolve_color(s))
    {
        child.style.color = c;
        child.style.border_color = Some(c);
    }
    crate::emit_node(em, &child);
}

fn emit_sparkline(
    em: &mut SlideEmitter<'_>,
    parent: &LayoutNode,
    rect: Rect,
    values: &[f32],
    color: Color,
    width: f32,
) {
    let Some(mut points) = sparkline_points(rect, values) else {
        return;
    };
    let Some(mut previous) = points.next() else {
        return;
    };
    let mut line = parent.clone();
    line.placeholder_match = None;
    line.node = Node::new("table-sparkline", NodeKind::Spacer);
    line.children.clear();
    line.style.border_color = Some(color);
    line.style.border_width = width.max(0.5);
    let spec = crate::shapes::ConnectorSpec {
        routing: presentlib_ir::ConnectorRouting::Straight,
        arrow: presentlib_ir::ArrowHead::None,
        dashed: false,
        label: None,
        start: None,
        end: None,
    };
    for point in points {
        let ((x1, y1), (x2, y2)) = (previous, point);
        line.connector_points = Some((x1, y1, x2, y2));
        let id = em.alloc_id();
        crate::shapes::emit_connector_shape(em, id, &line, &spec);
        previous = point;
    }
}
