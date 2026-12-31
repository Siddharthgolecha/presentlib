use std::{collections::HashSet, path::Path};

use presentlib_ir::units::parse_pt;
use presentlib_ir::{
    AttributeOperator, AttributeSelector, Combinator, ComplexSelector, CompoundSelector,
    ContainerQuery, ContainerSizeTest, CssImport, Declaration, Diagnostic, DiagnosticLevel,
    FontFaceRule, GeneratedSide, MediaTest, PseudoClass, RelativeSelector, SourceSpan, StyleRule,
    StyleRuleSource, Stylesheet, SupportsCondition, Weight,
};

pub fn parse_stylesheet(input: &str) -> Stylesheet {
    parse_stylesheet_at(input, None, 1)
}

/// Parse a linked stylesheet relative to the source file, or an embedded sheet at its HTML line.
pub fn parse_stylesheet_at(input: &str, file: Option<&Path>, first_line: usize) -> Stylesheet {
    parse_stylesheet_with_origin(input, file, first_line, false)
}

pub(crate) fn parse_project_stylesheet(input: &str, file: &Path) -> Stylesheet {
    parse_stylesheet_with_origin(input, Some(file), 1, true)
}

fn parse_stylesheet_with_origin(
    input: &str,
    file: Option<&Path>,
    first_line: usize,
    project: bool,
) -> Stylesheet {
    let (cleaned, offsets) = strip_comments_with_offsets(input);
    let mut checkpoints = vec![(
        0,
        SourceSpan {
            line: first_line,
            col: 1,
        },
    )];
    for (offset, _) in input.char_indices() {
        let &(previous, mut position) = checkpoints.last().unwrap();
        if offset - previous >= 256 {
            advance_position(&mut position, &input[previous..offset]);
            checkpoints.push((offset, position));
        }
    }
    let mut parser = SheetParser {
        css: &cleaned,
        original: input,
        offsets: &offsets,
        base: file.and_then(|file| {
            let dir = file.parent()?;
            if project || presentlib_ir::security::is_virtual_asset(file) {
                return Some(dir.to_path_buf());
            }
            std::path::absolute(if dir.as_os_str().is_empty() {
                Path::new(".")
            } else {
                dir
            })
            .ok()
        }),
        checkpoints,
        registered_layers: HashSet::new(),
        sheet: Stylesheet {
            origin: file.map(|file| file.display().to_string()),
            ..Default::default()
        },
        saw_non_import_rule: false,
        anonymous_layer: 0,
    };
    parser.parse_rules(&cleaned, &[], &[], &[], &[]);
    parser.sheet
}

struct SheetParser<'a> {
    css: &'a str,
    original: &'a str,
    offsets: &'a [(usize, usize)],
    base: Option<std::path::PathBuf>,
    checkpoints: Vec<(usize, SourceSpan)>,
    registered_layers: HashSet<String>,
    sheet: Stylesheet,
    saw_non_import_rule: bool,
    anonymous_layer: usize,
}

