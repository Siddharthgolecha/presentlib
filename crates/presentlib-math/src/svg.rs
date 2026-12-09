//! Pure-Rust vector SVG renderer and intrinsic box measurement for `MathNode`.

use crate::parser::MathNode;
use crate::xml_escape;

#[derive(Debug, Clone, Copy)]
pub struct MathBox {
    pub width: f32,
    /// Height above the mathematical baseline.
    pub ascent: f32,
    /// Depth below the mathematical baseline.
    pub descent: f32,
}

impl MathBox {
    pub fn height(self) -> f32 {
        self.ascent + self.descent
    }
}

/// Measure a `MathNode` at `font_size_pt`.
pub fn measure_node(node: &MathNode, fs: f32) -> MathBox {
    match node {
        MathNode::Row(items) => {
            let mut w = 0.0f32;
            let mut asc = fs * 0.75;
            let mut desc = fs * 0.25;
            for item in items {
                let b = measure_node(item, fs);
                w += b.width;
                asc = asc.max(b.ascent);
                desc = desc.max(b.descent);
            }
            MathBox {
                width: w,
                ascent: asc,
                descent: desc,
            }
        }
        MathNode::Ident(s) => MathBox {
            width: s.chars().count() as f32 * fs * 0.54 + 1.0,
            ascent: fs * 0.78,
            descent: fs * 0.25,
        },
        MathNode::Number(s) | MathNode::Text(s) => MathBox {
            width: s.chars().count() as f32 * fs * 0.52 + 1.0,
            ascent: fs * 0.78,
            descent: fs * 0.25,
        },
        MathNode::Operator(s) => {
            let pad = matches!(
                s.as_str(),
                "=" | "+"
                    | "−"
                    | "<"
                    | ">"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∧"
                    | "∨"
                    | "∈"
                    | "∉"
                    | "→"
                    | "⇒"
                    | "⟶"
                    | "↦"
            );
            let extra = if pad { fs * 0.5 } else { 0.5 };
            MathBox {
                width: s.chars().count() as f32 * fs * 0.56 + extra,
                ascent: fs * 0.78,
                descent: fs * 0.25,
            }
        }
        MathNode::Bold(inner) => measure_node(inner, fs),
        MathNode::Frac(num, den) => {
            let nb = measure_node(num, fs * 0.85);
            let db = measure_node(den, fs * 0.85);
            MathBox {
                width: nb.width.max(db.width) + 6.0,
                ascent: nb.height() + fs * 0.35,
                descent: db.height() + fs * 0.1,
            }
        }
        MathNode::Sqrt(rad) => {
            let rb = measure_node(rad, fs);
            MathBox {
                width: rb.width + fs * 0.75 + 3.0,
                ascent: rb.ascent + 3.5,
                descent: rb.descent,
            }
        }
        MathNode::Sup(base, sup) => {
            let bb = measure_node(base, fs);
            let sb = measure_node(sup, fs * 0.7);
            MathBox {
                width: bb.width + sb.width + 1.0,
                ascent: bb.ascent.max(fs * 0.45 + sb.ascent),
                descent: bb.descent,
            }
        }
        MathNode::Sub(base, sub) => {
            let bb = measure_node(base, fs);
            let sb = measure_node(sub, fs * 0.7);
            MathBox {
                width: bb.width + sb.width + 1.0,
                ascent: bb.ascent,
                descent: bb.descent.max(fs * 0.25 + sb.descent),
            }
        }
        MathNode::SubSup { base, sub, sup } => {
            let bb = measure_node(base, fs);
            let sb = measure_node(sub, fs * 0.7);
            let sp = measure_node(sup, fs * 0.7);
            MathBox {
                width: bb.width + sb.width.max(sp.width) + 1.5,
                ascent: bb.ascent.max(fs * 0.45 + sp.ascent),
                descent: bb.descent.max(fs * 0.25 + sb.descent),
            }
        }
        MathNode::Nary { sub, sup, body, .. } => {
            let op_w = fs * 1.1;
            let sw = sub
                .as_deref()
                .map(|n| measure_node(n, fs * 0.65).width)
                .unwrap_or(0.0);
            let uw = sup
                .as_deref()
                .map(|n| measure_node(n, fs * 0.65).width)
                .unwrap_or(0.0);
            let core_w = op_w.max(sw).max(uw) + 4.0;
            let bb = body.as_deref().map(|n| measure_node(n, fs));
            let body_w = bb.map(|b| b.width + fs * 0.15).unwrap_or(0.0);
            let asc = (fs * 0.95 + if sup.is_some() { fs * 0.55 } else { 0.0 })
                .max(bb.map(|b| b.ascent).unwrap_or(0.0));
            let desc = (fs * 0.45 + if sub.is_some() { fs * 0.55 } else { 0.0 })
                .max(bb.map(|b| b.descent).unwrap_or(0.0));
            MathBox {
                width: core_w + body_w,
                ascent: asc,
                descent: desc,
            }
        }
        MathNode::GroupChr {
            pos_bottom,
            expr,
            label,
            ..
        } => {
            let eb = measure_node(expr, fs);
            let lb = label.as_deref().map(|l| measure_node(l, fs * 0.72));
            let w = eb.width.max(lb.map(|b| b.width).unwrap_or(0.0)) + 4.0;
            let extra = fs * 0.45 + lb.map(|b| b.height() + 2.0).unwrap_or(0.0);
            MathBox {
                width: w,
                ascent: eb.ascent + if *pos_bottom { 0.0 } else { extra },
                descent: eb.descent + if *pos_bottom { extra } else { 0.0 },
            }
        }
        MathNode::Delim { inner, .. } => {
            let ib = measure_node(inner, fs);
            MathBox {
                width: ib.width + fs * 0.9,
                ascent: ib.ascent + 2.0,
                descent: ib.descent + 2.0,
            }
        }
        MathNode::Cases(rows) => {
            let mut col1_w = 0.0f32;
            let mut col2_w = 0.0f32;
            let mut total_h = 0.0f32;
            for (idx, (expr, cond)) in rows.iter().enumerate() {
                let eb = measure_node(expr, fs);
                let cb = cond
                    .as_ref()
                    .map(|c| measure_node(c, fs))
                    .unwrap_or(MathBox {
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                    });
                col1_w = col1_w.max(eb.width);
                col2_w = col2_w.max(cb.width);
                total_h += eb.height().max(cb.height());
                if idx + 1 < rows.len() {
                    total_h += fs * 0.35;
                }
            }
            let brace_w = fs * 0.8;
            let gap = if col2_w > 0.0 { fs * 1.2 } else { 0.0 };
            let half = total_h * 0.5;
            MathBox {
                width: brace_w + col1_w + gap + col2_w + 4.0,
                ascent: half + fs * 0.25,
                descent: (half - fs * 0.25).max(fs * 0.25),
            }
        }
        MathNode::Aligned(rows) => {
            let mut max_w = 0.0f32;
            let mut total_h = 0.0f32;
            for (idx, row) in rows.iter().enumerate() {
                let rw: f32 = row.iter().map(|c| measure_node(c, fs).width).sum();
                let rh = row
                    .iter()
                    .map(|c| measure_node(c, fs).height())
                    .fold(fs, f32::max);
                max_w = max_w.max(rw);
                total_h += rh + if idx + 1 < rows.len() { fs * 0.35 } else { 0.0 };
            }
            let half = total_h * 0.5;
            MathBox {
                width: max_w + 4.0,
                ascent: half + fs * 0.25,
                descent: (half - fs * 0.25).max(fs * 0.25),
            }
        }
        MathNode::Matrix { rows, .. } => {
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            let mut col_w = vec![0.0f32; cols];
            let mut total_h = 0.0f32;
            for (r_idx, row) in rows.iter().enumerate() {
                let mut rh = fs;
                for (c_idx, cell) in row.iter().enumerate() {
                    let b = measure_node(cell, fs);
                    col_w[c_idx] = col_w[c_idx].max(b.width);
                    rh = rh.max(b.height());
                }
                total_h += rh
                    + if r_idx + 1 < rows.len() {
                        fs * 0.35
                    } else {
                        0.0
                    };
            }
            let total_w: f32 =
                col_w.iter().sum::<f32>() + (cols.saturating_sub(1) as f32) * fs * 0.9 + fs * 1.0;
            let half = total_h * 0.5;
            MathBox {
                width: total_w,
                ascent: half + fs * 0.25,
                descent: (half - fs * 0.25).max(fs * 0.25),
            }
        }
    }
}

