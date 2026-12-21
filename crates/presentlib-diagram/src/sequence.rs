use std::collections::HashMap;

use presentlib_ir::{ArrowHead, Color, ConnectorRouting, ShapeKind, Theme};

use crate::{DiagramElement, DiagramElementKind, DiagramError, strip_prefix_ignore_case};

/// A note is at most this wide, and at most this fraction of the diagram width.
const NOTE_MAX_WIDTH_PT: f32 = 96.0;
const NOTE_WIDTH_FRACTION: f32 = 0.28;
const MAX_SEQUENCE_PARTICIPANTS: usize = 128;
const MAX_SEQUENCE_MESSAGES: usize = 1_024;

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

/// Accumulates participants and steps while reading a sequence diagram line by line.
#[derive(Default)]
struct SequenceBuilder {
    participants: Vec<Participant>,
    id_map: HashMap<String, usize>,
    steps: Vec<SeqStep>,
}

impl SequenceBuilder {
    /// Index of participant `id`, creating it on first use; `label` renames an existing one.
    fn ensure_participant(&mut self, id: &str, label: Option<&str>) -> Result<usize, DiagramError> {
        if let Some(&idx) = self.id_map.get(id) {
            if let Some(lbl) = label {
                self.participants[idx].label = lbl.to_string();
            }
            return Ok(idx);
        }
        if self.participants.len() >= MAX_SEQUENCE_PARTICIPANTS {
            return Err(DiagramError::LimitExceeded("participant"));
        }
        let idx = self.participants.len();
        self.participants.push(Participant {
            label: label.unwrap_or(id).to_string(),
        });
        self.id_map.insert(id.to_string(), idx);
        Ok(idx)
    }

    fn push_step(&mut self, step: SeqStep) -> Result<(), DiagramError> {
        if self.steps.len() >= MAX_SEQUENCE_MESSAGES {
            return Err(DiagramError::LimitExceeded("message"));
        }
        self.steps.push(step);
        Ok(())
    }

    /// `participant X as Label` / `actor X`; `rest` is the text after the keyword.
    fn declare_participant(&mut self, rest: &str) -> Result<(), DiagramError> {
        let rest = rest.trim();
        if let Some((id, lbl)) = rest.split_once(" as ") {
            self.ensure_participant(id.trim(), Some(lbl.trim()))?;
        } else {
            self.ensure_participant(rest, None)?;
        }
        Ok(())
    }

    /// `note right of A: text`, `note left of A: text`, `note over A,B: text`; `body` follows `note `.
    fn add_note(&mut self, body: &str) -> Result<(), DiagramError> {
        let Some((head, text)) = body.split_once(':') else {
            return Ok(());
        };
        let h = head.trim();
        let text = text.trim().to_string();
        if let Some(after) = strip_prefix_ignore_case(h, "right of ") {
            let p1 = self.ensure_participant(after.trim(), None)?;
            self.push_step(SeqStep::Note {
                p1,
                p2: None,
                right: true,
                text,
            })?;
        } else if let Some(after) = strip_prefix_ignore_case(h, "left of ") {
            let p1 = self.ensure_participant(after.trim(), None)?;
            self.push_step(SeqStep::Note {
                p1,
                p2: None,
                right: false,
                text,
            })?;
        } else if let Some(after) = strip_prefix_ignore_case(h, "over ") {
            let mut parts = after.split(',').map(str::trim);
            if let Some(a) = parts.next() {
                let p1 = self.ensure_participant(a, None)?;
                let p2 = match parts.next() {
                    Some(b) => Some(self.ensure_participant(b, None)?),
                    None => None,
                };
                self.push_step(SeqStep::Note {
                    p1,
                    p2,
                    right: true,
                    text,
                })?;
            }
        }
        Ok(())
    }

    fn add_message(&mut self, line: &str) -> Result<(), DiagramError> {
        if let Some(msg) = parse_seq_msg(line) {
            let from = self.ensure_participant(msg.from, None)?;
            let to = self.ensure_participant(msg.to, None)?;
            self.push_step(SeqStep::Message {
                from,
                to,
                label: msg.label,
                dashed: msg.dashed,
                activate_to: msg.activate_to,
                deactivate_from: msg.deactivate_from,
            })?;
        }
        Ok(())
    }