impl SheetParser<'_> {
    fn parse_rules(
        &mut self,
        mut input: &str,
        media: &[Vec<Vec<MediaTest>>],
        layers: &[String],
        containers: &[ContainerQuery],
        supports: &[SupportsCondition],
    ) {
        if media.len() + layers.len() + containers.len() + supports.len() > 16 {
            self.notice(input, "CSS at-rule nesting exceeds the supported depth");
            return;
        }
        while !input.trim_start().is_empty() {
            input = input.trim_start();
            let Some((end, delimiter)) = prelude_end(input) else {
                self.notice(input, "incomplete CSS rule");
                break;
            };
            let prelude = input[..end].trim_end();
            if delimiter == ';' {
                if prelude
                    .get(..7)
                    .is_some_and(|keyword| keyword.eq_ignore_ascii_case("@import"))
                {
                    if !self.saw_non_import_rule {
                        if let Some((path, layer)) = parse_import(prelude[7..].trim()) {
                            if self.sheet.imports.len() < 64 {
                                if let Some(name) = &layer {
                                    self.register_layer(name);
                                }
                                self.sheet.imports.push(CssImport {
                                    path,
                                    span: self.span(input),
                                    preceding_layers: self.sheet.layer_order.len(),
                                    layer,
                                });
                            } else {
                                self.notice(input, "CSS stylesheet exceeds the import limit");
                            }
                        } else {
                            self.notice(input, format_args!("unsupported CSS @import `{prelude}`"));
                        }
                    } else {
                        self.notice(input, "CSS @import must precede other rules at the top level; @layer order statements may precede the first import");
                    }
                } else if prelude
                    .get(..6)
                    .is_some_and(|keyword| keyword.eq_ignore_ascii_case("@layer"))
                {
                    self.saw_non_import_rule |= !self.sheet.imports.is_empty();
                    if !self.parse_layer_order(prelude[6..].trim(), layers) {
                        self.saw_non_import_rule = true;
                        self.notice(input, format_args!("invalid CSS layer order `{prelude}`"));
                    }
                } else {
                    self.saw_non_import_rule = true;
                    self.notice(input, format_args!("unsupported CSS rule `{prelude}`"));
                }
                input = &input[end + 1..];
                continue;
            }
            let (block, rest) = take_block(input, end + 1);
            if prelude.starts_with('@') {
                self.saw_non_import_rule = true;
                self.parse_at_rule(input, prelude, block, media, layers, containers, supports);
            } else {
                self.saw_non_import_rule = true;
                let selectors = parse_selector_list(prelude);
                if selectors.is_empty() {
                    self.notice(
                        input,
                        format_args!("unsupported or invalid CSS selector `{prelude}`"),
                    );
                } else {
                    let mut declarations = Vec::new();
                    let mut audio_spans = Vec::new();
                    let mut previous = self.original_offset(input);
                    let mut position = self.span(input);
                    for (decl, at) in declarations_with_source(block) {
                        if matches!(
                            decl.name.strip_prefix("-presentlib-").unwrap_or(&decl.name),
                            "animation-sound"
                                | "transition-sound"
                                | "background-audio"
                                | "background-audio-slides"
                        ) {
                            let next = self.original_offset(at);
                            advance_position(&mut position, &self.original[previous..next]);
                            previous = next;
                            audio_spans.push((declarations.len(), position));
                        }
                        declarations.push(decl);
                    }
                    if let Some(base) = &self.base {
                        for decl in &mut declarations {
                            decl.value = resolve_urls(&decl.value, base);
                        }
                    }
                    let source = StyleRuleSource {
                        span: self.span(input),
                        audio_spans,
                        media: media.to_vec(),
                        container_queries: containers.to_vec(),
                        supports: supports.to_vec(),
                    };
                    self.add_rule(selectors, declarations, source, layers.last().cloned());
                }
            }
            input = &input[rest..];
        }
    }

    // Each nested CSS condition keeps its own ordered stack during recursion.
    #[allow(clippy::too_many_arguments)]
    fn parse_at_rule(
        &mut self,
        input: &str,
        prelude: &str,
        block: &str,
        media: &[Vec<Vec<MediaTest>>],
        layers: &[String],
        containers: &[ContainerQuery],
        supports: &[SupportsCondition],
    ) {
        let (keyword, argument) = prelude
            .split_once(char::is_whitespace)
            .unwrap_or((prelude, ""));
        if keyword.eq_ignore_ascii_case("@media") {
            if let Some(query) = parse_media(argument) {
                let mut nested = media.to_vec();
                nested.push(query);
                self.parse_rules(block, &nested, layers, containers, supports);
            } else {
                self.notice(
                    input,
                    format_args!("unsupported CSS media query `{argument}`"),
                );
            }
        } else if keyword.eq_ignore_ascii_case("@layer") {
            let mut nested = layers.to_vec();
            let name = if argument.trim().is_empty() {
                self.anonymous_layer += 1;
                format!("#anonymous-{}", self.anonymous_layer)
            } else if valid_layer_name(argument.trim()) {
                argument.trim().to_owned()
            } else {
                self.notice(input, format_args!("invalid CSS layer name `{argument}`"));
                return;
            };
            let full_name = if let Some(parent) = layers.last() {
                format!("{parent}.{name}")
            } else {
                name
            };
            if !layer_name_within_limits(&full_name) {
                self.notice(input, "CSS layer name exceeds the supported size or depth");
                return;
            }
            self.register_layer(&full_name);
            nested.push(full_name);
            self.parse_rules(block, media, &nested, containers, supports);
        } else if keyword.eq_ignore_ascii_case("@container") {
            if let Some(query) = parse_container_query(argument) {
                let mut nested = containers.to_vec();
                nested.push(query);
                self.parse_rules(block, media, layers, &nested, supports);
            } else {
                self.notice(
                    input,
                    format_args!("unsupported CSS container query `{argument}`"),
                );
            }
        } else if keyword.eq_ignore_ascii_case("@supports") {
            if let Some(condition) = parse_supports_condition(argument) {
                let mut nested = supports.to_vec();
                nested.push(condition);
                self.parse_rules(block, media, layers, containers, &nested);
            } else {
                self.notice(
                    input,
                    format_args!("unsupported CSS @supports condition `{argument}`"),
                );
            }
        } else if prelude.eq_ignore_ascii_case("@font-face")
            && media.is_empty()
            && containers.is_empty()
            && supports.is_empty()
        {
            if let Some(mut font) = parse_font_face(block) {
                if let Some(base) = &self.base {
                    font.src = resolve_path(&font.src, base);
                }
                self.sheet.font_faces.push(font);
            } else {
                self.notice(input, "invalid CSS @font-face rule");
            }
        } else {
            self.notice(input, format_args!("unsupported CSS at-rule `{keyword}`"));
        }
    }

    fn add_rule(
        &mut self,
        mut selectors: Vec<ComplexSelector>,
        declarations: Vec<Declaration>,
        source: StyleRuleSource,
        layer: Option<String>,
    ) {
        if declarations.is_empty() {
            return;
        }
        let order = self.sheet.sources.len();
        if selectors.iter().any(ComplexSelector::is_root) {
            let custom: Vec<_> = declarations
                .iter()
                .filter(|d| d.name.starts_with("--"))
                .cloned()
                .collect();
            if source.media.is_empty() && source.container_queries.is_empty() {
                for decl in &custom {
                    self.sheet
                        .root_vars
                        .insert(decl.name.clone(), decl.value.clone());
                }
            }
            self.sheet.root_rules.push(StyleRule {
                selectors: Vec::new(),
                declarations: custom,
                order,
                layer: layer.clone(),
            });
            let counters: Vec<_> = declarations
                .iter()
                .filter(|decl| matches!(decl.name.as_str(), "counter-reset" | "counter-increment"))
                .cloned()
                .collect();
            if !counters.is_empty() {
                self.sheet.rules.push(StyleRule {
                    selectors: selectors
                        .iter()
                        .filter(|selector| selector.is_root())
                        .cloned()
                        .collect(),
                    declarations: counters,
                    order,
                    layer: layer.clone(),
                });
            }
            selectors.retain(|sel| !sel.is_root());
        }
        self.sheet.sources.push(source);
        if !selectors.is_empty() {
            self.sheet.rules.push(StyleRule {
                selectors,
                declarations,
                order,
                layer,
            });
        }
    }

    fn parse_layer_order(&mut self, argument: &str, parents: &[String]) -> bool {
        let names = split_top_level(argument, ',');
        if names.is_empty() || names.iter().any(|name| !valid_layer_name(name.trim())) {
            return false;
        }
        let full_names: Vec<_> = names
            .into_iter()
            .map(|name| {
                if let Some(parent) = parents.last() {
                    format!("{parent}.{}", name.trim())
                } else {
                    name.trim().to_owned()
                }
            })
            .collect();
        if full_names
            .iter()
            .any(|name| !layer_name_within_limits(name))
        {
            return false;
        }
        for name in full_names {
            self.register_layer(&name);
        }
        true
    }

    fn register_layer(&mut self, name: &str) {
        let mut prefix = String::new();
        for segment in name.split('.') {
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(segment);
            if self.registered_layers.insert(prefix.clone()) {
                self.sheet.layer_order.push(prefix.clone());
            }
        }
    }

    fn original_offset(&self, slice: &str) -> usize {
        let offset = slice.as_ptr() as usize - self.css.as_ptr() as usize;
        let i = self.offsets.partition_point(|(clean, _)| *clean <= offset);
        self.offsets
            .get(i.wrapping_sub(1))
            .map_or(offset, |&(clean, original)| original + offset - clean)
    }

    fn span(&self, slice: &str) -> SourceSpan {
        let offset = self.original_offset(slice);
        let index = self
            .checkpoints
            .partition_point(|&(start, _)| start <= offset);
        let (start, mut position) = self.checkpoints[index - 1];
        advance_position(&mut position, &self.original[start..offset]);
        position
    }

    fn notice(&mut self, input: &str, message: impl std::fmt::Display) {
        let span = self.span(input);
        let message = if let Some(origin) = &self.sheet.origin {
            format!("{origin}: {message}")
        } else {
            message.to_string()
        };
        self.sheet.diagnostics.push(Diagnostic {
            level: DiagnosticLevel::Advisory,
            slide: None,
            node_id: None,
            span: Some(span),
            message,
        });
    }
}

fn prelude_end(value: &str) -> Option<(usize, char)> {
    let mut quote = None;
    let mut depth = 0usize;
    for (index, ch) in value.char_indices() {
        if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            '{' | ';' if depth == 0 => return Some((index, ch)),
            // An unclosed selector argument still ends at its block, allowing recovery.
            '{' if !value.starts_with('@') => return Some((index, ch)),
            _ => {}
        }
    }
    None
}