/// Render a `MathNode` centered inside `(x, y, width, height)` into SVG elements.
#[allow(clippy::too_many_arguments)]
pub fn render_svg_box(
    node: &MathNode,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    fs: f32,
    color_css: &str,
    out: &mut String,
) {
    let b = measure_node(node, fs);
    let start_x = x + ((width - b.width) * 0.5).max(0.0);
    let baseline_y = y + ((height - b.height()) * 0.5).max(0.0) + b.ascent;
    emit_svg(node, start_x, baseline_y, fs, color_css, false, out);
}

fn emit_svg(
    node: &MathNode,
    x: f32,
    baseline_y: f32,
    fs: f32,
    clr: &str,
    bold: bool,
    out: &mut String,
) {
    let fw = if bold { "700" } else { "400" };
    let font = "Georgia, 'Cambria Math', serif";
    match node {
        MathNode::Row(items) => {
            let mut cx = x;
            for item in items {
                let b = measure_node(item, fs);
                emit_svg(item, cx, baseline_y, fs, clr, bold, out);
                cx += b.width;
            }
        }
        MathNode::Ident(s) => {
            out.push_str(&format!(
                "  <text x=\"{x:.2}\" y=\"{baseline_y:.2}\" font-family=\"{font}\" font-size=\"{fs:.2}\" font-weight=\"{fw}\" font-style=\"italic\" fill=\"{clr}\">{}</text>\n",
                xml_escape(s)
            ));
        }
        MathNode::Number(s) | MathNode::Text(s) => {
            out.push_str(&format!(
                "  <text x=\"{x:.2}\" y=\"{baseline_y:.2}\" font-family=\"{font}\" font-size=\"{fs:.2}\" font-weight=\"{fw}\" fill=\"{clr}\">{}</text>\n",
                xml_escape(s)
            ));
        }
        MathNode::Operator(s) => {
            let pad = matches!(
                s.as_str(),
                "=" | "+"
                    | "−"
                    | "<"
                    | ">"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∧"
                    | "∨"
                    | "∈"
                    | "∉"
                    | "→"
                    | "⇒"
                    | "⟶"
                    | "↦"
            );
            let ox = if pad { x + fs * 0.25 } else { x };
            out.push_str(&format!(
                "  <text x=\"{ox:.2}\" y=\"{baseline_y:.2}\" font-family=\"{font}\" font-size=\"{fs:.2}\" font-weight=\"{fw}\" fill=\"{clr}\">{}</text>\n",
                xml_escape(s)
            ));
        }
        MathNode::Bold(inner) => emit_svg(inner, x, baseline_y, fs, clr, true, out),
        MathNode::Frac(num, den) => {
            let b = measure_node(node, fs);
            let nb = measure_node(num, fs * 0.85);
            let db = measure_node(den, fs * 0.85);
            let bar_y = baseline_y - fs * 0.3;
            out.push_str(&format!(
                "  <line x1=\"{:.2}\" y1=\"{bar_y:.2}\" x2=\"{:.2}\" y2=\"{bar_y:.2}\" stroke=\"{clr}\" stroke-width=\"1\"/>\n",
                x + 2.0,
                x + b.width - 2.0
            ));
            let nx = x + (b.width - nb.width) * 0.5;
            let dx = x + (b.width - db.width) * 0.5;
            emit_svg(num, nx, bar_y - nb.descent - 2.0, fs * 0.85, clr, bold, out);
            emit_svg(den, dx, bar_y + db.ascent + 2.5, fs * 0.85, clr, bold, out);
        }
        MathNode::Sqrt(rad) => {
            let rb = measure_node(rad, fs);
            let top_y = baseline_y - rb.ascent - 2.0;
            let bot_y = baseline_y + rb.descent * 0.5;
            let rx = x + fs * 0.65;
            out.push_str(&format!(
                "  <polyline points=\"{:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2} {:.2},{:.2}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"1.1\"/>\n",
                x + 1.0,
                baseline_y - fs * 0.2,
                x + fs * 0.22,
                baseline_y - fs * 0.2,
                x + fs * 0.38,
                bot_y,
                rx,
                top_y,
                rx + rb.width + 2.0,
                top_y
            ));
            emit_svg(rad, rx + 1.5, baseline_y, fs, clr, bold, out);
        }
        MathNode::Sup(base, sup) => {
            let bb = measure_node(base, fs);
            emit_svg(base, x, baseline_y, fs, clr, bold, out);
            emit_svg(
                sup,
                x + bb.width + 0.5,
                baseline_y - fs * 0.42,
                fs * 0.7,
                clr,
                bold,
                out,
            );
        }
        MathNode::Sub(base, sub) => {
            let bb = measure_node(base, fs);
            emit_svg(base, x, baseline_y, fs, clr, bold, out);
            emit_svg(
                sub,
                x + bb.width + 0.5,
                baseline_y + fs * 0.25,
                fs * 0.7,
                clr,
                bold,
                out,
            );
        }
        MathNode::SubSup { base, sub, sup } => {
            let bb = measure_node(base, fs);
            emit_svg(base, x, baseline_y, fs, clr, bold, out);
            emit_svg(
                sup,
                x + bb.width + 0.5,
                baseline_y - fs * 0.42,
                fs * 0.7,
                clr,
                bold,
                out,
            );
            emit_svg(
                sub,
                x + bb.width + 0.5,
                baseline_y + fs * 0.25,
                fs * 0.7,
                clr,
                bold,
                out,
            );
        }
        MathNode::Nary { op, sub, sup, body } => {
            let op_w = fs * 1.1;
            let sw = sub
                .as_deref()
                .map(|n| measure_node(n, fs * 0.65).width)
                .unwrap_or(0.0);
            let uw = sup
                .as_deref()
                .map(|n| measure_node(n, fs * 0.65).width)
                .unwrap_or(0.0);
            let core_w = op_w.max(sw).max(uw) + 4.0;
            let cx = x + core_w * 0.5;
            out.push_str(&format!(
                "  <text x=\"{cx:.2}\" y=\"{:.2}\" text-anchor=\"middle\" font-family=\"{font}\" font-size=\"{:.2}\" fill=\"{clr}\">{}</text>\n",
                baseline_y + fs * 0.12,
                fs * 1.45,
                xml_escape(op)
            ));
            if let Some(u) = sup {
                let ub = measure_node(u, fs * 0.65);
                emit_svg(
                    u,
                    cx - ub.width * 0.5,
                    baseline_y - fs * 0.95,
                    fs * 0.65,
                    clr,
                    bold,
                    out,
                );
            }
            if let Some(l) = sub {
                let lb = measure_node(l, fs * 0.65);
                emit_svg(
                    l,
                    cx - lb.width * 0.5,
                    baseline_y + fs * 0.78,
                    fs * 0.65,
                    clr,
                    bold,
                    out,
                );
            }
            if let Some(bd) = body {
                emit_svg(bd, x + core_w + fs * 0.15, baseline_y, fs, clr, bold, out);
            }
        }
        MathNode::GroupChr {
            pos_bottom,
            expr,
            label,
            ..
        } => {
            let b = measure_node(node, fs);
            let eb = measure_node(expr, fs);
            let ex = x + (b.width - eb.width) * 0.5;
            emit_svg(expr, ex, baseline_y, fs, clr, bold, out);
            let brace_x1 = x + 2.0;
            let brace_x2 = x + b.width - 2.0;
            let brace_mx = (brace_x1 + brace_x2) * 0.5;
            if *pos_bottom {
                let by = baseline_y + eb.descent + 1.5;
                let tip_y = by + fs * 0.35;
                out.push_str(&format!(
                    "  <path d=\"M {brace_x1:.2} {by:.2} Q {brace_x1:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_mx:.2} {tip_y:.2} {brace_mx:.2} {:.2} Q {brace_mx:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_x2:.2} {tip_y:.2} {brace_x2:.2} {by:.2}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"0.9\"/>\n",
                    brace_x1 + 4.0,
                    brace_mx - 4.0,
                    tip_y + 2.5,
                    brace_mx + 4.0,
                    brace_x2 - 4.0
                ));
                if let Some(lbl) = label {
                    let lb = measure_node(lbl, fs * 0.72);
                    emit_svg(
                        lbl,
                        brace_mx - lb.width * 0.5,
                        tip_y + lb.ascent + 3.0,
                        fs * 0.72,
                        clr,
                        bold,
                        out,
                    );
                }
            } else {
                let by = baseline_y - eb.ascent - 1.5;
                let tip_y = by - fs * 0.35;
                out.push_str(&format!(
                    "  <path d=\"M {brace_x1:.2} {by:.2} Q {brace_x1:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_mx:.2} {tip_y:.2} {brace_mx:.2} {:.2} Q {brace_mx:.2} {tip_y:.2} {:.2} {tip_y:.2} L {:.2} {tip_y:.2} Q {brace_x2:.2} {tip_y:.2} {brace_x2:.2} {by:.2}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"0.9\"/>\n",
                    brace_x1 + 4.0,
                    brace_mx - 4.0,
                    tip_y - 2.5,
                    brace_mx + 4.0,
                    brace_x2 - 4.0
                ));
                if let Some(lbl) = label {
                    let lb = measure_node(lbl, fs * 0.72);
                    emit_svg(
                        lbl,
                        brace_mx - lb.width * 0.5,
                        tip_y - lb.descent - 3.0,
                        fs * 0.72,
                        clr,
                        bold,
                        out,
                    );
                }
            }
        }
        MathNode::Delim { left, right, inner } => {
            let ib = measure_node(inner, fs);
            let mut cx = x;
            if !left.is_empty() {
                out.push_str(&format!(
                    "  <text x=\"{cx:.2}\" y=\"{baseline_y:.2}\" font-family=\"{font}\" font-size=\"{:.2}\" fill=\"{clr}\">{}</text>\n",
                    fs * 1.15,
                    xml_escape(left)
                ));
                cx += fs * 0.45;
            }
            emit_svg(inner, cx, baseline_y, fs, clr, bold, out);
            cx += ib.width;
            if !right.is_empty() {
                out.push_str(&format!(
                    "  <text x=\"{cx:.2}\" y=\"{baseline_y:.2}\" font-family=\"{font}\" font-size=\"{:.2}\" fill=\"{clr}\">{}</text>\n",
                    fs * 1.15,
                    xml_escape(right)
                ));
            }
        }
        MathNode::Cases(rows) => {
            let mut col1_w = 0.0f32;
            let mut row_boxes = Vec::new();
            let mut total_h = 0.0f32;
            for (idx, (expr, cond)) in rows.iter().enumerate() {
                let eb = measure_node(expr, fs);
                let cb = cond
                    .as_ref()
                    .map(|c| measure_node(c, fs))
                    .unwrap_or(MathBox {
                        width: 0.0,
                        ascent: 0.0,
                        descent: 0.0,
                    });
                col1_w = col1_w.max(eb.width);
                let rh = eb.height().max(cb.height());
                total_h += rh + if idx + 1 < rows.len() { fs * 0.35 } else { 0.0 };
                row_boxes.push((expr, cond, eb, rh));
            }
            let top_y = baseline_y - fs * 0.25 - total_h * 0.5;
            let bot_y = top_y + total_h;
            let mid_y = (top_y + bot_y) * 0.5;
            let bx = x + fs * 0.5;
            out.push_str(&format!(
                "  <path d=\"M {bx:.2} {top_y:.2} Q {:.2} {top_y:.2} {:.2} {:.2} L {:.2} {:.2} Q {:.2} {mid_y:.2} {:.2} {mid_y:.2} Q {:.2} {mid_y:.2} {:.2} {:.2} L {:.2} {:.2} Q {:.2} {bot_y:.2} {bx:.2} {bot_y:.2}\" fill=\"none\" stroke=\"{clr}\" stroke-width=\"1.2\"/>\n",
                bx - 4.0, bx - 4.0, top_y + 6.0,
                bx - 4.0, mid_y - 5.0,
                bx - 4.0, bx - 8.5,
                bx - 4.0, bx - 4.0, mid_y + 5.0,
                bx - 4.0, bot_y - 6.0,
                bx - 4.0
            ));

            let mut cur_y = top_y;
            let c1_x = x + fs * 0.8;
            let c2_x = c1_x + col1_w + fs * 1.2;
            for (expr, cond, eb, rh) in row_boxes {
                let row_base = cur_y + eb.ascent;
                emit_svg(expr, c1_x, row_base, fs, clr, bold, out);
                if let Some(c) = cond {
                    emit_svg(c, c2_x, row_base, fs, clr, bold, out);
                }
                cur_y += rh + fs * 0.35;
            }
        }
        MathNode::Aligned(rows) => {
            let mut row_h = Vec::new();
            let mut total_h = 0.0f32;
            for (idx, row) in rows.iter().enumerate() {
                let rh = row
                    .iter()
                    .map(|c| measure_node(c, fs).height())
                    .fold(fs, f32::max);
                let asc = row
                    .iter()
                    .map(|c| measure_node(c, fs).ascent)
                    .fold(fs * 0.75, f32::max);
                row_h.push((rh, asc));
                total_h += rh + if idx + 1 < rows.len() { fs * 0.35 } else { 0.0 };
            }
            let mut cur_y = baseline_y - fs * 0.25 - total_h * 0.5;
            for (row, (rh, asc)) in rows.iter().zip(row_h) {
                let mut cx = x + 2.0;
                for cell in row {
                    let cb = measure_node(cell, fs);
                    emit_svg(cell, cx, cur_y + asc, fs, clr, bold, out);
                    cx += cb.width;
                }
                cur_y += rh + fs * 0.35;
            }
        }
        MathNode::Matrix { left, right, rows } => {
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(1);
            let mut col_w = vec![0.0f32; cols];
            let mut row_h = Vec::new();
            let mut total_h = 0.0f32;
            for (r_idx, row) in rows.iter().enumerate() {
                let mut rh = fs;
                for (c_idx, cell) in row.iter().enumerate() {
                    let b = measure_node(cell, fs);
                    col_w[c_idx] = col_w[c_idx].max(b.width);
                    rh = rh.max(b.height());
                }
                row_h.push(rh);
                total_h += rh
                    + if r_idx + 1 < rows.len() {
                        fs * 0.35
                    } else {
                        0.0
                    };
            }
            let top_y = baseline_y - fs * 0.25 - total_h * 0.5;
            let bot_y = top_y + total_h;
            let inner_w: f32 =
                col_w.iter().sum::<f32>() + (cols.saturating_sub(1) as f32) * fs * 0.9;
            if !left.is_empty() {
                out.push_str(&format!(
                    "  <line x1=\"{:.2}\" y1=\"{top_y:.2}\" x2=\"{:.2}\" y2=\"{bot_y:.2}\" stroke=\"{clr}\" stroke-width=\"1.2\"/>\n",
                    x + 3.0, x + 3.0
                ));
            }
            let mut cur_y = top_y;
            for (row, rh) in rows.iter().zip(row_h) {
                let mut cx = x + fs * 0.5;
                for (c_idx, cell) in row.iter().enumerate() {
                    let cb = measure_node(cell, fs);
                    let cell_x = cx + (col_w[c_idx] - cb.width) * 0.5;
                    emit_svg(cell, cell_x, cur_y + cb.ascent, fs, clr, bold, out);
                    cx += col_w[c_idx] + fs * 0.9;
                }
                cur_y += rh + fs * 0.35;
            }
            if !right.is_empty() {
                let rx = x + fs * 0.5 + inner_w + 4.0;
                out.push_str(&format!(
                    "  <line x1=\"{rx:.2}\" y1=\"{top_y:.2}\" x2=\"{rx:.2}\" y2=\"{bot_y:.2}\" stroke=\"{clr}\" stroke-width=\"1.2\"/>\n"
                ));
            }
        }
    }
}