    fn add_line(&mut self, line: &str) -> Result<(), DiagramError> {
        if let Some(rest) = strip_prefix_ignore_case(line, "participant ")
            .or_else(|| strip_prefix_ignore_case(line, "actor "))
        {
            self.declare_participant(rest)?;
        } else if let Some(body) = strip_prefix_ignore_case(line, "note ") {
            self.add_note(body)?;
        } else {
            self.add_message(line)?;
        }
        Ok(())
    }
}

pub(crate) fn parse_sequence(
    lines: &[&str],
    warn: &mut impl FnMut(String),
) -> Result<SequenceDiagram, DiagramError> {
    let mut builder = SequenceBuilder::default();
    for &raw_line in &lines[1..] {
        let line = raw_line.trim().trim_end_matches(';');
        let keyword = line
            .split_whitespace()
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        if matches!(
            keyword.as_str(),
            "alt" | "else" | "opt" | "loop" | "par" | "and" | "critical" | "break" | "rect" | "end"
        ) {
            warn(format!(
                "unsupported Mermaid sequence directive {keyword:?}"
            ));
        } else if !line.is_empty() {
            builder.add_line(line)?;
        }
    }

    if builder.participants.is_empty() {
        return Err(DiagramError::UnsupportedHeader(lines[0].to_string()));
    }
    Ok(SequenceDiagram {
        participants: builder.participants,
        steps: builder.steps,
    })
}

/// One parsed `A->>B: label` line; `+`/`-` before the target (de)activates a lifeline.
struct ParsedMessage<'a> {
    from: &'a str,
    to: &'a str,
    dashed: bool,
    label: String,
    activate_to: bool,
    deactivate_from: bool,
}

fn parse_seq_msg(line: &str) -> Option<ParsedMessage<'_>> {
    let ops = [("-->>", true), ("->>", false), ("-->", true), ("->", false)];
    for &(op, dashed) in &ops {
        if let Some((lhs, rhs)) = line.split_once(op) {
            let (target_raw, label) = rhs
                .split_once(':')
                .map(|(t, l)| (t.trim(), l.trim().to_string()))
                .unwrap_or((rhs.trim(), String::new()));
            let mut to = target_raw;
            let mut activate_to = false;
            let mut deactivate_from = false;
            if let Some(stripped) = to.strip_prefix('+') {
                to = stripped.trim();
                activate_to = true;
            } else if let Some(stripped) = to.strip_prefix('-') {
                to = stripped.trim();
                deactivate_from = true;
            }
            return Some(ParsedMessage {
                from: lhs.trim(),
                to,
                dashed,
                label,
                activate_to,
                deactivate_from,
            });
        }
    }
    None
}

/// Geometry and colours shared by every element of a sequence diagram.
struct SequenceLayout {
    width_pt: f32,
    centers: Vec<f32>,
    header_w: f32,
    header_h: f32,
    top_y: f32,
    lifeline_start_y: f32,
    lifeline_end_y: f32,
    row_h: f32,
    primary: Color,
    surface: Color,
    activation_fill: Color,
    border: Color,
    text: Color,
    muted: Color,
}

struct MessageSpec {
    from: usize,
    to: usize,
    dashed: bool,
    y: f32,
}

struct NoteSpec<'a> {
    p1: usize,
    p2: Option<usize>,
    right: bool,
    text: &'a str,
    y: f32,
}

impl SequenceLayout {
    fn new(
        (participant_count, step_count): (usize, usize),
        (width_pt, height_pt): (f32, f32),
        theme: &Theme,
    ) -> Self {
        let p_count = participant_count.max(1);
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
        let row_h = ((lifeline_end_y - lifeline_start_y - 16.0) / step_count.max(1) as f32)
            .clamp(24.0, 44.0);

        let surface = theme
            .resolve_color("surface")
            .unwrap_or(Color::rgb(244, 244, 244));
        Self {
            width_pt,
            centers,
            header_w,
            header_h,
            top_y,
            lifeline_start_y,
            lifeline_end_y,
            row_h,
            primary: theme
                .resolve_color("primary")
                .unwrap_or(Color::DEFAULT_PRIMARY),
            surface,
            activation_fill: theme.resolve_color("primary_light").unwrap_or(surface),
            border: theme
                .resolve_color("border")
                .unwrap_or(Color::DEFAULT_BORDER),
            text: theme.resolve_color("text").unwrap_or(Color::DEFAULT_TEXT),
            muted: theme.resolve_color("muted").unwrap_or(Color::DEFAULT_MUTED),
        }
    }