pub(crate) fn parse_media(input: &str) -> Option<Vec<Vec<MediaTest>>> {
    split_top_level(input, ',')
        .into_iter()
        .map(|branch| {
            let branch = branch.trim().to_ascii_lowercase();
            if branch == "all" || branch == "screen" {
                return Some(Vec::new());
            }
            let mut branch = branch.as_str();
            if let Some(rest) = branch
                .strip_prefix("screen")
                .or_else(|| branch.strip_prefix("all"))
            {
                branch = rest.trim_start().strip_prefix("and ")?.trim_start();
            }
            let mut tests = Vec::new();
            loop {
                let term = branch.strip_prefix('(')?;
                let (term, rest) = term.split_once(')')?;
                let (feature, value) = term.split_once(':')?;
                let value = value.trim();
                tests.push(match feature.trim() {
                    "min-width" => MediaTest::MinWidth(media_length(value)?),
                    "max-width" => MediaTest::MaxWidth(media_length(value)?),
                    "width" => MediaTest::Width(media_length(value)?),
                    "min-height" => MediaTest::MinHeight(media_length(value)?),
                    "max-height" => MediaTest::MaxHeight(media_length(value)?),
                    "height" => MediaTest::Height(media_length(value)?),
                    "orientation" if value == "portrait" => MediaTest::Portrait(true),
                    "orientation" if value == "landscape" => MediaTest::Portrait(false),
                    _ => return None,
                });
                if rest.trim().is_empty() {
                    return Some(tests);
                }
                branch = rest.trim_start().strip_prefix("and ")?.trim_start();
            }
        })
        .collect()
}

fn parse_container_query(input: &str) -> Option<ContainerQuery> {
    let input = input.trim();
    let (name, condition) = if input.starts_with('(') {
        (None, input)
    } else {
        let condition_at = input.find('(')?;
        let name = input[..condition_at].trim();
        if !valid_container_name(name) {
            return None;
        }
        (Some(name.to_owned()), input[condition_at..].trim())
    };

    let normalized = condition
        .to_ascii_lowercase()
        .replace("min-inline-size", "min-width")
        .replace("max-inline-size", "max-width")
        .replace("inline-size", "width")
        .replace("block-size", "height");
    let query = parse_media(&format!("screen and {normalized}"))?;
    let [branch] = query.as_slice() else {
        return None;
    };
    let tests = branch
        .iter()
        .map(|test| match test {
            MediaTest::MinWidth(value) => Some(ContainerSizeTest::MinWidth(*value)),
            MediaTest::MaxWidth(value) => Some(ContainerSizeTest::MaxWidth(*value)),
            MediaTest::Width(value) => Some(ContainerSizeTest::Width(*value)),
            MediaTest::MinHeight(value) => Some(ContainerSizeTest::MinHeight(*value)),
            MediaTest::MaxHeight(value) => Some(ContainerSizeTest::MaxHeight(*value)),
            MediaTest::Height(value) => Some(ContainerSizeTest::Height(*value)),
            _ => None,
        })
        .collect::<Option<Vec<_>>>()?;
    (!tests.is_empty()).then_some(ContainerQuery { name, tests })
}

fn valid_container_name(name: &str) -> bool {
    !name.eq_ignore_ascii_case("none")
        && !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
        && name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || matches!(ch, '_' | '-'))
}

fn parse_import(input: &str) -> Option<(String, Option<String>)> {
    let input = input.trim();
    let (path, rest) = if input
        .get(..4)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("url("))
    {
        let end = url_end(&input[4..])?;
        let path = input[4..end + 4].trim().trim_matches(['\'', '"']);
        (path, input[end + 5..].trim())
    } else {
        let quote = input.chars().next()?;
        if !matches!(quote, '\'' | '"') {
            return None;
        }
        let end = input[1..].find(quote)? + 1;
        (&input[1..end], input[end + 1..].trim())
    };
    let layer = if rest.is_empty() {
        None
    } else {
        if rest.len() < 7
            || !rest
                .get(..6)
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("layer("))
            || !rest.ends_with(')')
        {
            return None;
        }
        let name = rest.get(6..rest.len() - 1)?.trim();
        if !valid_layer_name(name) {
            return None;
        }
        Some(name.to_owned())
    };
    if path.is_empty()
        || path.contains(['\\', ':', '\0'])
        || Path::new(path).is_absolute()
        || path.starts_with('#')
    {
        return None;
    }
    Some((path.to_owned(), layer))
}

fn parse_supports_condition(input: &str) -> Option<SupportsCondition> {
    parse_supports_at_depth(input, 0)
}

fn parse_supports_at_depth(input: &str, depth: usize) -> Option<SupportsCondition> {
    if depth >= 32 {
        return None;
    }
    let input = input.trim();
    if let Some(parts) = split_supports_operator(input, "or") {
        return Some(SupportsCondition::Or(
            parts
                .into_iter()
                .map(|part| parse_supports_at_depth(part, depth + 1))
                .collect::<Option<_>>()?,
        ));
    }
    if let Some(parts) = split_supports_operator(input, "and") {
        return Some(SupportsCondition::And(
            parts
                .into_iter()
                .map(|part| parse_supports_at_depth(part, depth + 1))
                .collect::<Option<_>>()?,
        ));
    }
    if let Some(rest) = input.get(3..).filter(|rest| {
        input
            .get(..3)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("not"))
            && rest.chars().next().is_some_and(char::is_whitespace)
    }) {
        return Some(SupportsCondition::Not(Box::new(parse_supports_at_depth(
            rest.trim_start(),
            depth + 1,
        )?)));
    }
    let inner = input.strip_prefix('(')?.strip_suffix(')')?.trim();
    if let Some((property, value)) = inner.split_once(':') {
        let property = property.trim();
        let value = value.trim();
        if valid_css_property_name(property)
            && !value.is_empty()
            && !value.to_ascii_lowercase().ends_with("!important")
        {
            return Some(SupportsCondition::Declaration {
                property: property.to_ascii_lowercase(),
                value: value.to_owned(),
            });
        }
    }
    parse_supports_at_depth(inner, depth + 1)
}

fn split_supports_operator<'a>(input: &'a str, operator: &str) -> Option<Vec<&'a str>> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0usize;
    let mut quote = None;
    let bytes = input.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        let ch = input[index..].chars().next()?;
        if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
            index += ch.len_utf8();
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        let end = index + operator.len();
        if depth == 0
            && index > start
            && end < bytes.len()
            && bytes[index - 1].is_ascii_whitespace()
            && bytes[end].is_ascii_whitespace()
            && input[index..end].eq_ignore_ascii_case(operator)
        {
            parts.push(input[start..index].trim());
            start = end + 1;
            index = start;
            continue;
        }
        index += ch.len_utf8();
    }
    if parts.is_empty() {
        None
    } else {
        parts.push(input[start..].trim());
        parts.iter().all(|part| !part.is_empty()).then_some(parts)
    }
}

