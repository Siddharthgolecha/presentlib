use std::collections::HashMap;

use presentlib_ir::{ArrowHead, Color, ConnectorRouting, ShapeKind, Theme};

use crate::{DiagramElement, DiagramElementKind, DiagramError};

#[derive(Debug, Clone)]
struct Participant {
    label: String,
}

#[derive(Debug, Clone)]
enum SeqStep {
    Message {
        from: usize,
        to: usize,
        label: String,
        dashed: bool,
        activate_to: bool,
        deactivate_from: bool,
    },
    Note {
        p1: usize,
        p2: Option<usize>,
        right: bool,
        text: String,
    },
}

pub(crate) struct SequenceDiagram {
    participants: Vec<Participant>,
    steps: Vec<SeqStep>,
}

pub(crate) fn parse_sequence(lines: &[&str]) -> Result<SequenceDiagram, DiagramError> {
    let mut participants: Vec<Participant> = Vec::new();
    let mut id_map: HashMap<String, usize> = HashMap::new();
    let mut steps: Vec<SeqStep> = Vec::new();

    let ensure_participant = |id: &str,
                              label: Option<&str>,
                              participants: &mut Vec<Participant>,
                              id_map: &mut HashMap<String, usize>|
     -> usize {
        if let Some(&idx) = id_map.get(id) {
            if let Some(lbl) = label {
                participants[idx].label = lbl.to_string();
            }
            return idx;
        }
        let idx = participants.len();
        participants.push(Participant {
            label: label.unwrap_or(id).to_string(),
        });
        id_map.insert(id.to_string(), idx);
        idx
    };

    for &raw_line in &lines[1..] {
        let line = raw_line.trim().trim_end_matches(';');
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if let Some(rest) = lower
            .strip_prefix("participant ")
            .map(|_| &line[12..])
            .or_else(|| lower.strip_prefix("actor ").map(|_| &line[6..]))
        {
            let rest = rest.trim();
            if let Some((id, lbl)) = rest.split_once(" as ") {
                ensure_participant(id.trim(), Some(lbl.trim()), &mut participants, &mut id_map);
            } else {
                ensure_participant(rest, None, &mut participants, &mut id_map);
            }
            continue;
        }
        if lower.starts_with("note ") {
            if let Some((head, text)) = line[5..].split_once(':') {
                let h = head.trim();
                let h_low = h.to_ascii_lowercase();
                if let Some(after) = h_low.strip_prefix("right of ").map(|_| &h[9..]) {
                    let p1 = ensure_participant(after.trim(), None, &mut participants, &mut id_map);
                    steps.push(SeqStep::Note {
                        p1,
                        p2: None,
                        right: true,
                        text: text.trim().to_string(),
                    });
                } else if let Some(after) = h_low.strip_prefix("left of ").map(|_| &h[8..]) {
                    let p1 = ensure_participant(after.trim(), None, &mut participants, &mut id_map);
                    steps.push(SeqStep::Note {
                        p1,
                        p2: None,
                        right: false,
                        text: text.trim().to_string(),
                    });
                } else if let Some(after) = h_low.strip_prefix("over ").map(|_| &h[5..]) {
                    let mut parts = after.split(',').map(str::trim);
                    if let Some(a) = parts.next() {
                        let p1 = ensure_participant(a, None, &mut participants, &mut id_map);
                        let p2 = parts
                            .next()
                            .map(|b| ensure_participant(b, None, &mut participants, &mut id_map));
                        steps.push(SeqStep::Note {
                            p1,
                            p2,
                            right: true,
                            text: text.trim().to_string(),
                        });
                    }
                }
            }
            continue;
        }
        if let Some((from_str, dashed, to_str, label, act_to, deact_from)) = parse_seq_msg(line) {
            let from = ensure_participant(from_str, None, &mut participants, &mut id_map);
            let to = ensure_participant(to_str, None, &mut participants, &mut id_map);
            steps.push(SeqStep::Message {
                from,
                to,
                label,
                dashed,
                activate_to: act_to,
                deactivate_from: deact_from,
            });
        }
    }

    if participants.is_empty() {
        return Err(DiagramError::UnsupportedHeader(lines[0].to_string()));
    }
    Ok(SequenceDiagram {
        participants,
        steps,
    })
}