/// Convert a `MathNode` into a readable Unicode inline string (for measurement / plain text).
pub fn to_unicode_inline(node: &MathNode) -> String {
    match node {
        MathNode::Row(items) => items.iter().map(to_unicode_inline).collect(),
        MathNode::Ident(s) | MathNode::Number(s) | MathNode::Text(s) => s.clone(),
        MathNode::Operator(s) => {
            let pad = matches!(
                s.as_str(),
                "=" | "+"
                    | "−"
                    | "<"
                    | ">"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∧"
                    | "∨"
                    | "∈"
                    | "∉"
                    | "→"
                    | "⇒"
                    | "⟶"
                    | "↦"
            );
            if pad { format!(" {s} ") } else { s.clone() }
        }
        MathNode::Bold(inner) => to_unicode_inline(inner),
        MathNode::Frac(n, d) => format!("({})/({})", to_unicode_inline(n), to_unicode_inline(d)),
        MathNode::Sqrt(r) => format!("√({})", to_unicode_inline(r)),
        MathNode::Sup(b, s) => format!("{}^{}", to_unicode_inline(b), to_unicode_inline(s)),
        MathNode::Sub(b, s) => format!("{}_{}", to_unicode_inline(b), to_unicode_inline(s)),
        MathNode::SubSup { base, sub, sup } => format!(
            "{}_{}^{}",
            to_unicode_inline(base),
            to_unicode_inline(sub),
            to_unicode_inline(sup)
        ),
        MathNode::Nary { op, sub, sup, body } => {
            let mut out = op.clone();
            if let Some(sb) = sub {
                out.push('_');
                out.push_str(&to_unicode_inline(sb));
            }
            if let Some(sp) = sup {
                out.push('^');
                out.push_str(&to_unicode_inline(sp));
            }
            if let Some(bd) = body {
                out.push(' ');
                out.push_str(&to_unicode_inline(bd));
            }
            out
        }
        MathNode::GroupChr { expr, label, .. } => match label {
            Some(l) => format!("{} [{}]", to_unicode_inline(expr), to_unicode_inline(l)),
            None => to_unicode_inline(expr),
        },
        MathNode::Delim { left, right, inner } => {
            format!("{left}{}{right}", to_unicode_inline(inner))
        }
        MathNode::Cases(rows) => rows
            .iter()
            .map(|(e, c)| match c {
                Some(cond) => format!("{} ({})", to_unicode_inline(e), to_unicode_inline(cond)),
                None => to_unicode_inline(e),
            })
            .collect::<Vec<_>>()
            .join("; "),
        MathNode::Aligned(rows) => rows
            .iter()
            .map(|r| r.iter().map(to_unicode_inline).collect::<String>())
            .collect::<Vec<_>>()
            .join("; "),
        MathNode::Matrix { left, right, rows } => {
            let body = rows
                .iter()
                .map(|r| {
                    r.iter()
                        .map(to_unicode_inline)
                        .collect::<Vec<_>>()
                        .join(", ")
                })
                .collect::<Vec<_>>()
                .join("; ");
            format!("{left}{body}{right}")
        }
    }
}