fn valid_css_property_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
        && name
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || matches!(ch, '-' | '_'))
}

fn layer_name_within_limits(name: &str) -> bool {
    name.len() <= 1024 && name.split('.').take(33).count() <= 32
}

fn valid_layer_name(name: &str) -> bool {
    layer_name_within_limits(name)
        && !name.is_empty()
        && name.split('.').all(|segment| {
            !segment.is_empty()
                && segment
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-'))
                && segment
                    .chars()
                    .next()
                    .is_some_and(|ch| ch.is_ascii_alphabetic() || matches!(ch, '_' | '-'))
        })
}

fn media_length(value: &str) -> Option<f32> {
    let points = parse_pt(value).ok()?;
    (points.is_finite() && points >= 0.0).then_some(points)
}

fn resolve_path(path: &str, base: &Path) -> String {
    if path.starts_with('#') || path.contains(':') || Path::new(path).is_absolute() {
        path.to_owned()
    } else {
        base.join(path).to_string_lossy().into_owned()
    }
}

fn resolve_urls(value: &str, base: &Path) -> String {
    let mut output = String::new();
    let mut cursor = 0;
    let mut iter = value.char_indices().peekable();
    let mut quote = None;
    let mut previous_ident = false;
    while let Some((i, ch)) = iter.next() {
        if let Some(end) = quote {
            if ch == '\\' {
                iter.next();
            } else if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if !previous_ident
            && value
                .get(i..i + 4)
                .is_some_and(|s| s.eq_ignore_ascii_case("url("))
            && let Some(end) = url_end(&value[i + 4..])
        {
            let end = i + 4 + end;
            let raw = value[i + 4..end].trim();
            let path = raw.trim_matches(['\'', '"']);
            if !path.is_empty() && !path.contains(['\\', '"']) {
                output.push_str(&value[cursor..i]);
                output.push_str("url(\"");
                output.push_str(&resolve_path(path, base));
                output.push_str("\")");
                cursor = end + 1;
                while iter.peek().is_some_and(|(position, _)| *position <= end) {
                    iter.next();
                }
                previous_ident = false;
                continue;
            }
        }
        previous_ident = is_ident_char(ch);
    }
    output.push_str(&value[cursor..]);
    output
}

fn url_end(rest: &str) -> Option<usize> {
    let mut chars = rest.char_indices();
    let mut quote = None;
    while let Some((i, ch)) = chars.next() {
        if ch == '\\' {
            chars.next();
        } else if let Some(end) = quote {
            if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
        } else if ch == ')' {
            return Some(i);
        }
    }
    None
}

/// Read a `{ ... }` body whose opening brace precedes `start`, honouring nested braces.
///
/// Returns the text between the braces and the index just past the closing brace (or the end of
/// input when the block is unterminated).
fn take_block(css: &str, start: usize) -> (&str, usize) {
    let mut depth = 1;
    let mut quote = None;
    let mut escape = false;
    for (index, ch) in css[start..].char_indices() {
        if let Some(end) = quote {
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if end == ch {
                quote = None;
            }
            continue;
        }
        match ch {
            '\'' | '"' => quote = Some(ch),
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return (&css[start..start + index], start + index + 1);
                }
            }
            _ => {}
        }
    }
    (&css[start..], css.len())
}

fn parse_font_face(block: &str) -> Option<FontFaceRule> {
    let decls = parse_declarations(block);
    let mut family: Option<String> = None;
    let mut src: Option<String> = None;
    let mut weight: Option<Weight> = None;
    let mut italic = false;
    let mut embed = true;

    for d in decls {
        match d.name.as_str() {
            "font-family" => {
                let clean = d.value.trim().trim_matches('"').trim_matches('\'').trim();
                if !clean.is_empty() {
                    family = Some(clean.to_string());
                }
            }
            "src" => {
                if let Some(u) = extract_css_url(&d.value) {
                    src = Some(u);
                }
            }
            "font-weight" => weight = Weight::parse(&d.value),
            "font-style" => {
                let lower = d.value.trim().to_ascii_lowercase();
                italic = lower == "italic" || lower == "oblique";
            }
            "font-embed" => {
                embed = !d.value.trim().eq_ignore_ascii_case("none");
            }
            _ => {}
        }
    }
    Some(FontFaceRule {
        family: family?,
        src: src?,
        weight,
        italic,
        embed,
    })
}

pub fn extract_css_url(raw: &str) -> Option<String> {
    let lower = raw.to_ascii_lowercase();
    let idx = lower.find("url(")?;
    let rest = &raw[idx + 4..];
    let end = url_end(rest)?;
    let inner = rest[..end]
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim();
    if inner.is_empty() {
        None
    } else {
        Some(inner.to_string())
    }
}

/// Parse semicolon-separated CSS declarations (also used for inline `style="..."`).
pub fn parse_declarations(block: &str) -> Vec<Declaration> {
    let cleaned = strip_comments(block);
    declarations_with_source(&cleaned)
        .map(|(declaration, _)| declaration)
        .collect()
}

fn advance_position(position: &mut SourceSpan, input: &str) {
    if let Some((before, last_line)) = input.rsplit_once('\n') {
        position.line += 1 + before.bytes().filter(|&byte| byte == b'\n').count();
        position.col = 1 + last_line.chars().count();
    } else {
        position.col += input.chars().count();
    }
}

fn declarations_with_source(block: &str) -> impl Iterator<Item = (Declaration, &str)> {
    split_top_level(block, ';')
        .into_iter()
        .filter_map(|raw_decl| {
            let decl = raw_decl.trim();
            let (name, val) = decl.split_once(':')?;
            let name = name.trim();
            let name = if name.starts_with("--") {
                name.to_string()
            } else {
                name.to_ascii_lowercase()
            };
            let mut value = val.trim().to_string();
            let mut important = false;
            if let Some(stripped) = value.strip_suffix("!important") {
                value = stripped.trim().to_string();
                important = true;
            }
            (!name.is_empty() && !value.is_empty()).then_some((
                Declaration {
                    name,
                    value,
                    important,
                },
                decl,
            ))
        })
}

fn parse_selector_list(input: &str) -> Vec<ComplexSelector> {
    parse_selector_group(input, 0, false).unwrap_or_default()
}

fn parse_selector_group(
    input: &str,
    depth: usize,
    forgiving: bool,
) -> Option<Vec<ComplexSelector>> {
    const MAX_SELECTOR_BRANCHES: usize = 32;
    let mut selectors = Vec::new();
    for raw in split_top_level(input, ',') {
        if depth > 0 && selectors.len() >= MAX_SELECTOR_BRANCHES {
            return (!forgiving).then_some(selectors).filter(|_| false);
        }
        match parse_complex_at_depth(raw.trim(), depth) {
            Some(selector) => selectors.push(selector),
            None if forgiving => {}
            None => return None,
        }
    }
    (!selectors.is_empty()).then_some(selectors)
}