    /// Vertical position of step `index`.
    fn step_y(&self, index: usize) -> f32 {
        self.lifeline_start_y + 18.0 + index as f32 * self.row_h
    }

    /// Vertical dashed line under a participant.
    fn lifeline(&self, cx: f32) -> DiagramElement {
        DiagramElement {
            x: cx,
            y: self.lifeline_start_y,
            width: 1.0,
            height: self.lifeline_end_y - self.lifeline_start_y,
            kind: DiagramElementKind::Connector {
                routing: ConnectorRouting::Straight,
                arrow: ArrowHead::None,
                label: None,
            },
            bg: None,
            border: Some(self.border),
            border_width: 1.0,
            dashed: true,
            text_color: self.text,
            font_size: 9.0,
            connector_points: Some((cx, self.lifeline_start_y, cx, self.lifeline_end_y)),
            connector_route: None,
        }
    }

    fn participant_header(&self, index: usize, participant: &Participant) -> DiagramElement {
        DiagramElement {
            x: self.centers[index] - self.header_w * 0.5,
            y: self.top_y,
            width: self.header_w,
            height: self.header_h,
            kind: DiagramElementKind::Shape {
                shape: ShapeKind::Rounded,
                label: Some(participant.label.clone()),
                bold: true,
            },
            bg: Some(self.surface),
            border: Some(self.primary),
            border_width: 1.25,
            dashed: false,
            text_color: self.text,
            font_size: 10.5,
            connector_points: None,
            connector_route: None,
        }
    }

    /// Narrow bar on a lifeline from `y_start` of at least 12pt, ending at `y_end`.
    fn activation_bar(&self, participant: usize, y_start: f32, y_end: f32) -> DiagramElement {
        DiagramElement {
            x: self.centers[participant] - 4.0,
            y: y_start,
            width: 8.0,
            height: (y_end - y_start).max(12.0),
            kind: DiagramElementKind::Shape {
                shape: ShapeKind::Rect,
                label: None,
                bold: false,
            },
            bg: Some(self.activation_fill),
            border: Some(self.primary),
            border_width: 1.0,
            dashed: false,
            text_color: self.text,
            font_size: 9.0,
            connector_points: None,
            connector_route: None,
        }
    }

    /// Arrow between two lifelines, or an elbow loop when a participant calls itself.
    fn message(&self, msg: MessageSpec) -> DiagramElement {
        let MessageSpec {
            from,
            to,
            dashed,
            y,
        } = msg;
        let x1 = self.centers[from];
        let x2 = self.centers[to];
        if from == to {
            DiagramElement {
                x: x1,
                y,
                width: 36.0,
                height: 16.0,
                kind: DiagramElementKind::Connector {
                    routing: ConnectorRouting::Elbow,
                    arrow: ArrowHead::End,
                    label: None,
                },
                bg: None,
                border: Some(self.muted),
                border_width: 1.25,
                dashed,
                text_color: self.text,
                font_size: 9.5,
                connector_points: Some((x1, y, x1 + 4.0, y + 14.0)),
                connector_route: None,
            }
        } else {
            DiagramElement {
                x: x1.min(x2),
                y,
                width: (x2 - x1).abs().max(1.0),
                height: 1.0,
                kind: DiagramElementKind::Connector {
                    routing: ConnectorRouting::Straight,
                    arrow: ArrowHead::End,
                    label: None,
                },
                bg: None,
                border: Some(self.muted),
                border_width: 1.3,
                dashed,
                text_color: self.text,
                font_size: 9.5,
                connector_points: Some((x1, y, x2, y)),
                connector_route: None,
            }
        }
    }