/// Convert a `MathNode` into SVG `<tspan>` markup with real superscript/subscript shifts.
pub fn to_inline_svg_tspans(node: &MathNode, fs: f32) -> String {
    let mut out = String::new();
    emit_inline_tspans(node, fs, 0, &mut out);
    out
}

fn emit_inline_tspans(node: &MathNode, fs: f32, shift: i8, out: &mut String) {
    let sub_sz = fs * 0.72;
    match node {
        MathNode::Row(items) => {
            for item in items {
                emit_inline_tspans(item, fs, shift, out);
            }
        }
        MathNode::Ident(s) => {
            if shift == 0 {
                out.push_str(&format!(
                    "<tspan font-style=\"italic\">{}</tspan>",
                    xml_escape(s)
                ));
            } else {
                let bs = if shift > 0 { "super" } else { "sub" };
                out.push_str(&format!(
                    "<tspan font-style=\"italic\" baseline-shift=\"{bs}\" font-size=\"{sub_sz:.2}\">{}</tspan>",
                    xml_escape(s)
                ));
            }
        }
        MathNode::Number(s) | MathNode::Text(s) => {
            if shift == 0 {
                out.push_str(&xml_escape(s));
            } else {
                let bs = if shift > 0 { "super" } else { "sub" };
                out.push_str(&format!(
                    "<tspan baseline-shift=\"{bs}\" font-size=\"{sub_sz:.2}\">{}</tspan>",
                    xml_escape(s)
                ));
            }
        }
        MathNode::Operator(s) => {
            let pad = matches!(
                s.as_str(),
                "=" | "+"
                    | "−"
                    | "<"
                    | ">"
                    | "≤"
                    | "≥"
                    | "≠"
                    | "≈"
                    | "≡"
                    | "∧"
                    | "∨"
                    | "∈"
                    | "∉"
                    | "→"
                    | "⇒"
                    | "⟶"
                    | "↦"
            );
            let txt = if pad && shift == 0 {
                format!(" {s} ")
            } else {
                s.clone()
            };
            if shift == 0 {
                out.push_str(&xml_escape(&txt));
            } else {
                let bs = if shift > 0 { "super" } else { "sub" };
                out.push_str(&format!(
                    "<tspan baseline-shift=\"{bs}\" font-size=\"{sub_sz:.2}\">{}</tspan>",
                    xml_escape(&txt)
                ));
            }
        }
        MathNode::Bold(inner) => {
            out.push_str("<tspan font-weight=\"700\">");
            emit_inline_tspans(inner, fs, shift, out);
            out.push_str("</tspan>");
        }
        MathNode::Frac(n, d) => {
            emit_inline_tspans(n, fs, shift, out);
            out.push('/');
            emit_inline_tspans(d, fs, shift, out);
        }
        MathNode::Sqrt(r) => {
            out.push_str("√(");
            emit_inline_tspans(r, fs, shift, out);
            out.push(')');
        }
        MathNode::Sup(b, s) => {
            emit_inline_tspans(b, fs, shift, out);
            emit_inline_tspans(s, fs, 1, out);
        }
        MathNode::Sub(b, s) => {
            emit_inline_tspans(b, fs, shift, out);
            emit_inline_tspans(s, fs, -1, out);
        }
        MathNode::SubSup { base, sub, sup } => {
            emit_inline_tspans(base, fs, shift, out);
            emit_inline_tspans(sub, fs, -1, out);
            emit_inline_tspans(sup, fs, 1, out);
        }
        MathNode::Nary { op, sub, sup, body } => {
            out.push_str(&xml_escape(op));
            if let Some(sb) = sub {
                emit_inline_tspans(sb, fs, -1, out);
            }
            if let Some(sp) = sup {
                emit_inline_tspans(sp, fs, 1, out);
            }
            if let Some(bd) = body {
                out.push(' ');
                emit_inline_tspans(bd, fs, shift, out);
            }
        }
        MathNode::GroupChr { expr, .. } => emit_inline_tspans(expr, fs, shift, out),
        MathNode::Delim { left, right, inner } => {
            out.push_str(&xml_escape(left));
            emit_inline_tspans(inner, fs, shift, out);
            out.push_str(&xml_escape(right));
        }
        MathNode::Cases(_) | MathNode::Aligned(_) | MathNode::Matrix { .. } => {
            out.push_str(&xml_escape(&to_unicode_inline(node)));
        }
    }
}