#[cfg(test)]
fn parse_complex_selector(input: &str) -> Option<ComplexSelector> {
    parse_complex_at_depth(input, 0)
}

fn parse_complex_at_depth(input: &str, depth: usize) -> Option<ComplexSelector> {
    if depth >= 24 {
        return None;
    }
    let mut parts = tokenize_complex_selector(input)?.into_iter();
    let (_, head) = parts.next()?;
    let head = parse_compound_at_depth(head, depth)?;
    let rest: Vec<_> = parts
        .map(|(comb, raw)| Some((comb?, parse_compound_at_depth(raw, depth)?)))
        .collect::<Option<_>>()?;
    let generated = |selector: &CompoundSelector| {
        selector
            .pseudos
            .iter()
            .any(|pseudo| matches!(pseudo, PseudoClass::Generated(_)))
    };
    if !rest.is_empty()
        && (generated(&head)
            || rest[..rest.len() - 1]
                .iter()
                .any(|(_, selector)| generated(selector)))
    {
        return None;
    }
    Some(ComplexSelector { head, rest })
}

fn tokenize_complex_selector(input: &str) -> Option<Vec<(Option<Combinator>, &str)>> {
    const MAX_SELECTOR_SEGMENTS: usize = 32;
    let mut parts = Vec::new();
    let mut pending = None;
    let mut start = None;
    let mut closers = Vec::new();
    let mut quote = None;
    for (i, ch) in input.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        let explicit = match ch {
            '>' => Some(Combinator::Child),
            '+' => Some(Combinator::AdjacentSibling),
            '~' => Some(Combinator::GeneralSibling),
            _ => None,
        };
        if closers.is_empty() && (ch.is_ascii_whitespace() || explicit.is_some()) {
            if let Some(begin) = start.take() {
                if parts.len() >= MAX_SELECTOR_SEGMENTS {
                    return None;
                }
                parts.push((pending.take(), &input[begin..i]));
                pending = Some(Combinator::Descendant);
            }
            if let Some(comb) = explicit {
                if parts.is_empty() || pending != Some(Combinator::Descendant) {
                    return None;
                }
                pending = Some(comb);
            }
            continue;
        }
        start.get_or_insert(i);
        match ch {
            '"' | '\'' if !closers.is_empty() => quote = Some(ch),
            '(' => closers.push(')'),
            '[' => closers.push(']'),
            ')' | ']' if closers.pop() != Some(ch) => return None,
            _ => {}
        }
    }
    if quote.is_some() || !closers.is_empty() {
        return None;
    }
    if let Some(begin) = start {
        if parts.len() >= MAX_SELECTOR_SEGMENTS {
            return None;
        }
        parts.push((pending, &input[begin..]));
    } else if pending.is_some() && pending != Some(Combinator::Descendant) {
        return None;
    }
    Some(parts)
}

#[cfg(test)]
fn parse_compound_selector(input: &str) -> Option<CompoundSelector> {
    parse_compound_at_depth(input, 0)
}

fn parse_compound_at_depth(input: &str, depth: usize) -> Option<CompoundSelector> {
    let mut sel = CompoundSelector::default();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    match chars.first().copied()? {
        '*' => {
            sel.tag = Some("*".into());
            i += 1;
        }
        c if is_ident_char(c) => sel.tag = Some(take_ident(&chars, &mut i).to_ascii_lowercase()),
        _ => {}
    }
    while let Some(&ch) = chars.get(i) {
        i += 1;
        match ch {
            '.' | '#' => {
                let ident = take_ident(&chars, &mut i);
                if ident.is_empty() {
                    return None;
                }
                if ch == '.' {
                    sel.classes.push(ident);
                } else if sel.id.replace(ident).is_some() {
                    return None;
                }
            }
            ':' if chars.get(i) == Some(&':') => {
                i += 1;
                let name = take_ident(&chars, &mut i);
                if depth != 0 || i != chars.len() {
                    return None;
                }
                let side = match name.to_ascii_lowercase().as_str() {
                    "before" => GeneratedSide::Before,
                    "after" => GeneratedSide::After,
                    _ => return None,
                };
                sel.pseudos.push(PseudoClass::Generated(side));
            }
            ':' => {
                let name = take_ident(&chars, &mut i);
                let arg = if chars.get(i) == Some(&'(') {
                    Some(take_selector_argument(&chars, &mut i, '(', ')')?)
                } else {
                    None
                };
                sel.pseudos
                    .push(parse_pseudo_class(&name, arg.as_deref(), depth)?);
            }
            '[' => {
                i -= 1;
                let arg = take_selector_argument(&chars, &mut i, '[', ']')?;
                sel.pseudos
                    .push(PseudoClass::Attribute(parse_attribute(&arg)?));
            }
            _ => return None,
        }
    }
    Some(sel)
}

fn take_ident(chars: &[char], i: &mut usize) -> String {
    let start = *i;
    while chars.get(*i).is_some_and(|c| is_ident_char(*c)) {
        *i += 1;
    }
    chars[start..*i].iter().collect()
}

fn take_selector_argument(
    chars: &[char],
    i: &mut usize,
    open: char,
    close: char,
) -> Option<String> {
    *i += 1;
    let start = *i;
    let mut depth = 1;
    let mut quote = None;
    while let Some(&ch) = chars.get(*i) {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
        } else if matches!(ch, '"' | '\'') {
            quote = Some(ch);
        } else if ch == open {
            depth += 1;
        } else if ch == close {
            depth -= 1;
            if depth == 0 {
                let arg = chars[start..*i].iter().collect();
                *i += 1;
                return Some(arg);
            }
        }
        *i += 1;
    }
    None
}

fn parse_attribute(raw: &str) -> Option<AttributeSelector> {
    let raw = raw.trim();
    let name_end = raw.find(|c| !is_ident_char(c)).unwrap_or(raw.len());
    if name_end == 0 {
        return None;
    }
    let mut selector = AttributeSelector {
        name: raw[..name_end].to_ascii_lowercase(),
        comparison: None,
        ascii_insensitive: false,
    };
    let rest = raw[name_end..].trim_start();
    if rest.is_empty() {
        return Some(selector);
    }
    let (operator, rest) = [
        ("=", AttributeOperator::Equals),
        ("~=", AttributeOperator::Includes),
        ("|=", AttributeOperator::DashMatch),
        ("^=", AttributeOperator::Prefix),
        ("$=", AttributeOperator::Suffix),
        ("*=", AttributeOperator::Substring),
    ]
    .into_iter()
    .find_map(|(token, op)| {
        rest.strip_prefix(token)
            .map(|value| (op, value.trim_start()))
    })?;
    let (value, flag) = match rest.chars().next()? {
        q @ ('"' | '\'') => {
            let end = rest[1..].find(q)? + 1;
            (&rest[1..end], rest[end + 1..].trim())
        }
        _ => {
            let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
            let value = &rest[..end];
            if !value.chars().all(is_ident_char) {
                return None;
            }
            (value, rest[end..].trim())
        }
    };
    if flag.eq_ignore_ascii_case("i") {
        selector.ascii_insensitive = true;
    } else if !flag.is_empty() && !flag.eq_ignore_ascii_case("s") {
        return None;
    }
    selector.comparison = Some((operator, value.into()));
    Some(selector)
}