fn parse_seq_msg(line: &str) -> Option<(&str, bool, &str, String, bool, bool)> {
    let ops = [("-->>", true), ("->>", false), ("-->", true), ("->", false)];
    for &(op, dashed) in &ops {
        if let Some((lhs, rhs)) = line.split_once(op) {
            let (target_raw, label) = rhs
                .split_once(':')
                .map(|(t, l)| (t.trim(), l.trim().to_string()))
                .unwrap_or((rhs.trim(), String::new()));
            let mut to = target_raw;
            let mut act_to = false;
            let mut deact_from = false;
            if let Some(stripped) = to.strip_prefix('+') {
                to = stripped.trim();
                act_to = true;
            } else if let Some(stripped) = to.strip_prefix('-') {
                to = stripped.trim();
                deact_from = true;
            }
            return Some((lhs.trim(), dashed, to, label, act_to, deact_from));
        }
    }
    None
}

pub(crate) fn layout_sequence(
    seq: &SequenceDiagram,
    width_pt: f32,
    height_pt: f32,
    theme: &Theme,
) -> Vec<DiagramElement> {
    let p_count = seq.participants.len().max(1);
    let margin = 14.0;
    let header_h = 34.0;
    let header_w = ((width_pt - 2.0 * margin) / p_count as f32 * 0.72).clamp(64.0, 130.0);
    let step_space =
        (width_pt - 2.0 * margin - header_w) / (p_count.saturating_sub(1).max(1) as f32);
    let centers: Vec<f32> = (0..p_count)
        .map(|i| {
            if p_count == 1 {
                width_pt * 0.5
            } else {
                margin + header_w * 0.5 + i as f32 * step_space
            }
        })
        .collect();

    let top_y = margin;
    let lifeline_start_y = top_y + header_h;
    let lifeline_end_y = (height_pt - margin).max(lifeline_start_y + 40.0);
    let step_count = seq.steps.len().max(1);
    let row_h = ((lifeline_end_y - lifeline_start_y - 16.0) / step_count as f32).clamp(24.0, 44.0);

    let primary = theme
        .resolve_color("primary")
        .unwrap_or(Color::DEFAULT_PRIMARY);
    let surface = theme
        .resolve_color("surface")
        .unwrap_or(Color::rgb(244, 244, 244));
    let border = theme
        .resolve_color("border")
        .unwrap_or(Color::DEFAULT_BORDER);
    let text = theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT);
    let muted = theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED);

    let mut elems = Vec::new();

    // 1. Vertical dashed lifelines
    for &cx in &centers {
        elems.push(DiagramElement {
            x: cx,
            y: lifeline_start_y,
            width: 1.0,
            height: lifeline_end_y - lifeline_start_y,
            kind: DiagramElementKind::Connector {
                routing: ConnectorRouting::Straight,
                arrow: ArrowHead::None,
                label: None,
            },
            bg: None,
            border: Some(border),
            border_width: 1.0,
            dashed: true,
            text_color: text,
            font_size: 9.0,
            connector_points: Some((cx, lifeline_start_y, cx, lifeline_end_y)),
        });
    }

    // 2. Participant header boxes
    for (i, p) in seq.participants.iter().enumerate() {
        elems.push(DiagramElement {
            x: centers[i] - header_w * 0.5,
            y: top_y,
            width: header_w,
            height: header_h,
            kind: DiagramElementKind::Shape {
                shape: ShapeKind::Rounded,
                label: Some(p.label.clone()),
                bold: true,
            },
            bg: Some(surface),
            border: Some(primary),
            border_width: 1.25,
            dashed: false,
            text_color: text,
            font_size: 10.5,
            connector_points: None,
        });
    }

    // 3. Messages, activation bars, and notes
    let mut act_starts: HashMap<usize, f32> = HashMap::new();
    for (si, step) in seq.steps.iter().enumerate() {
        let y = lifeline_start_y + 18.0 + si as f32 * row_h;
        match step {
            SeqStep::Message {
                from,
                to,
                label,
                dashed,
                activate_to,
                deactivate_from,
            } => {
                let x1 = centers[*from];
                let x2 = centers[*to];
                if *activate_to {
                    act_starts.entry(*to).or_insert(y);
                }
                if *deactivate_from && let Some(y0) = act_starts.remove(from) {
                    elems.push(DiagramElement {
                        x: x1 - 4.0,
                        y: y0,
                        width: 8.0,
                        height: (y - y0).max(12.0),
                        kind: DiagramElementKind::Shape {
                            shape: ShapeKind::Rect,
                            label: None,
                            bold: false,
                        },
                        bg: Some(theme.resolve_color("primary_light").unwrap_or(surface)),
                        border: Some(primary),
                        border_width: 1.0,
                        dashed: false,
                        text_color: text,
                        font_size: 9.0,
                        connector_points: None,
                    });
                }
                if from == to {
                    elems.push(DiagramElement {
                        x: x1,
                        y,
                        width: 36.0,
                        height: 16.0,
                        kind: DiagramElementKind::Connector {
                            routing: ConnectorRouting::Elbow,
                            arrow: ArrowHead::End,
                            label: (!label.is_empty()).then(|| label.clone()),
                        },
                        bg: None,
                        border: Some(muted),
                        border_width: 1.25,
                        dashed: *dashed,
                        text_color: text,
                        font_size: 9.5,
                        connector_points: Some((x1, y, x1 + 4.0, y + 14.0)),
                    });
                } else {
                    elems.push(DiagramElement {
                        x: x1.min(x2),
                        y,
                        width: (x2 - x1).abs().max(1.0),
                        height: 1.0,
                        kind: DiagramElementKind::Connector {
                            routing: ConnectorRouting::Straight,
                            arrow: ArrowHead::End,
                            label: (!label.is_empty()).then(|| label.clone()),
                        },
                        bg: None,
                        border: Some(muted),
                        border_width: 1.3,
                        dashed: *dashed,
                        text_color: text,
                        font_size: 9.5,
                        connector_points: Some((x1, y, x2, y)),
                    });
                }
            }
            SeqStep::Note {
                p1,
                p2,
                right,
                text: note_txt,
            } => {
                let nw = 96.0f32.min(width_pt * 0.28);
                let nh = 24.0;
                let nx = if let Some(p2_idx) = p2 {
                    (centers[*p1] + centers[*p2_idx]) * 0.5 - nw * 0.5
                } else if *right {
                    (centers[*p1] + 10.0).min(width_pt - nw - 6.0)
                } else {
                    (centers[*p1] - nw - 10.0).max(6.0)
                };
                elems.push(DiagramElement {
                    x: nx,
                    y: y - nh * 0.5,
                    width: nw,
                    height: nh,
                    kind: DiagramElementKind::Shape {
                        shape: ShapeKind::Rect,
                        label: Some(note_txt.clone()),
                        bold: false,
                    },
                    bg: Some(Color::rgb(255, 248, 214)),
                    border: Some(border),
                    border_width: 1.0,
                    dashed: false,
                    text_color: text,
                    font_size: 9.0,
                    connector_points: None,
                });
            }
        }
    }

    // Close any unclosed activations cleanly at the bottom
    for (p_idx, y0) in act_starts {
        let cx = centers[p_idx];
        elems.push(DiagramElement {
            x: cx - 4.0,
            y: y0,
            width: 8.0,
            height: (lifeline_end_y - 12.0 - y0).max(12.0),
            kind: DiagramElementKind::Shape {
                shape: ShapeKind::Rect,
                label: None,
                bold: false,
            },
            bg: Some(theme.resolve_color("primary_light").unwrap_or(surface)),
            border: Some(primary),
            border_width: 1.0,
            dashed: false,
            text_color: text,
            font_size: 9.0,
            connector_points: None,
        });
    }

    elems
}
