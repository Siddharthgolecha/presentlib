//! CSS cascade, selector matching, `:root` variable expansion, and computed style resolution.

use std::collections::HashMap;

use presentlib_ir::units::{parse_length, parse_pt, parse_spacing};
use presentlib_ir::{
    Align, Color, Combinator, ComplexSelector, CompoundSelector, Deck, Declaration, Gradient,
    GradientStop, HAlign, Justify, Length, Node, NodeKind, PseudoClass, Shadow, Spacing,
    Stylesheet, Theme, Transition, VAlign, Weight,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    Solid(Color),
    Gradient(Gradient),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Display {
    Flex,
    Grid,
    Stack,
    Block,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexDirection {
    Row,
    Column,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    Relative,
    Absolute,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ComputedStyle {
    // Layout
    pub display: Display,
    pub flex_direction: FlexDirection,
    pub flex_wrap: bool,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub align_items: Align,
    pub justify_content: Justify,
    pub align_self: Option<Align>,
    pub row_gap: f32,
    pub column_gap: f32,
    pub grid_span: usize,

    // Box model
    pub width: Length,
    pub height: Length,
    pub min_width: Option<Length>,
    pub max_width: Option<Length>,
    pub min_height: Option<Length>,
    pub max_height: Option<Length>,
    pub padding: Spacing,
    pub margin: Spacing,
    pub position: Position,
    pub top: Option<Length>,
    pub right: Option<Length>,
    pub bottom: Option<Length>,
    pub left: Option<Length>,
    pub z_index: i32,

    // Visual
    pub background: Option<Background>,
    pub border_width: f32,
    pub border_color: Option<Color>,
    pub border_radius: f32,
    pub box_shadow: Option<Shadow>,
    pub opacity: f32,
    pub rotate_deg: f32,

    // Typography (inherited)
    pub color: Color,
    pub font_family: String,
    pub font_size: f32,
    pub font_weight: Weight,
    pub italic: bool,
    pub line_height: f32,
    pub text_align: HAlign,
    pub vertical_align: VAlign,
}

impl ComputedStyle {
    pub fn root_default(theme: &Theme) -> Self {
        let body = theme.text_styles.get("body");
        Self {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            align_items: Align::Stretch,
            justify_content: Justify::Start,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_span: 1,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            padding: Spacing::ZERO,
            margin: Spacing::ZERO,
            position: Position::Relative,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            background: None,
            border_width: 0.0,
            border_color: None,
            border_radius: 0.0,
            box_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            color: body.map(|b| b.color).unwrap_or(Color::BLACK),
            font_family: body
                .map(|b| b.font_family.clone())
                .unwrap_or_else(|| theme.body_font.clone()),
            font_size: body.map(|b| b.font_size).unwrap_or(14.0),
            font_weight: body.map(|b| b.weight).unwrap_or(Weight::Regular),
            italic: false,
            line_height: body.map(|b| b.line_height).unwrap_or(1.35),
            text_align: HAlign::Left,
            vertical_align: VAlign::Top,
        }
    }

    fn inherit_from(parent: &Self) -> Self {
        Self {
            display: Display::Block,
            flex_direction: FlexDirection::Column,
            flex_wrap: false,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            align_items: Align::Stretch,
            justify_content: Justify::Start,
            align_self: None,
            row_gap: 0.0,
            column_gap: 0.0,
            grid_span: 1,
            width: Length::Auto,
            height: Length::Auto,
            min_width: None,
            max_width: None,
            min_height: None,
            max_height: None,
            padding: Spacing::ZERO,
            margin: Spacing::ZERO,
            position: Position::Relative,
            top: None,
            right: None,
            bottom: None,
            left: None,
            z_index: 0,
            background: None,
            border_width: 0.0,
            border_color: None,
            border_radius: 0.0,
            box_shadow: None,
            opacity: 1.0,
            rotate_deg: 0.0,
            // Inherited typography
            color: parent.color,
            font_family: parent.font_family.clone(),
            font_size: parent.font_size,
            font_weight: parent.font_weight,
            italic: parent.italic,
            line_height: parent.line_height,
            text_align: parent.text_align,
            vertical_align: parent.vertical_align,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledNode {
    pub node: Node,
    pub style: ComputedStyle,
    pub children: Vec<StyledNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledSlide {
    pub name: Option<String>,
    pub notes: Option<String>,
    pub transition: Option<Transition>,
    pub root: StyledNode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyledDeck {
    pub title: Option<String>,
    pub theme: Theme,
    pub width_pt: f32,
    pub height_pt: f32,
    pub slides: Vec<StyledSlide>,
}

/// Resolve CSS stylesheets, theme tokens, inline styles, and HTML attributes across an entire deck.
pub fn style_deck(deck: &Deck) -> StyledDeck {
    let mut theme = Theme::by_name(&deck.theme);
    let mut vars: HashMap<String, String> = HashMap::new();
    for sheet in &deck.stylesheets {
        for (k, v) in &sheet.root_vars {
            vars.insert(k.clone(), v.clone());
        }
    }
    // Let CSS `:root` variables override theme fonts & palette colors everywhere
    theme.apply_css_vars(&vars);

    let root_default = ComputedStyle::root_default(&theme);
    let slides = deck
        .slides
        .iter()
        .map(|s| {
            let mut root = style_node(
                &s.root,
                &[],
                0,
                1,
                &root_default,
                &deck.stylesheets,
                &vars,
                &theme,
            );
            // Slide root defaults to theme background & full slide dimensions
            if root.style.background.is_none() {
                root.style.background = Some(Background::Solid(theme.background));
            }
            root.style.width = Length::Pt(deck.size.width_pt);
            root.style.height = Length::Pt(deck.size.height_pt);
            StyledSlide {
                name: s.name.clone(),
                notes: s.notes.clone(),
                transition: s.transition,
                root,
            }
        })
        .collect();

    StyledDeck {
        title: deck.title.clone(),
        theme,
        width_pt: deck.size.width_pt,
        height_pt: deck.size.height_pt,
        slides,
    }
}

#[derive(Clone, Copy)]
struct AncestorRef<'a> {
    node: &'a Node,
    sibling_index: usize,
    sibling_count: usize,
}

#[allow(clippy::too_many_arguments)]
fn style_node(
    node: &Node,
    ancestors: &[AncestorRef<'_>],
    sibling_index: usize,
    sibling_count: usize,
    parent_style: &ComputedStyle,
    stylesheets: &[Stylesheet],
    vars: &HashMap<String, String>,
    theme: &Theme,
) -> StyledNode {
    let mut style = ComputedStyle::inherit_from(parent_style);

    // 1. Tag / node-kind defaults
    apply_kind_defaults(node, &mut style, theme);

    // 2. Collect matching stylesheet declarations sorted by (important, specificity, sheet_idx, rule_order)
    let mut matched: Vec<(bool, (u32, u32, u32), usize, usize, &Declaration)> = Vec::new();
    for (sheet_idx, sheet) in stylesheets.iter().enumerate() {
        for rule in &sheet.rules {
            let mut best_spec: Option<(u32, u32, u32)> = None;
            for sel in &rule.selectors {
                if matches_complex(sel, node, ancestors, sibling_index, sibling_count) {
                    let spec = sel.specificity();
                    if best_spec.is_none_or(|b| spec > b) {
                        best_spec = Some(spec);
                    }
                }
            }
            if let Some(spec) = best_spec {
                for decl in &rule.declarations {
                    matched.push((decl.important, spec, sheet_idx, rule.order, decl));
                }
            }
        }
    }
    matched.sort_by_key(|(imp, spec, s_idx, order, _)| (*imp, *spec, *s_idx, *order));

    // Apply non-important rules, then HTML presentational attributes, then inline style, then !important rules
    for (imp, _, _, _, decl) in &matched {
        if !imp {
            let expanded = expand_vars(&decl.value, vars);
            apply_declaration(&decl.name, &expanded, &mut style, theme);
        }
    }

    // 3. HTML presentational attributes (e.g. gap="16pt", flex="1", align="center", bg="surface")
    apply_html_attrs(node, &mut style, vars, theme);

    // 4. Inline style="..."
    for decl in &node.inline_style {
        if !decl.important {
            let expanded = expand_vars(&decl.value, vars);
            apply_declaration(&decl.name, &expanded, &mut style, theme);
        }
    }
    for (imp, _, _, _, decl) in &matched {
        if *imp {
            let expanded = expand_vars(&decl.value, vars);
            apply_declaration(&decl.name, &expanded, &mut style, theme);
        }
    }
    for decl in &node.inline_style {
        if decl.important {
            let expanded = expand_vars(&decl.value, vars);
            apply_declaration(&decl.name, &expanded, &mut style, theme);
        }
    }

    // Recurse on children
    let mut next_ancestors = ancestors.to_vec();
    next_ancestors.push(AncestorRef {
        node,
        sibling_index,
        sibling_count,
    });
    let raw_children = node.children();
    let count = raw_children.len();
    let styled_children = raw_children
        .iter()
        .enumerate()
        .map(|(idx, child)| {
            style_node(
                child,
                &next_ancestors,
                idx,
                count,
                &style,
                stylesheets,
                vars,
                theme,
            )
        })
        .collect();

    StyledNode {
        node: node.clone(),
        style,
        children: styled_children,
    }
}

fn apply_kind_defaults(node: &Node, style: &mut ComputedStyle, theme: &Theme) {
    match &node.kind {
        NodeKind::Row { .. } => {
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Row;
            style.align_items = Align::Stretch;
        }
        NodeKind::Column { .. } => {
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Column;
            style.align_items = Align::Stretch;
        }
        NodeKind::Grid { .. } => {
            style.display = Display::Grid;
            style.align_items = Align::Stretch;
        }
        NodeKind::Stack { .. } => {
            style.display = Display::Stack;
        }
        NodeKind::Box { .. } => {
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Column;
        }
        NodeKind::Spacer => {
            style.flex_grow = 1.0;
        }
        NodeKind::Text { text_style, .. } => {
            if let Some(ts_name) = text_style
                && let Some(ts) = theme.text_styles.get(ts_name)
            {
                style.font_family = ts.font_family.clone();
                style.font_size = ts.font_size;
                style.font_weight = ts.weight;
                style.color = ts.color;
                style.line_height = ts.line_height;
            }
        }
        NodeKind::Divider { vertical, .. } => {
            if *vertical {
                style.height = Length::Percent(100.0);
            } else {
                style.width = Length::Percent(100.0);
            }
            if style.border_color.is_none() {
                style.border_color = theme.resolve_color("border");
            }
        }
        _ => {}
    }
}

fn apply_html_attrs(
    node: &Node,
    style: &mut ComputedStyle,
    vars: &HashMap<String, String>,
    theme: &Theme,
) {
    for (k, raw_v) in &node.attrs {
        let v = expand_vars(raw_v, vars);
        match k.as_str() {
            "width" => apply_declaration("width", &v, style, theme),
            "height" => apply_declaration("height", &v, style, theme),
            "flex" => apply_declaration("flex", &v, style, theme),
            "gap" => apply_declaration("gap", &v, style, theme),
            "row-gap" | "row_gap" => apply_declaration("row-gap", &v, style, theme),
            "column-gap" | "column_gap" => apply_declaration("column-gap", &v, style, theme),
            "padding" => apply_declaration("padding", &v, style, theme),
            "margin" => apply_declaration("margin", &v, style, theme),
            "align" | "align-items" => apply_declaration("align-items", &v, style, theme),
            "justify" | "justify-content" => apply_declaration("justify-content", &v, style, theme),
            "align-self" => apply_declaration("align-self", &v, style, theme),
            "bg" | "background" | "fill" => apply_declaration("background", &v, style, theme),
            "color" => apply_declaration("color", &v, style, theme),
            "size" | "font-size" => apply_declaration("font-size", &v, style, theme),
            "weight" | "font-weight" => apply_declaration("font-weight", &v, style, theme),
            "font" | "font-family" => apply_declaration("font-family", &v, style, theme),
            "text-align" => apply_declaration("text-align", &v, style, theme),
            "valign" | "vertical-align" => apply_declaration("vertical-align", &v, style, theme),
            "radius" | "border-radius" => apply_declaration("border-radius", &v, style, theme),
            "border" => apply_declaration("border", &v, style, theme),
            "border-color" | "line" => apply_declaration("border-color", &v, style, theme),
            "border-width" | "line-width" => apply_declaration("border-width", &v, style, theme),
            "opacity" => apply_declaration("opacity", &v, style, theme),
            "span" => {
                if let Ok(n) = v.trim().parse::<usize>() {
                    style.grid_span = n.max(1);
                }
            }
            "x" | "left" => {
                style.position = Position::Absolute;
                apply_declaration("left", &v, style, theme);
            }
            "y" | "top" => {
                style.position = Position::Absolute;
                apply_declaration("top", &v, style, theme);
            }
            _ => {}
        }
    }
}

fn apply_declaration(name: &str, value: &str, style: &mut ComputedStyle, theme: &Theme) {
    let v = value.trim();
    match name {
        "display" => match v.to_ascii_lowercase().as_str() {
            "flex" => style.display = Display::Flex,
            "grid" => style.display = Display::Grid,
            "stack" => style.display = Display::Stack,
            "block" => style.display = Display::Block,
            "none" => style.display = Display::None,
            _ => {}
        },
        "flex-direction" => match v.to_ascii_lowercase().as_str() {
            "row" => style.flex_direction = FlexDirection::Row,
            "column" => style.flex_direction = FlexDirection::Column,
            _ => {}
        },
        "flex-wrap" => {
            style.flex_wrap = v.eq_ignore_ascii_case("wrap");
        }
        "flex" => {
            if let Ok(n) = v.split_whitespace().next().unwrap_or("").parse::<f32>() {
                style.flex_grow = n;
            }
        }
        "flex-grow" => {
            if let Ok(n) = v.parse::<f32>() {
                style.flex_grow = n;
            }
        }
        "flex-shrink" => {
            if let Ok(n) = v.parse::<f32>() {
                style.flex_shrink = n;
            }
        }
        "align-items" => {
            if let Some(a) = parse_align(v) {
                style.align_items = a;
            }
        }
        "align-self" => {
            style.align_self = parse_align(v);
        }
        "justify-content" => {
            if let Some(j) = parse_justify(v) {
                style.justify_content = j;
            }
        }
        "gap" => {
            let parts: Vec<&str> = v.split_whitespace().collect();
            if parts.len() == 1 {
                if let Ok(pt) = parse_pt(parts[0]) {
                    style.row_gap = pt;
                    style.column_gap = pt;
                }
            } else if parts.len() >= 2
                && let (Ok(rg), Ok(cg)) = (parse_pt(parts[0]), parse_pt(parts[1]))
            {
                style.row_gap = rg;
                style.column_gap = cg;
            }
        }
        "row-gap" => {
            if let Ok(pt) = parse_pt(v) {
                style.row_gap = pt;
            }
        }
        "column-gap" => {
            if let Ok(pt) = parse_pt(v) {
                style.column_gap = pt;
            }
        }
        "width" => {
            if let Ok(l) = parse_length(v) {
                style.width = l;
            }
        }
        "height" => {
            if let Ok(l) = parse_length(v) {
                style.height = l;
            }
        }
        "min-width" => style.min_width = parse_length(v).ok(),
        "max-width" => style.max_width = parse_length(v).ok(),
        "min-height" => style.min_height = parse_length(v).ok(),
        "max-height" => style.max_height = parse_length(v).ok(),
        "padding" => {
            if let Ok(sp) = parse_spacing(v) {
                style.padding = sp;
            }
        }
        "padding-top" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.top = pt;
            }
        }
        "padding-right" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.right = pt;
            }
        }
        "padding-bottom" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.bottom = pt;
            }
        }
        "padding-left" => {
            if let Ok(pt) = parse_pt(v) {
                style.padding.left = pt;
            }
        }
        "margin" => {
            if let Ok(sp) = parse_spacing(v) {
                style.margin = sp;
            }
        }
        "position" => match v.to_ascii_lowercase().as_str() {
            "absolute" => style.position = Position::Absolute,
            "relative" => style.position = Position::Relative,
            _ => {}
        },
        "top" => style.top = parse_length(v).ok(),
        "right" => style.right = parse_length(v).ok(),
        "bottom" => style.bottom = parse_length(v).ok(),
        "left" => style.left = parse_length(v).ok(),
        "z-index" => {
            if let Ok(z) = v.parse::<i32>() {
                style.z_index = z;
            }
        }
        "background" | "background-color" => {
            if v.eq_ignore_ascii_case("none") || v.eq_ignore_ascii_case("transparent") {
                style.background = None;
            } else if let Some(grad) = parse_linear_gradient(v, theme) {
                style.background = Some(Background::Gradient(grad));
            } else if let Some(c) = theme.resolve_color(v) {
                style.background = Some(Background::Solid(c));
            }
        }
        "border" => {
            if v.eq_ignore_ascii_case("none") {
                style.border_width = 0.0;
                style.border_color = None;
            } else {
                for tok in v.split_whitespace() {
                    if let Ok(pt) = parse_pt(tok) {
                        style.border_width = pt;
                    } else if let Some(c) = theme.resolve_color(tok) {
                        style.border_color = Some(c);
                    }
                }
            }
        }
        "border-width" => {
            if let Ok(pt) = parse_pt(v) {
                style.border_width = pt;
            }
        }
        "border-color" => {
            if let Some(c) = theme.resolve_color(v) {
                style.border_color = Some(c);
                if style.border_width == 0.0 {
                    style.border_width = 1.0;
                }
            }
        }
        "border-radius" => {
            if let Ok(pt) = parse_pt(v) {
                style.border_radius = pt;
            }
        }
        "box-shadow" => {
            if v.eq_ignore_ascii_case("none") {
                style.box_shadow = None;
            } else if let Some(sh) = parse_shadow(v, theme) {
                style.box_shadow = Some(sh);
            }
        }
        "opacity" => {
            if let Ok(op) = v.parse::<f32>() {
                style.opacity = op.clamp(0.0, 1.0);
            }
        }
        "transform" => {
            if let Some(inner) = v
                .strip_prefix("rotate(")
                .and_then(|s| s.strip_suffix(')'))
                && let Ok(deg) = inner.trim().trim_end_matches("deg").parse::<f32>()
            {
                style.rotate_deg = deg;
            }
        }
        "color" => {
            if let Some(c) = theme.resolve_color(v) {
                style.color = c;
            }
        }
        "font-family" | "font" => {
            let primary = v.split(',').next().unwrap_or(v);
            style.font_family = theme.resolve_font(primary);
        }
        "font-size" => {
            if let Ok(pt) = parse_pt(v) {
                style.font_size = pt;
            }
        }
        "font-weight" => {
            if let Some(w) = Weight::parse(v) {
                style.font_weight = w;
            }
        }
        "font-style" => {
            style.italic = v.eq_ignore_ascii_case("italic");
        }
        "line-height" => {
            if let Ok(lh) = v.parse::<f32>() {
                style.line_height = lh;
            }
        }
        "text-align" => match v.to_ascii_lowercase().as_str() {
            "left" | "start" => style.text_align = HAlign::Left,
            "center" => style.text_align = HAlign::Center,
            "right" | "end" => style.text_align = HAlign::Right,
            "justify" => style.text_align = HAlign::Justify,
            _ => {}
        },
        "vertical-align" => match v.to_ascii_lowercase().as_str() {
            "top" => style.vertical_align = VAlign::Top,
            "middle" | "center" => style.vertical_align = VAlign::Middle,
            "bottom" => style.vertical_align = VAlign::Bottom,
            _ => {}
        },
        _ => {}
    }
}

fn parse_align(v: &str) -> Option<Align> {
    match v.trim().to_ascii_lowercase().as_str() {
        "start" | "flex-start" => Some(Align::Start),
        "center" => Some(Align::Center),
        "end" | "flex-end" => Some(Align::End),
        "stretch" => Some(Align::Stretch),
        "baseline" => Some(Align::Baseline),
        _ => None,
    }
}

fn parse_justify(v: &str) -> Option<Justify> {
    match v.trim().to_ascii_lowercase().as_str() {
        "start" | "flex-start" => Some(Justify::Start),
        "center" => Some(Justify::Center),
        "end" | "flex-end" => Some(Justify::End),
        "space-between" => Some(Justify::SpaceBetween),
        "space-around" => Some(Justify::SpaceAround),
        "space-evenly" => Some(Justify::SpaceEvenly),
        _ => None,
    }
}

fn parse_linear_gradient(v: &str, theme: &Theme) -> Option<Gradient> {
    let lower = v.trim();
    let inner = lower
        .strip_prefix("linear-gradient(")
        .and_then(|s| s.strip_suffix(')'))?;
    let parts: Vec<&str> = inner.split(',').map(|p| p.trim()).collect();
    if parts.len() < 2 {
        return None;
    }
    let mut angle = 180.0f32;
    let mut start_idx = 0;
    if let Some(deg_str) = parts[0].strip_suffix("deg")
        && let Ok(deg) = deg_str.trim().parse::<f32>()
    {
        angle = deg;
        start_idx = 1;
    } else if parts[0].eq_ignore_ascii_case("to right") {
        angle = 90.0;
        start_idx = 1;
    } else if parts[0].eq_ignore_ascii_case("to bottom") {
        angle = 180.0;
        start_idx = 1;
    } else if parts[0].eq_ignore_ascii_case("to top") {
        angle = 0.0;
        start_idx = 1;
    }

    let color_parts = &parts[start_idx..];
    if color_parts.len() < 2 {
        return None;
    }
    let mut stops = Vec::new();
    let last = (color_parts.len() - 1) as f32;
    for (idx, part) in color_parts.iter().enumerate() {
        let mut toks = part.split_whitespace();
        let color_tok = toks.next()?;
        let color = theme.resolve_color(color_tok)?;
        let pos = toks
            .next()
            .and_then(|p| p.strip_suffix('%'))
            .and_then(|n| n.parse::<f32>().ok())
            .map(|p| (p / 100.0).clamp(0.0, 1.0))
            .unwrap_or_else(|| idx as f32 / last);
        stops.push(GradientStop { color, pos });
    }
    Some(Gradient { angle, stops })
}

fn parse_shadow(v: &str, theme: &Theme) -> Option<Shadow> {
    let mut nums = Vec::new();
    let mut color = Color::rgba(0, 0, 0, 0.15);
    let mut i = 0;
    let chars: Vec<char> = v.chars().collect();
    let mut tokens = Vec::new();
    while i < chars.len() {
        while i < chars.len() && chars[i].is_whitespace() {
            i += 1;
        }
        if i >= chars.len() {
            break;
        }
        let start = i;
        let mut paren = 0usize;
        while i < chars.len() && (!chars[i].is_whitespace() || paren > 0) {
            if chars[i] == '(' {
                paren += 1;
            } else if chars[i] == ')' {
                paren = paren.saturating_sub(1);
            }
            i += 1;
        }
        tokens.push(chars[start..i].iter().collect::<String>());
    }
    for tok in tokens {
        if let Ok(pt) = parse_pt(&tok) {
            nums.push(pt);
        } else if let Some(c) = theme.resolve_color(&tok) {
            color = c;
        }
    }
    if nums.len() >= 2 {
        Some(Shadow {
            x: nums[0],
            y: nums[1],
            blur: nums.get(2).copied().unwrap_or(8.0),
            color,
        })
    } else {
        None
    }
}

fn expand_vars(input: &str, vars: &HashMap<String, String>) -> String {
    let mut out = input.to_string();
    for _ in 0..5 {
        let Some(start) = out.find("var(") else {
            break;
        };
        let rest = &out[start + 4..];
        let Some(end_rel) = rest.find(')') else {
            break;
        };
        let inner = &rest[..end_rel];
        let (var_name, fallback) = match inner.split_once(',') {
            Some((n, fb)) => (n.trim(), Some(fb.trim())),
            None => (inner.trim(), None),
        };
        let replacement = vars
            .get(var_name)
            .map(|s| s.as_str())
            .or(fallback)
            .unwrap_or("")
            .to_string();
        out.replace_range(start..start + 4 + end_rel + 1, &replacement);
    }
    out
}

fn matches_complex(
    sel: &ComplexSelector,
    node: &Node,
    ancestors: &[AncestorRef<'_>],
    sibling_index: usize,
    sibling_count: usize,
) -> bool {
    let mut chain: Vec<(Option<Combinator>, &CompoundSelector)> = Vec::new();
    chain.push((None, &sel.head));
    for (comb, comp) in &sel.rest {
        chain.push((Some(*comb), comp));
    }

    let last = chain.last().unwrap().1;
    if !matches_compound(last, node, sibling_index, sibling_count) {
        return false;
    }
    if chain.len() == 1 {
        return true;
    }

    matches_ancestors(&chain[..chain.len() - 1], chain.last().unwrap().0, ancestors)
}

fn matches_ancestors(
    remaining: &[(Option<Combinator>, &CompoundSelector)],
    combinator_to_child: Option<Combinator>,
    ancestors: &[AncestorRef<'_>],
) -> bool {
    if remaining.is_empty() {
        return true;
    }
    if ancestors.is_empty() {
        return false;
    }
    let (prev_comb, target) = remaining[remaining.len() - 1];
    match combinator_to_child.unwrap_or(Combinator::Descendant) {
        Combinator::Child => {
            let parent = ancestors[ancestors.len() - 1];
            matches_compound(
                target,
                parent.node,
                parent.sibling_index,
                parent.sibling_count,
            ) && matches_ancestors(
                &remaining[..remaining.len() - 1],
                prev_comb,
                &ancestors[..ancestors.len() - 1],
            )
        }
        Combinator::Descendant => {
            for idx in (0..ancestors.len()).rev() {
                let anc = ancestors[idx];
                if matches_compound(target, anc.node, anc.sibling_index, anc.sibling_count)
                    && matches_ancestors(&remaining[..remaining.len() - 1], prev_comb, &ancestors[..idx])
                {
                    return true;
                }
            }
            false
        }
    }
}

fn matches_compound(
    sel: &CompoundSelector,
    node: &Node,
    sibling_index: usize,
    sibling_count: usize,
) -> bool {
    if let Some(tag) = &sel.tag
        && tag != "*"
        && tag != &node.tag
    {
        return false;
    }
    if let Some(id) = &sel.id
        && node.id.as_deref() != Some(id.as_str())
    {
        return false;
    }
    for cls in &sel.classes {
        if !node.classes.iter().any(|c| c == cls) {
            return false;
        }
    }
    for pseudo in &sel.pseudos {
        match pseudo {
            PseudoClass::Root => return false,
            PseudoClass::FirstChild => {
                if sibling_index != 0 {
                    return false;
                }
            }
            PseudoClass::LastChild => {
                if sibling_index + 1 != sibling_count {
                    return false;
                }
            }
            PseudoClass::NthChild(n) => {
                if sibling_index + 1 != *n {
                    return false;
                }
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use presentlib_ir::{Declaration, NodeKind, Slide, StyleRule, Stylesheet};

    #[test]
    fn resolves_vars_and_specificity() {
        let mut sheet = Stylesheet::default();
        sheet
            .root_vars
            .insert("--brand".into(), "#0F62FE".into());
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    tag: Some("h1".into()),
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![Declaration {
                name: "color".into(),
                value: "#000000".into(),
                important: false,
            }],
            order: 0,
        });
        sheet.rules.push(StyleRule {
            selectors: vec![ComplexSelector {
                head: CompoundSelector {
                    classes: vec!["hero".into()],
                    ..Default::default()
                },
                rest: vec![],
            }],
            declarations: vec![Declaration {
                name: "color".into(),
                value: "var(--brand)".into(),
                important: false,
            }],
            order: 1,
        });

        let mut h1 = Node::new(
            "h1",
            NodeKind::Text {
                paragraphs: vec![],
                text_style: Some("h1".into()),
                wrap: true,
                autofit: false,
            },
        );
        h1.classes.push("hero".into());

        let slide = Slide {
            name: None,
            notes: None,
            transition: None,
            root: Node::new("slide", NodeKind::Column { children: vec![h1] }),
        };
        let deck = Deck {
            stylesheets: vec![sheet],
            slides: vec![slide],
            ..Default::default()
        };

        let styled = style_deck(&deck);
        let title_style = &styled.slides[0].root.children[0].style;
        assert_eq!(title_style.color, Color::rgb(15, 98, 254));
    }

    #[test]
    fn root_css_vars_override_theme_fonts_and_palette() {
        let mut sheet = Stylesheet::default();
        sheet.root_vars.insert("--font-heading".into(), "\"IBM Plex Sans\"".into());
        sheet.root_vars.insert("--font-body".into(), "\"Inter\"".into());
        sheet.root_vars.insert("--color-primary".into(), "#FF5500".into());
        sheet.root_vars.insert("--color-brand-mint".into(), "#00CC88".into());

        let deck = Deck {
            stylesheets: vec![sheet],
            slides: vec![Slide {
                name: None,
                notes: None,
                transition: None,
                root: Node::new("slide", NodeKind::Column { children: vec![] }),
            }],
            ..Default::default()
        };

        let styled = style_deck(&deck);
        assert_eq!(styled.theme.heading_font, "IBM Plex Sans");
        assert_eq!(styled.theme.body_font, "Inter");
        assert_eq!(styled.theme.resolve_color("primary"), Some(Color::rgb(255, 85, 0)));
        assert_eq!(
            styled.theme.resolve_color("var(--brand-mint)"),
            Some(Color::rgb(0, 204, 136))
        );
    }
}