fn parse_pseudo_class(name: &str, arg: Option<&str>, depth: usize) -> Option<PseudoClass> {
    match (name.to_ascii_lowercase().as_str(), arg) {
        ("root", None) => Some(PseudoClass::Root),
        ("first-child", None) => Some(PseudoClass::FirstChild),
        ("last-child", None) => Some(PseudoClass::LastChild),
        ("checked", None) => Some(PseudoClass::Checked),
        ("link", None) => Some(PseudoClass::Link),
        ("dir", Some(raw)) => presentlib_ir::TextDir::parse(raw).map(PseudoClass::Dir),
        ("lang", Some(raw)) => {
            let lang = raw.trim().trim_matches('"').trim_matches('\'').trim();
            (!lang.is_empty()).then(|| PseudoClass::Lang(lang.to_ascii_lowercase()))
        }
        ("nth-child", Some(raw)) if raw.trim().parse::<usize>().is_ok() => {
            Some(PseudoClass::NthChild(raw.trim().parse().ok()?))
        }
        (kind @ ("nth-child" | "nth-last-child"), Some(raw)) => {
            let (step, offset) = parse_nth(raw)?;
            Some(PseudoClass::NthFormula {
                step,
                offset,
                from_end: kind == "nth-last-child",
            })
        }
        ("is", Some(raw)) => Some(PseudoClass::Is(parse_selector_group(raw, depth + 1, true)?)),
        ("not", Some(raw)) => Some(PseudoClass::Not(parse_selector_group(
            raw,
            depth + 1,
            false,
        )?)),
        ("where", Some(raw)) => Some(PseudoClass::Where(parse_selector_group(
            raw,
            depth + 1,
            true,
        )?)),
        ("has", Some(raw)) if depth == 0 => Some(PseudoClass::Has(parse_relative_selector_group(
            raw,
            depth + 1,
        )?)),
        _ => None,
    }
}

fn parse_relative_selector_group(input: &str, depth: usize) -> Option<Vec<RelativeSelector>> {
    const MAX_RELATIVE_BRANCHES: usize = 32;
    let mut selectors = Vec::new();
    for raw in split_top_level(input, ',') {
        if selectors.len() >= MAX_RELATIVE_BRANCHES {
            return None;
        }
        let raw = raw.trim();
        let (combinator, selector) = match raw.chars().next()? {
            '>' => (Combinator::Child, raw[1..].trim_start()),
            '+' => (Combinator::AdjacentSibling, raw[1..].trim_start()),
            '~' => (Combinator::GeneralSibling, raw[1..].trim_start()),
            _ => (Combinator::Descendant, raw),
        };
        if selector.is_empty() {
            return None;
        }
        selectors.push(RelativeSelector {
            combinator,
            selector: parse_complex_at_depth(selector, depth)?,
        });
    }
    (!selectors.is_empty()).then_some(selectors)
}

