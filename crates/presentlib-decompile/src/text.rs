//! OOXML `<p:txBody>` / `<a:txBody>` parser for paragraphs, rich runs, bullets, and typography.

use std::collections::HashMap;

use presentlib_ir::{
    BulletItem, BulletMarker, Color, HAlign, NoteBlock, OrderedListType, RichSpan, VAlign, Weight,
    links::{format_custom_show_href, parse_custom_show_action},
};

use crate::package::Relationship;
use crate::theme::PptxTheme;
use crate::xml_util::XmlNode;
use presentlib_ir::units::EMU_PER_PT;

mod native_controls;

#[derive(Debug, Clone)]
pub struct ParsedTextBody {
    pub(crate) native_controls: native_controls::NativeControls,
    pub paragraphs: Vec<Vec<RichSpan>>,
    pub display_math: bool,
    pub unsupported_math: bool,
    pub is_bullets: bool,
    pub bullet_marker: BulletMarker,
    pub list_type: OrderedListType,
    pub list_start: i32,
    pub bullet_items: Vec<BulletItem>,
    pub rtl: bool,
    pub lang: Option<String>,
    pub font_family: Option<String>,
    pub font_size_pt: Option<f32>,
    pub font_weight: Option<Weight>,
    pub italic: bool,
    pub color: Option<Color>,
    pub text_align: Option<HAlign>,
    pub vertical_align: Option<VAlign>,
    pub line_height: Option<f32>,
    pub line_height_pt: Option<f32>,
    pub letter_spacing_pt: Option<f32>,
    pub padding_pt: (f32, f32, f32, f32), // top, right, bottom, left
    pub wrap: bool,
    pub autofit: bool,
}

impl ParsedTextBody {
    pub fn is_empty(&self) -> bool {
        if self.is_bullets {
            return self.bullet_items.is_empty();
        }
        self.paragraphs
            .iter()
            .all(|p| p.iter().all(|s| s.text.trim().is_empty()))
    }