    fn message_label(&self, from: usize, to: usize, text: &str, y: f32) -> DiagramElement {
        let center = (self.centers[from] + self.centers[to]) * 0.5;
        let width = (text.chars().count() as f32 * 5.4 + 12.0).clamp(25.0, self.width_pt);
        let x = (center - width * 0.5).clamp(0.0, self.width_pt - width);
        DiagramElement {
            x,
            y: y - 18.0,
            width,
            height: 17.0,
            kind: DiagramElementKind::Shape {
                shape: ShapeKind::Rect,
                label: Some(text.to_owned()),
                bold: false,
            },
            bg: None,
            border: None,
            border_width: 0.0,
            dashed: false,
            text_color: self.text,
            font_size: 9.5,
            connector_points: None,
            connector_route: None,
        }
    }

    /// Note beside one participant, or centred over two.
    fn note(&self, note: NoteSpec<'_>) -> DiagramElement {
        let NoteSpec {
            p1,
            p2,
            right,
            text,
            y,
        } = note;
        let nw = NOTE_MAX_WIDTH_PT.min(self.width_pt * NOTE_WIDTH_FRACTION);
        let nh = 24.0;
        let nx = if let Some(p2_idx) = p2 {
            (self.centers[p1] + self.centers[p2_idx]) * 0.5 - nw * 0.5
        } else if right {
            (self.centers[p1] + 10.0).min(self.width_pt - nw - 6.0)
        } else {
            (self.centers[p1] - nw - 10.0).max(6.0)
        };
        DiagramElement {
            x: nx,
            y: y - nh * 0.5,
            width: nw,
            height: nh,
            kind: DiagramElementKind::Shape {
                shape: ShapeKind::Rect,
                label: Some(text.to_string()),
                bold: false,
            },
            bg: Some(Color::rgb(255, 248, 214)),
            border: Some(self.border),
            border_width: 1.0,
            dashed: false,
            text_color: self.text,
            font_size: 9.0,
            connector_points: None,
            connector_route: None,
        }
    }
}

pub(crate) fn layout_sequence(
    seq: &SequenceDiagram,
    width_pt: f32,
    height_pt: f32,
    theme: &Theme,
) -> Vec<DiagramElement> {
    let min_width = 28.0 + 64.0 * seq.participants.len() as f32;
    let min_height = 14.0 + 34.0 + 18.0 + 24.0 * seq.steps.len() as f32 + 14.0;
    let scale = (width_pt / min_width).min(height_pt / min_height).min(1.0);
    let layout = SequenceLayout::new(
        (seq.participants.len(), seq.steps.len()),
        (width_pt / scale, height_pt / scale),
        theme,
    );
    let mut elems = Vec::new();

    for &cx in &layout.centers {
        elems.push(layout.lifeline(cx));
    }
    for (i, p) in seq.participants.iter().enumerate() {
        elems.push(layout.participant_header(i, p));
    }

    // Activations opened by `+` and not yet closed by `-`, keyed by participant.
    let mut act_starts: HashMap<usize, f32> = HashMap::new();
    for (si, step) in seq.steps.iter().enumerate() {
        let y = layout.step_y(si);
        match step {
            SeqStep::Message {
                from,
                to,
                label,
                dashed,
                activate_to,
                deactivate_from,
            } => {
                if *activate_to {
                    act_starts.entry(*to).or_insert(y);
                }
                if *deactivate_from && let Some(y0) = act_starts.remove(from) {
                    elems.push(layout.activation_bar(*from, y0, y));
                }
                elems.push(layout.message(MessageSpec {
                    from: *from,
                    to: *to,
                    dashed: *dashed,
                    y,
                }));
                if !label.is_empty() {
                    elems.push(layout.message_label(*from, *to, label, y));
                }
            }
            SeqStep::Note {
                p1,
                p2,
                right,
                text,
            } => elems.push(layout.note(NoteSpec {
                p1: *p1,
                p2: *p2,
                right: *right,
                text,
                y,
            })),
        }
    }

    // Close any unclosed activations cleanly at the bottom
    for (p_idx, y0) in act_starts {
        elems.push(layout.activation_bar(p_idx, y0, layout.lifeline_end_y - 12.0));
    }

    for el in &mut elems {
        el.x *= scale;
        el.y *= scale;
        el.width *= scale;
        el.height *= scale;
        el.font_size *= scale;
        el.border_width *= scale;
        if let Some((x, y, tx, ty)) = &mut el.connector_points {
            *x *= scale;
            *y *= scale;
            *tx *= scale;
            *ty *= scale;
        }
    }
    elems
}