fn parse_nth(raw: &str) -> Option<(i32, i32)> {
    let raw = raw.trim().to_ascii_lowercase();
    match raw.as_str() {
        "odd" => return Some((2, 1)),
        "even" => return Some((2, 0)),
        _ => {}
    }
    let Some((step, offset)) = raw.split_once('n') else {
        return Some((0, raw.parse().ok()?));
    };
    let step = match step {
        "" | "+" => 1,
        "-" => -1,
        value => value.parse().ok()?,
    };
    let offset = offset.trim();
    if offset.is_empty() {
        return Some((step, 0));
    }
    let sign = match offset.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits = offset[1..].trim();
    if !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((step, digits.parse::<i32>().ok()?.checked_mul(sign)?))
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

fn strip_comments(input: &str) -> String {
    strip_comments_with_offsets(input).0
}

fn strip_comments_with_offsets(input: &str) -> (String, Vec<(usize, usize)>) {
    let mut out = String::with_capacity(input.len());
    let mut offsets = Vec::new();
    let mut chars = input.char_indices().peekable();
    let mut quote = None;
    while let Some((_, ch)) = chars.next() {
        if let Some(end) = quote {
            out.push(ch);
            if ch == '\\' {
                if let Some((_, escaped)) = chars.next() {
                    out.push(escaped);
                }
            } else if ch == end {
                quote = None;
            }
        } else if matches!(ch, '\'' | '"') {
            quote = Some(ch);
            out.push(ch);
        } else if ch == '/' && chars.peek().is_some_and(|(_, next)| *next == '*') {
            let Some((_, star)) = chars.next() else { break };
            debug_assert_eq!(star, '*');
            while let Some((_, comment)) = chars.next() {
                if comment == '*' && chars.peek().is_some_and(|(_, next)| *next == '/') {
                    chars.next();
                    break;
                }
            }
            let previous = out.chars().next_back();
            let next = chars.peek().map(|(_, next)| *next);
            if previous.is_some_and(|c| is_ident_char(c) || c == '#')
                && next.is_some_and(is_ident_char)
            {
                // An intervening comment terminates the token. Do not join two identifiers.
                out.push('\u{1}');
            }
            offsets.push((
                out.len(),
                chars.peek().map_or(input.len(), |(offset, _)| *offset),
            ));
        } else {
            out.push(ch);
        }
    }
    (out, offsets)
}

fn split_top_level(input: &str, sep: char) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut paren = 0usize;
    let mut quote: Option<char> = None;

    for (idx, ch) in input.char_indices() {
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            '(' => paren += 1,
            ')' => paren = paren.saturating_sub(1),
            c if c == sep && paren == 0 => {
                out.push(&input[start..idx]);
                start = idx + ch.len_utf8();
            }
            _ => {}
        }
    }
    out.push(&input[start..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_root_vars_and_rules() {
        let css = r#"
            /* comment */
            :root {
                --accent: #0F62FE;
                --pad: 20pt;
            }
            slide > .header h1.title {
                font-size: 36pt;
                color: var(--accent) !important;
            }
        "#;
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.root_vars.get("--accent").unwrap(), "#0F62FE");
        assert_eq!(sheet.rules.len(), 1);
        let rule = &sheet.rules[0];
        assert_eq!(rule.selectors[0].head.tag.as_deref(), Some("slide"));
        assert_eq!(rule.selectors[0].rest.len(), 2);
        assert_eq!(rule.selectors[0].rest[0].0, Combinator::Child);
        assert_eq!(rule.selectors[0].rest[1].0, Combinator::Descendant);
        assert_eq!(rule.declarations.len(), 2);
        assert!(rule.declarations[1].important);
    }

    #[test]
    fn parses_local_imports_and_layer_order() {
        let sheet = parse_stylesheet(
            "@import url('theme/base.css'); @layer reset, theme; @layer theme { .title { color: red } }",
        );
        assert_eq!(sheet.imports.len(), 1);
        assert_eq!(sheet.imports[0].path, "theme/base.css");
        assert_eq!(sheet.imports[0].layer, None);
        assert_eq!(sheet.layer_order, ["reset", "theme"]);
        assert_eq!(sheet.rules[0].layer.as_deref(), Some("theme"));
        assert!(sheet.diagnostics.is_empty());
    }

    #[test]
    fn source_positions_cross_utf8_checkpoints_and_comments() {
        let prefix = format!("/*{}*/", "é".repeat(200));
        let css = format!("{prefix} p {{ color: red; }}\n div {{ color: blue; }}");
        let sheet = parse_stylesheet_at(&css, None, 3);
        assert_eq!(sheet.sources[0].span, SourceSpan { line: 3, col: 206 });
        assert_eq!(sheet.sources[1].span, SourceSpan { line: 4, col: 2 });
    }

    #[test]
    fn layer_order_accepts_only_bounded_names() {
        let name = ["layer"; 33].join(".");
        let sheet = parse_stylesheet(&format!("@layer {name}; @layer theme;"));
        assert_eq!(sheet.layer_order, ["theme"]);
        assert_eq!(sheet.diagnostics.len(), 1);
    }

    #[test]
    fn supports_conditions_have_a_nesting_ceiling() {
        let condition = |depth| format!("{}(display: grid)", "not ".repeat(depth));
        assert!(parse_supports_condition(&condition(31)).is_some());
        assert!(parse_supports_condition(&condition(32)).is_none());
    }

    #[test]
    fn parses_supports_declaration_conditions_with_boolean_operators() {
        let sheet = parse_stylesheet(
            "@supports not (display: masonry) and ((display: grid) or (--accent: blue)) { .title { color: red } }",
        );

        assert!(sheet.diagnostics.is_empty(), "{:?}", sheet.diagnostics);
        assert_eq!(sheet.rules.len(), 1);
        assert_eq!(
            sheet.sources[0].supports,
            [SupportsCondition::And(vec![
                SupportsCondition::Not(Box::new(SupportsCondition::Declaration {
                    property: "display".into(),
                    value: "masonry".into(),
                })),
                SupportsCondition::Or(vec![
                    SupportsCondition::Declaration {
                        property: "display".into(),
                        value: "grid".into(),
                    },
                    SupportsCondition::Declaration {
                        property: "--accent".into(),
                        value: "blue".into(),
                    },
                ]),
            ])]
        );
    }

    #[test]
    fn parses_named_import_layers_and_rejects_other_modifiers() {
        let sheet = parse_stylesheet(
            "@import 'theme.css' LaYeR(theme); @import url('base.css') layer(reset.colors);",
        );
        assert_eq!(sheet.imports.len(), 2);
        assert_eq!(sheet.imports[0].layer.as_deref(), Some("theme"));
        assert_eq!(sheet.imports[1].layer.as_deref(), Some("reset.colors"));
        assert_eq!(sheet.layer_order, ["theme", "reset", "reset.colors"]);
        assert!(sheet.diagnostics.is_empty());

        let invalid = parse_stylesheet("@import 'theme.css' layer(theme) screen;");
        assert!(invalid.imports.is_empty());
        assert_eq!(invalid.diagnostics.len(), 1);
    }

    #[test]
    fn parses_named_and_unnamed_inline_size_container_queries() {
        let sheet = parse_stylesheet(
            "@container card (min-inline-size: 300px) and (max-width: 600pt) { .wide { color: red } }\
             @container (width: 400pt) { .exact { color: blue } }",
        );

        assert_eq!(sheet.rules.len(), 2);
        assert_eq!(
            sheet.sources[0].container_queries[0].name.as_deref(),
            Some("card")
        );
        assert_eq!(
            sheet.sources[0].container_queries[0].tests,
            [
                ContainerSizeTest::MinWidth(225.0),
                ContainerSizeTest::MaxWidth(600.0)
            ]
        );
        assert_eq!(sheet.sources[1].container_queries[0].name, None);
        assert_eq!(
            sheet.sources[1].container_queries[0].tests,
            [ContainerSizeTest::Width(400.0)]
        );
        assert!(sheet.diagnostics.is_empty());
    }

    #[test]
    fn rejects_unsupported_container_query_features() {
        let sheet = parse_stylesheet(
            "@container (orientation: landscape) { .x { color: red } }\
             @container none (min-width: 300pt) { .y { color: blue } }",
        );

        assert!(sheet.rules.is_empty());
        assert_eq!(sheet.diagnostics.len(), 2);
        assert!(sheet.diagnostics.iter().all(|diagnostic| {
            diagnostic
                .message
                .contains("unsupported CSS container query")
        }));
    }

    #[test]
    fn rejects_nonlocal_or_late_imports() {
        let sheet = parse_stylesheet(".title { color: red } @import 'https://example.test/a.css';");
        assert!(sheet.imports.is_empty());
        assert_eq!(sheet.diagnostics.len(), 1);
        assert!(sheet.diagnostics[0].message.contains("must precede"));
        for css in [
            "@layer theme {} @import 'theme.css';",
            "@container (width: 100pt) { @import 'theme.css'; }",
            "@import 'https://example.test/a.css';",
        ] {
            let sheet = parse_stylesheet(css);
            assert!(sheet.imports.is_empty(), "{css}");
            assert_eq!(sheet.diagnostics.len(), 1, "{css}");
        }
        let sheet = parse_stylesheet("@import 'base.css'; @layer theme; @import 'theme.css';");
        assert_eq!(sheet.imports.len(), 1);
        assert_eq!(sheet.imports[0].path, "base.css");
        assert_eq!(sheet.diagnostics.len(), 1);
    }

    #[test]
    fn parses_font_face_rules() {
        let css = r#"
            @font-face {
                font-family: "Brand Sans";
                src: url("fonts/BrandSans-Bold.ttf") format("truetype");
                font-weight: bold;
                font-style: italic;
            }
            @font-face {
                font-family: 'Local Only';
                src: url('fonts/Local.otf');
                font-embed: none;
            }
        "#;
        let sheet = parse_stylesheet(css);
        assert_eq!(sheet.font_faces.len(), 2);
        assert_eq!(sheet.font_faces[0].family, "Brand Sans");
        assert_eq!(sheet.font_faces[0].src, "fonts/BrandSans-Bold.ttf");
        assert_eq!(sheet.font_faces[0].weight, Some(Weight::Bold));
        assert!(sheet.font_faces[0].italic);
        assert!(sheet.font_faces[0].embed);

        assert_eq!(sheet.font_faces[1].family, "Local Only");
        assert!(!sheet.font_faces[1].embed);
    }

    #[test]
    fn take_block_handles_nesting_and_unterminated_input() {
        assert_eq!(take_block("a{b}c", 2), ("b", 4));
        assert_eq!(take_block("x{a{b}c}d", 2), ("a{b}c", 8));
        assert_eq!(take_block("x{abc", 2), ("abc", 5));
    }

    fn compound(
        tag: Option<&str>,
        id: Option<&str>,
        classes: &[&str],
        pseudos: Vec<PseudoClass>,
    ) -> CompoundSelector {
        CompoundSelector {
            tag: tag.map(str::to_string),
            id: id.map(str::to_string),
            classes: classes.iter().map(|c| c.to_string()).collect(),
            pseudos,
        }
    }

    fn only_tag(tag: &str) -> CompoundSelector {
        compound(Some(tag), None, &[], vec![])
    }

    #[test]
    fn compound_selector_parses_tag_class_and_id() {
        assert_eq!(
            parse_compound_selector("H1.title.big#main"),
            Some(compound(
                Some("h1"),
                Some("main"),
                &["title", "big"],
                vec![]
            ))
        );
        assert_eq!(
            parse_compound_selector(".cls"),
            Some(compound(None, None, &["cls"], vec![]))
        );
        assert_eq!(
            parse_compound_selector("#id"),
            Some(compound(None, Some("id"), &[], vec![]))
        );
    }

    #[test]
    fn compound_selector_parses_universal_selector() {
        assert_eq!(parse_compound_selector("*"), Some(only_tag("*")));
    }

    #[test]
    fn compound_selector_parses_pseudo_classes() {
        assert_eq!(
            parse_compound_selector(":root"),
            Some(compound(None, None, &[], vec![PseudoClass::Root]))
        );
        assert_eq!(
            parse_compound_selector("li:first-child"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::FirstChild]
            ))
        );
        assert_eq!(
            parse_compound_selector("li:LAST-child"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::LastChild]
            ))
        );
        assert_eq!(
            parse_compound_selector("li:nth-child(2)"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::NthChild(2)]
            ))
        );
        assert_eq!(
            parse_compound_selector("li:nth-child( 3 )"),
            Some(compound(
                Some("li"),
                None,
                &[],
                vec![PseudoClass::NthChild(3)]
            ))
        );
    }

    #[test]
    fn unsupported_syntax_cannot_weaken_a_selector() {
        for selector in [
            ":hover",
            "a:hover",
            "a::marker",
            "a:nth-child",
            "a:nth-child(2",
            ".",
            "#",
            "",
        ] {
            assert_eq!(parse_compound_selector(selector), None, "{selector}");
        }
        assert!(parse_selector_list(".good, .bad:hover").is_empty());
    }

    #[test]
    fn complex_selector_parses_descendant_and_child_combinators() {
        let descendant = parse_complex_selector("section p").unwrap();
        assert_eq!(descendant.head, only_tag("section"));
        assert_eq!(
            descendant.rest,
            vec![(Combinator::Descendant, only_tag("p"))]
        );

        let child = parse_complex_selector("section>p").unwrap();
        assert_eq!(child.head, only_tag("section"));
        assert_eq!(child.rest, vec![(Combinator::Child, only_tag("p"))]);

        let spaced = parse_complex_selector("a  >  b c").unwrap();
        assert_eq!(spaced.head, only_tag("a"));
        assert_eq!(
            spaced.rest,
            vec![
                (Combinator::Child, only_tag("b")),
                (Combinator::Descendant, only_tag("c")),
            ]
        );
    }

    #[test]
    fn complex_selector_keeps_whitespace_and_combinators_inside_parens() {
        let spaced_arg = parse_complex_selector("li:nth-child( 2 ) a").unwrap();
        assert_eq!(
            spaced_arg.head,
            compound(Some("li"), None, &[], vec![PseudoClass::NthChild(2)])
        );
        assert_eq!(
            spaced_arg.rest,
            vec![(Combinator::Descendant, only_tag("a"))]
        );

        assert!(parse_complex_selector("li:nth-child(2 > 3) a").is_none());
        assert!(parse_complex_selector("li:not([title='a > b'], .example) + p").is_some());
    }

    #[test]
    fn complex_selector_rejects_empty_and_combinator_only_input() {
        assert_eq!(parse_complex_selector(""), None);
        assert_eq!(parse_complex_selector(">"), None);
        assert_eq!(parse_complex_selector("a > :hover"), None);
    }

    #[test]
    fn selector_list_splits_on_top_level_commas() {
        let list = parse_selector_list("h1, .a > b:nth-child(2), :root");
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].head, only_tag("h1"));
        assert_eq!(list[1].head, compound(None, None, &["a"], vec![]));
        assert_eq!(
            list[1].rest,
            vec![(
                Combinator::Child,
                compound(Some("b"), None, &[], vec![PseudoClass::NthChild(2)])
            )]
        );
        assert!(list[2].is_root());
    }

    #[test]
    fn has_parses_relative_child_descendant_and_sibling_selectors() {
        let selector =
            parse_compound_selector(".card:has(> .figure, .warning, + .next, ~ .later .detail)")
                .unwrap();
        let [PseudoClass::Has(relative)] = selector.pseudos.as_slice() else {
            panic!("expected :has()");
        };
        assert_eq!(relative.len(), 4);
        assert_eq!(relative[0].combinator, Combinator::Child);
        assert_eq!(relative[1].combinator, Combinator::Descendant);
        assert_eq!(relative[2].combinator, Combinator::AdjacentSibling);
        assert_eq!(relative[3].combinator, Combinator::GeneralSibling);
        assert_eq!(relative[3].selector.rest.len(), 1);
        assert_eq!(relative[3].selector.rest[0].0, Combinator::Descendant);
    }

    #[test]
    fn has_uses_the_most_specific_relative_selector() {
        let selector = parse_compound_selector(".card:has(> #hero .detail, .warning)").unwrap();
        assert_eq!(selector.specificity(), (1, 2, 0));
    }

    #[test]
    fn has_rejects_unsupported_relative_forms_with_a_diagnostic() {
        for selector in [
            ".card:has()",
            ".card:has(> )",
            ".card:has(.good, :hover)",
            ".card:has(:has(.nested))",
        ] {
            assert!(parse_selector_list(selector).is_empty(), "{selector}");
        }
        let sheet = parse_stylesheet(".card:has(:hover) { color: red; }");
        assert!(sheet.rules.is_empty());
        assert!(sheet.diagnostics.iter().any(|diagnostic| {
            diagnostic
                .message
                .contains("unsupported or invalid CSS selector")
        }));
    }
}