    pub fn plain_text(&self) -> String {
        if self.is_bullets {
            let mut rows = Vec::new();
            presentlib_ir::text::flatten_bullets(&self.bullet_items, 0, &mut rows);
            return rows
                .into_iter()
                .map(|(_, spans)| spans.iter().map(|s| s.text.as_str()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n");
        }
        self.paragraphs
            .iter()
            .map(|p| p.iter().map(|s| s.text.as_str()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// `line-height` bounds accepted from `<a:spcPct>`, after scaling by PowerPoint's single spacing.
const MIN_LINE_HEIGHT: f32 = 0.8;
const MAX_LINE_HEIGHT: f32 = 3.0;
/// `sz` uses 1/100 pt.
const FONT_SIZE_UNITS_PER_PT: f32 = 100.0;

/// Text-body level properties from `<a:bodyPr>`.
struct BodyProps {
    vertical_align: Option<VAlign>,
    /// top, right, bottom, left
    padding_pt: (f32, f32, f32, f32),
    wrap: bool,
    autofit: bool,
}

impl BodyProps {
    fn parse(tx_body: &XmlNode) -> Self {
        let mut props = Self {
            vertical_align: None,
            padding_pt: (0.0, 0.0, 0.0, 0.0),
            wrap: true,
            autofit: false,
        };
        let Some(body_pr) = tx_body.child("bodyPr") else {
            return props;
        };
        props.vertical_align = body_pr.attr("anchor").and_then(|anchor| match anchor {
            "t" => Some(VAlign::Top),
            "ctr" => Some(VAlign::Middle),
            "b" => Some(VAlign::Bottom),
            _ => None,
        });
        props.wrap = !body_pr
            .attr("wrap")
            .is_some_and(|w| w.eq_ignore_ascii_case("none"));
        props.autofit = body_pr.child("normAutofit").is_some();
        let inset = |name: &str| {
            body_pr
                .attr_i64(name)
                .map(|v| v as f32 / EMU_PER_PT)
                .unwrap_or(0.0)
        };
        props.padding_pt = (inset("tIns"), inset("rIns"), inset("bIns"), inset("lIns"));
        props
    }
}

/// Typography taken from the first run that specifies it; later runs only record differences.
#[derive(Default)]
struct DominantStyle {
    font_family: Option<String>,
    font_size_pt: Option<f32>,
    bold: Option<bool>,
    italic: bool,
    color: Option<Color>,
    align: Option<HAlign>,
    line_height: Option<f32>,
    line_height_pt: Option<f32>,
    letter_spacing_pt: Option<f32>,
}

/// Paragraph-level properties from `<a:pPr>`.
struct ParagraphProps {
    bullet: Option<BulletMarker>,
    level: usize,
}

impl ParagraphProps {
    /// Parse `<a:pPr>`, recording first-seen alignment and line height into `dominant`.
    fn parse(ppr: Option<&XmlNode>, dominant: &mut DominantStyle) -> Self {
        let mut props = Self {
            bullet: None,
            level: 0,
        };
        let Some(ppr) = ppr else {
            return props;
        };
        if dominant.align.is_none() {
            dominant.align = ppr.attr("algn").and_then(parse_alignment);
        }
        if dominant.line_height.is_none()
            && dominant.line_height_pt.is_none()
            && let Some(spacing) = ppr.child("lnSpc")
        {
            dominant.line_height = spacing
                .child("spcPct")
                .and_then(|node| node.attr_f32("val"))
                .map(|val| {
                    presentlib_ir::line_spacing::line_height_for_spc_pct(val)
                        .clamp(MIN_LINE_HEIGHT, MAX_LINE_HEIGHT)
                });
            dominant.line_height_pt = spacing
                .child("spcPts")
                .and_then(|node| node.attr_f32("val"))
                .map(|val| val / FONT_SIZE_UNITS_PER_PT);
        }
        if let Some(lvl) = ppr.attr_i64("lvl") {
            props.level = lvl.max(0) as usize;
        }
        props.bullet = parse_bullet_marker(ppr);
        props
    }
}

fn parse_alignment(algn: &str) -> Option<HAlign> {
    match algn {
        "ctr" => Some(HAlign::Center),
        "r" => Some(HAlign::Right),
        "just" => Some(HAlign::Justify),
        "l" => Some(HAlign::Left),
        _ => None,
    }
}

/// The bullet each paragraph level 1–9 of a text style gives: `Some(None)` for `buNone`, `None`
/// when the level does not say.
pub type ListBullets = [Option<Option<BulletMarker>>; 9];

/// The bullets of an `<a:lstStyle>` (or a master `txStyles` style), level by level.
pub fn list_bullets(style: Option<&XmlNode>) -> ListBullets {
    let mut out = ListBullets::default();
    if let Some(style) = style {
        for (i, slot) in out.iter_mut().enumerate() {
            *slot = style
                .child(&format!("lvl{}pPr", i + 1))
                .and_then(bullet_spec);
        }
    }
    out
}

/// What a paragraph's properties say about its bullet, if anything.
fn bullet_spec(ppr: &XmlNode) -> Option<Option<BulletMarker>> {
    let says = ["buNone", "buChar", "buAutoNum", "buBlip"]
        .iter()
        .any(|name| ppr.child(name).is_some());
    says.then(|| parse_bullet_marker(ppr))
}

fn parse_bullet_marker(ppr: &XmlNode) -> Option<BulletMarker> {
    if ppr.child("buNone").is_some() {
        return None;
    }
    if let Some(bu_char) = ppr.child("buChar") {
        let ch = bu_char.attr("char").unwrap_or("•");
        return Some(if matches!(ch, "-" | "–" | "—") {
            BulletMarker::Dash
        } else {
            BulletMarker::Bullet
        });
    }
    ppr.child("buAutoNum").map(|_| BulletMarker::Number)
}

/// Inputs shared by every run of a text body.
struct RunContext<'a> {
    theme: &'a PptxTheme,
    clr_map_ovr: Option<&'a HashMap<String, String>>,
    rels: &'a HashMap<String, Relationship>,
    custom_show_names: &'a HashMap<usize, String>,
}

fn is_xml_true(value: &str) -> bool {
    value == "1" || value.eq_ignore_ascii_case("true")
}

/// Parse an `<a:r>` run. Returns `None` for empty runs.
///
/// `is_first_run` is true only for the very first run of the whole body; it decides whether
/// italic becomes the body default rather than a per-span override.
fn parse_run(
    run: &XmlNode,
    def_rpr: Option<&XmlNode>,
    is_first_run: bool,
    dominant: &mut DominantStyle,
    cx: &RunContext<'_>,
) -> Option<RichSpan> {
    let text = run.child("t").map(|t| t.text_content()).unwrap_or_default();
    if text.is_empty() {
        return None;
    }

    let mut span = RichSpan::plain(text);
    let Some(rpr) = run.child("rPr").or(def_rpr) else {
        return Some(span);
    };

    apply_bold(&mut span, rpr, dominant);
    apply_italic(&mut span, rpr, is_first_run, dominant);
    apply_line_decorations(&mut span, rpr);
    apply_run_typography(&mut span, rpr, dominant);
    apply_highlight(&mut span, rpr, cx);
    apply_color(&mut span, rpr, dominant, cx);
    apply_baseline(&mut span, rpr);
    span.href = resolve_hyperlink(rpr, cx.rels, cx.custom_show_names);
    span.abbr = rpr
        .child("hlinkMouseOver")
        .and_then(|link| link.attr("tooltip"))
        .map(str::to_owned);
    Some(span)
}

/// The first bold setting seen becomes the body default; later differences are per-span.
fn apply_bold(span: &mut RichSpan, rpr: &XmlNode, dominant: &mut DominantStyle) {
    let Some(b) = rpr.attr("b") else {
        return;
    };
    let is_bold = is_xml_true(b);
    let first = *dominant.bold.get_or_insert(is_bold);
    if is_bold != first {
        span.bold = Some(is_bold);
    }
}

fn apply_italic(
    span: &mut RichSpan,
    rpr: &XmlNode,
    is_first_run: bool,
    dominant: &mut DominantStyle,
) {
    let Some(i) = rpr.attr("i") else {
        return;
    };
    let is_italic = is_xml_true(i);
    if !dominant.italic && is_first_run {
        dominant.italic = is_italic;
    }
    if is_italic != dominant.italic {
        span.italic = Some(is_italic);
    }
}

fn apply_line_decorations(span: &mut RichSpan, rpr: &XmlNode) {
    if rpr.attr("u").is_some_and(|u| u != "none") {
        span.underline = Some(true);
    }
    if rpr.attr("strike").is_some_and(|s| s != "noStrike") {
        span.strikethrough = Some(true);
    }
}

/// Record body typography defaults, preserving differences on individual runs.
fn apply_run_typography(span: &mut RichSpan, rpr: &XmlNode, dominant: &mut DominantStyle) {
    apply_run_metrics(span, rpr, dominant);
    if let Some(family) = explicit_typeface(rpr) {
        apply_run_family(span, family, dominant);
    }
}

fn apply_run_metrics(span: &mut RichSpan, rpr: &XmlNode, dominant: &mut DominantStyle) {
    if dominant.letter_spacing_pt.is_none()
        && let Some(spc) = rpr.attr_f32("spc")
        && spc.abs() > 0.5
    {
        dominant.letter_spacing_pt = Some(spc / FONT_SIZE_UNITS_PER_PT);
    }
    if let Some(size) = rpr.attr_f32("sz").map(|sz| sz / FONT_SIZE_UNITS_PER_PT)
        && *dominant.font_size_pt.get_or_insert(size) != size
    {
        span.font_size = Some(size);
    }
}

fn apply_run_family(span: &mut RichSpan, family: String, dominant: &mut DominantStyle) {
    if dominant.font_family.is_none() {
        dominant.font_family = Some(family);
    } else if dominant.font_family.as_deref() != Some(&family) {
        span.font_family = Some(family);
    }
}

fn apply_highlight(span: &mut RichSpan, rpr: &XmlNode, cx: &RunContext<'_>) {
    if let Some(hl) = rpr
        .child("highlight")
        .and_then(|h| cx.theme.resolve_color_with_map(h, cx.clr_map_ovr))
    {
        span.highlight = Some(hl.to_css());
    }
}

/// The first fill color becomes the body default; later differences are per-span.
fn apply_color(
    span: &mut RichSpan,
    rpr: &XmlNode,
    dominant: &mut DominantStyle,
    cx: &RunContext<'_>,
) {
    let Some(color) = rpr
        .child("solidFill")
        .and_then(|solid| cx.theme.resolve_color_with_map(solid, cx.clr_map_ovr))
    else {
        return;
    };
    if dominant.color.is_none() {
        dominant.color = Some(color);
    } else if dominant.color != Some(color) {
        span.color = Some(color.to_css());
    }
}

fn apply_baseline(span: &mut RichSpan, rpr: &XmlNode) {
    match rpr.attr_i64("baseline") {
        Some(bl) if bl > 0 => span.superscript = true,
        Some(bl) if bl < 0 => span.subscript = true,
        _ => {}
    }
}

/// The `<a:latin typeface>` name, ignoring theme references such as `+mn-lt`.
fn explicit_typeface(rpr: &XmlNode) -> Option<String> {
    let tf = rpr.child("latin")?.attr("typeface")?;
    (!tf.is_empty() && !tf.starts_with('+')).then(|| tf.to_string())
}

fn resolve_hyperlink(
    rpr: &XmlNode,
    rels: &HashMap<String, Relationship>,
    custom_show_names: &HashMap<usize, String>,
) -> Option<String> {
    let hlink = rpr.child("hlinkClick")?;
    if let Some((id, show_and_return)) = hlink.attr("action").and_then(parse_custom_show_action)
        && let Some(name) = custom_show_names.get(&id)
    {
        return Some(format_custom_show_href(name, show_and_return));
    }
    let rid = hlink.attr("r:id").or_else(|| hlink.attr_local("id"))?;
    let rel = rels.get(rid)?;
    if rel.external {
        return (rel.rel_type.ends_with("/hyperlink")
            && presentlib_ir::security::safe_hyperlink(&rel.target))
        .then(|| rel.target.clone());
    }
    if hlink
        .attr("action")
        .is_some_and(|a| a.contains("hlinksldjump"))
        || rel.rel_type.ends_with("/slide")
    {
        let file = rel.target.rsplit('/').next().unwrap_or(&rel.target);
        if let Some(num) = file
            .strip_prefix("slide")
            .and_then(|s| s.strip_suffix(".xml"))
            .and_then(|s| s.parse::<usize>().ok())
        {
            return Some(format!("#slide-{num}"));
        }
    }
    None
}

/// Parse a notes placeholder's `<p:txBody>` into structured [`NoteBlock`]s (paragraphs & lists).
pub fn parse_notes_blocks(
    tx_body: &XmlNode,
    theme: &PptxTheme,
    rels: &HashMap<String, Relationship>,
) -> Vec<NoteBlock> {
    let custom_show_names = HashMap::new();
    let cx = RunContext {
        theme,
        clr_map_ovr: None,
        rels,
        custom_show_names: &custom_show_names,
    };
    let mut blocks: Vec<NoteBlock> = Vec::new();
    for p in tx_body.children_named("p") {
        let ppr = p.child("pPr");
        let bullet = ppr.and_then(parse_bullet_marker);
        let def_rpr = ppr.and_then(|pr| pr.child("defRPr"));
        let mut spans: Vec<RichSpan> = Vec::new();
        for child in p.children_elements() {
            match child.local_name.as_str() {
                "r" => spans.extend(parse_note_run(child, def_rpr, &cx)),
                "br" => spans.push(RichSpan::plain("\n")),
                _ => {}
            }
        }
        if is_blank(&spans) {
            continue;
        }
        push_note_block(&mut blocks, bullet, spans);
    }
    blocks
}

/// Parse a notes run; with no body-level default, bold/italic are always explicit on the span.
fn parse_note_run(
    run: &XmlNode,
    def_rpr: Option<&XmlNode>,
    cx: &RunContext<'_>,
) -> Option<RichSpan> {
    let mut dummy = DominantStyle::default();
    let mut span = parse_run(run, def_rpr, false, &mut dummy, cx)?;
    if dummy.bold == Some(true) {
        span.bold = Some(true);
    }
    if dummy.italic {
        span.italic = Some(true);
    }
    Some(span)
}

/// Append a bulleted paragraph to the trailing list of the same kind, or start a new block.
fn push_note_block(
    blocks: &mut Vec<NoteBlock>,
    bullet: Option<BulletMarker>,
    spans: Vec<RichSpan>,
) {
    let Some(marker) = bullet else {
        blocks.push(NoteBlock::Paragraph(spans));
        return;
    };
    let ordered = marker == BulletMarker::Number;
    if let Some(NoteBlock::List {
        ordered: prev_ord,
        items,
    }) = blocks.last_mut()
        && *prev_ord == ordered
    {
        items.push(spans);
    } else {
        blocks.push(NoteBlock::List {
            ordered,
            items: vec![spans],
        });
    }
}

/// Parse the runs, fields and line breaks of one `<a:p>`.
fn parse_paragraph_spans(
    p: &XmlNode,
    is_first_paragraph: bool,
    dominant: &mut DominantStyle,
    cx: &RunContext<'_>,
) -> (Vec<RichSpan>, bool) {
    fn drawing_props(run: &XmlNode) -> Option<&XmlNode> {
        run.children_named("rPr")
            .find(|props| !crate::math::is_omml(props))
    }

    let def_rpr = p.child("pPr").and_then(|ppr| ppr.child("defRPr"));
    let mut spans: Vec<RichSpan> = Vec::new();
    let mut unsupported_math = false;
    for child in p.children_elements() {
        if let Some(equation) = crate::math::equation(child) {
            if let Some(latex) = crate::math::equation_latex(equation) {
                let mut span = RichSpan::plain(latex.trim());
                span.math = Some(span.text.clone());
                span.display_math = child.local_name != "AlternateContent";
                if span.display_math
                    && let Some(props) = p.child("pPr")
                {
                    let spacing = |name| {
                        props
                            .child(name)?
                            .child("spcPts")?
                            .attr_f32("val")
                            .map(|val| val / 100.0)
                    };
                    span.math_margin_top_pt = spacing("spcBef").unwrap_or_default();
                    span.math_margin_bottom_pt = spacing("spcAft").unwrap_or_default();
                }
                let mut runs = Vec::new();
                equation.find_all_descendants("r", &mut runs);
                if let Some(props) = runs
                    .iter()
                    .copied()
                    .filter_map(drawing_props)
                    .max_by_key(|props| props.attr_i64("sz"))
                {
                    apply_run_metrics(&mut span, props, dominant);
                    apply_color(&mut span, props, dominant, cx);
                }
                // The Cambria Math runs do not specify the paragraph's prose typeface.
                if let Some(family) = runs
                    .into_iter()
                    .filter(|run| {
                        run.children_named("rPr")
                            .any(|pr| pr.child("nor").is_some())
                    })
                    .filter_map(drawing_props)
                    .find_map(explicit_typeface)
                {
                    apply_run_family(&mut span, family, dominant);
                }
                spans.push(span);
            } else {
                unsupported_math = true;
                let before_fallback = spans.len();
                if let Some(fallback) = child.child("Fallback") {
                    for run in fallback.children_named("r") {
                        spans.extend(parse_run(run, def_rpr, false, dominant, cx));
                    }
                }
                if spans.len() == before_fallback {
                    spans.push(RichSpan::plain("[Unsupported equation]"));
                }
            }
            continue;
        }
        match child.local_name.as_str() {
            "r" => {
                let is_first_run = is_first_paragraph && spans.is_empty();
                spans.extend(parse_run(child, def_rpr, is_first_run, dominant, cx));
            }
            "fld"
                if child
                    .attr("type")
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("slidenum")) =>
            {
                let first = is_first_paragraph && spans.is_empty();
                let mut number = parse_run(child, def_rpr, first, dominant, cx)
                    .unwrap_or_else(|| RichSpan::plain("1"));
                number.field = Some(presentlib_ir::TextField::SlideNumber);
                spans.push(number);
            }
            "fld" => {
                if let Some(text) = child
                    .child("t")
                    .map(|t| t.text_content())
                    .filter(|text| !text.is_empty())
                {
                    spans.push(RichSpan::plain(text));
                }
            }
            "br" => spans.push(RichSpan::plain("\n")),
            _ => {}
        }
    }
    (spans, unsupported_math)
}

fn is_blank(paragraph: &[RichSpan]) -> bool {
    paragraph.iter().all(|s| s.text.trim().is_empty())
}

/// A bulleted paragraph before nesting.
struct RawBullet {
    level: usize,
    marker: BulletMarker,
    item: BulletItem,
}

impl RawBullet {
    fn new(
        props: &ParagraphProps,
        ppr: Option<&XmlNode>,
        marker: BulletMarker,
        spans: Vec<RichSpan>,
    ) -> Self {
        let auto = ppr.and_then(|p| p.child("buAutoNum"));
        let character = ppr
            .and_then(|p| p.child("buChar"))
            .and_then(|b| b.attr("char"));
        let nested = props.level > 0;
        Self {
            level: props.level.min(8),
            marker,
            item: BulletItem {
                spans,
                children: Vec::new(),
                value: None,
                nested_marker: nested.then_some(marker),
                nested_list_type: auto
                    .and_then(|a| a.attr("type"))
                    .map(OrderedListType::from_ooxml_autonum),
                nested_number: auto
                    .and_then(|a| a.attr("startAt"))
                    .and_then(|n| n.parse().ok()),
                nested_bullet_char: character
                    .filter(|c| !matches!(*c, "•" | "–"))
                    .map(str::to_owned),
                nested_indent_pt: None,
                nested_item_gap_pt: None,
            },
        }
    }
}

pub fn parse_text_body(
    tx_body: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
    rels: &HashMap<String, Relationship>,
    custom_show_names: &HashMap<usize, String>,
) -> ParsedTextBody {
    parse_text_body_inheriting(
        tx_body,
        theme,
        clr_map_ovr,
        rels,
        &ListBullets::default(),
        custom_show_names,
    )
}

/// Parse a text body whose paragraphs inherit `inherited` bullets (from the layout and master
/// placeholder) where neither they nor the body's own list style set one.
pub fn parse_text_body_inheriting(
    tx_body: &XmlNode,
    theme: &PptxTheme,
    clr_map_ovr: Option<&HashMap<String, String>>,
    rels: &HashMap<String, Relationship>,
    inherited: &ListBullets,
    custom_show_names: &HashMap<usize, String>,
) -> ParsedTextBody {
    let body = BodyProps::parse(tx_body);
    let own_bullets = list_bullets(tx_body.child("lstStyle"));
    let cx = RunContext {
        theme,
        clr_map_ovr,
        rels,
        custom_show_names,
    };
    let mut dominant = DominantStyle::default();
    let mut paragraphs: Vec<Vec<RichSpan>> = Vec::new();
    let mut raw_bullets: Vec<RawBullet> = Vec::new();
    let mut unsupported_math = false;

    for p in tx_body.children_named("p") {
        let mut props = ParagraphProps::parse(p.child("pPr"), &mut dominant);
        if p.child("pPr").and_then(bullet_spec).is_none() {
            let level = props.level.min(8);
            props.bullet = own_bullets[level].or(inherited[level]).flatten();
        }
        let (spans, lost_math) =
            parse_paragraph_spans(p, paragraphs.is_empty(), &mut dominant, &cx);
        unsupported_math |= lost_math;
        if let Some(marker) = props.bullet
            && !spans.is_empty()
        {
            raw_bullets.push(RawBullet::new(
                &props,
                p.child("pPr"),
                marker,
                spans.clone(),
            ));
        }
        paragraphs.push(spans);
    }

    drop_trailing_blank_paragraphs(&mut paragraphs);
    let display_math = matches!(paragraphs.as_slice(), [spans]
        if matches!(spans.as_slice(), [span] if span.math.is_some()
            && span.math_margin_top_pt == 0.0 && span.math_margin_bottom_pt == 0.0))
        && tx_body.child("p").is_some_and(|paragraph| {
            paragraph.children_elements().any(|child| {
                child.local_name != "AlternateContent" && crate::math::equation(child).is_some()
            })
        });

    let explicit_list = tx_body.children_named("p").any(|paragraph| {
        paragraph
            .child("pPr")
            .is_some_and(|props| props.attr("lvl").is_some())
    });
    let is_bullets =
        (explicit_list || paragraphs.len() > 1) && is_bullet_list(&raw_bullets, &paragraphs);
    let bullet_marker = raw_bullets
        .first()
        .map(|bullet| bullet.marker)
        .unwrap_or(BulletMarker::Bullet);
    let bullet_items = if is_bullets {
        build_bullet_tree(raw_bullets)
    } else {
        Vec::new()
    };
    let (list_type, list_start) = ordered_list_numbering(tx_body);
    let rtl = is_right_to_left(tx_body);
    let lang = first_non_default_lang(tx_body);
    ParsedTextBody {
        native_controls: native_controls::read(tx_body, is_bullets),
        paragraphs,
        display_math,
        unsupported_math,
        is_bullets,
        bullet_marker,
        list_type,
        list_start,
        bullet_items,
        rtl,
        lang,
        font_family: dominant.font_family,
        font_size_pt: dominant.font_size_pt,
        font_weight: dominant
            .bold
            .map(|b| if b { Weight::Bold } else { Weight::Regular }),
        italic: dominant.italic,
        color: dominant.color,
        text_align: dominant.align,
        vertical_align: body.vertical_align,
        line_height: dominant.line_height,
        line_height_pt: dominant.line_height_pt,
        letter_spacing_pt: dominant.letter_spacing_pt,
        padding_pt: body.padding_pt,
        wrap: body.wrap,
        autofit: body.autofit,
    }
}

/// Whether any paragraph is marked right-to-left.
fn is_right_to_left(tx_body: &XmlNode) -> bool {
    tx_body
        .children_named("p")
        .filter_map(|p| p.child("pPr"))
        .any(|ppr| ppr.attr("rtl").is_some_and(is_xml_true))
}

/// The first run language other than the default `en-US`.
fn first_non_default_lang(tx_body: &XmlNode) -> Option<String> {
    tx_body
        .children_named("p")
        .flat_map(|p| p.children_named("r"))
        .filter_map(|r| r.child("rPr"))
        .filter_map(|rpr| rpr.attr("lang"))
        .find(|l| !l.eq_ignore_ascii_case("en-US") && !l.trim().is_empty())
        .map(String::from)
}

/// Numbering style and start value of the first auto-numbered paragraph (decimal from 1 if none).
fn ordered_list_numbering(tx_body: &XmlNode) -> (OrderedListType, i32) {
    tx_body
        .children_named("p")
        .filter_map(|p| p.child("pPr"))
        .filter(|ppr| ppr.attr_i64("lvl").unwrap_or(0) == 0)
        .find_map(|ppr| ppr.child("buAutoNum"))
        .map_or((OrderedListType::Decimal, 1), |auto| {
            let lt = auto.attr("type").map_or(
                OrderedListType::Decimal,
                OrderedListType::from_ooxml_autonum,
            );
            let st = auto
                .attr("startAt")
                .and_then(|s| s.parse::<i32>().ok())
                .unwrap_or(1);
            (lt, st)
        })
}

/// PowerPoint adds trailing empty paragraphs for cursor placement.
fn drop_trailing_blank_paragraphs(paragraphs: &mut Vec<Vec<RichSpan>>) {
    while paragraphs.len() > 1 && paragraphs.last().is_some_and(|p| is_blank(p)) {
        paragraphs.pop();
    }
}

/// A body counts as a bullet list when at least half its non-empty paragraphs are bulleted.
fn is_bullet_list(raw_bullets: &[RawBullet], paragraphs: &[Vec<RichSpan>]) -> bool {
    let non_empty_para_count = paragraphs.iter().filter(|p| !is_blank(p)).count();
    !raw_bullets.is_empty() && raw_bullets.len() * 2 >= non_empty_para_count.max(1)
}

fn build_bullet_tree(items: Vec<RawBullet>) -> Vec<BulletItem> {
    fn insert(items: &mut Vec<BulletItem>, level: usize, item: BulletItem) {
        if level > 0
            && let Some(parent) = items.last_mut()
        {
            insert(&mut parent.children, level - 1, item);
        } else {
            items.push(item);
        }
    }

    let mut roots = Vec::new();
    for raw in items {
        insert(&mut roots, raw.level, raw.item);
    }
    roots
}
