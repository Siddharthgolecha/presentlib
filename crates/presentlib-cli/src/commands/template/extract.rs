//! `presentlib template extract-slide`: one of the template's own slides as starter HTML.
//!
//! The slide is decompiled, then normalized against its layout so it inherits what the
//! template supplies: placeholder frames, sizes, faces and colours equal to the layout's are
//! dropped, theme colours and fonts become tokens, and a free text box on a placeholder frame
//! is bound to it. What cannot be normalized is listed in a comment for the writer to resolve.

use std::collections::{BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;
use presentlib_ir::{Color, TemplatePackage, TemplatePlaceholder, TemplateSlideLayout};

use super::brief::{Brief, fmt_pt};
use crate::pipeline::CliResult;

#[derive(Args)]
pub(crate) struct ExtractArgs {
    /// The corporate .potx or .pptx template
    template: PathBuf,
    /// The sample slide's number, as `template inspect` lists it
    slide: usize,
    /// Directory for slide-NN.html, slide-NN.css, its assets and a preview, relative to the deck
    /// that will use it
    #[arg(short, long, default_value = "template/samples")]
    out: PathBuf,
    /// Skip the preview
    #[arg(long)]
    no_preview: bool,
}

pub(crate) fn run(args: ExtractArgs) -> CliResult<ExitCode> {
    let tpl = presentlib_parse::load_template(&args.template)?;
    let Some(sample) = tpl.samples.iter().find(|s| s.number == args.slide) else {
        return Err(format!(
            "the template has {} sample slide{}; there is no slide {}",
            tpl.samples.len(),
            if tpl.samples.len() == 1 { "" } else { "s" },
            args.slide
        )
        .into());
    };
    let file = super::inspect::file_name(&args.template);
    let brief = Brief::new(&file, &tpl);
    let layout = sample
        .layout_path
        .as_deref()
        .and_then(|path| tpl.layouts.iter().find(|l| l.zip_path == path));

    let scratch = tempfile::tempdir()?;
    presentlib_decompile::decompile_pptx_file(
        &args.template,
        scratch.path(),
        &presentlib_decompile::DecompileOptions {
            extract_data_js: false,
            ..Default::default()
        },
    )?;
    let html = std::fs::read_to_string(scratch.path().join("deck.html"))?;
    let css = std::fs::read_to_string(scratch.path().join("styles.css"))?;
    let block = slide_block(&html, args.slide)
        .ok_or_else(|| format!("slide {} did not decompile", args.slide))?;

    let asset_prefix = args.out.to_string_lossy().replace('\\', "/");
    let mut extracted = normalize(
        &block,
        &css_rules(&css),
        Context {
            number: args.slide,
            tpl: &tpl,
            brief: &brief,
            layout,
            asset_prefix: &asset_prefix,
        },
    );
    let header = header(&file, &tpl, sample, &extracted.notes);
    extracted.html = format!("{header}{}", extracted.html);

    std::fs::create_dir_all(&args.out)?;
    let stem = format!("slide-{:02}", args.slide);
    let html_path = args.out.join(format!("{stem}.html"));
    let css_path = args.out.join(format!("{stem}.css"));
    std::fs::write(&html_path, &extracted.html)?;
    std::fs::write(&css_path, &extracted.css)?;
    println!("wrote {}", html_path.display());
    println!("wrote {}", css_path.display());
    for asset in &extracted.assets {
        let from = scratch.path().join(asset);
        let to = args.out.join(asset);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(&from, &to)?;
        println!("wrote {}", to.display());
    }
    if !args.no_preview {
        let svg = preview(&extracted, &args.template, scratch.path(), &asset_prefix)?;
        let svg_path = args.out.join(format!("{stem}.svg"));
        std::fs::write(&svg_path, svg)?;
        println!("wrote {}", svg_path.display());
    }
    if !extracted.notes.is_empty() {
        let n = extracted.notes.len();
        println!(
            "{n} {} to resolve {} at the top of {}",
            if n == 1 { "note" } else { "notes" },
            if n == 1 { "is" } else { "are" },
            html_path.display()
        );
    }
    Ok(ExitCode::SUCCESS)
}

struct Context<'a> {
    number: usize,
    tpl: &'a TemplatePackage,
    brief: &'a Brief,
    layout: Option<&'a TemplateSlideLayout>,
    asset_prefix: &'a str,
}

pub(crate) struct Extracted {
    pub(crate) html: String,
    pub(crate) css: String,
    /// Asset paths the slide uses, relative to the decompiled project (`assets/...`).
    assets: BTreeSet<String>,
    pub(crate) notes: Vec<String>,
}

/// The lines of `<slide class="slide-N" ...>` through its `</slide>`.
fn slide_block(html: &str, number: usize) -> Option<Vec<String>> {
    let open = format!("<slide class=\"slide-{number}");
    let lines: Vec<&str> = html.lines().collect();
    let start = lines.iter().position(|l| {
        l.trim_start()
            .strip_prefix(&open)
            .is_some_and(|rest| rest.starts_with(['"', ' ']))
    })?;
    let indent = lines[start].len() - lines[start].trim_start().len();
    let end = lines[start..]
        .iter()
        .position(|l| l.trim_start() == "</slide>" && l.len() - l.trim_start().len() == indent)?
        + start;
    Some(
        lines[start..=end]
            .iter()
            .map(|l| l.get(indent..).unwrap_or(l).to_owned())
            .collect(),
    )
}

/// `selector -> declarations` of a stylesheet of simple rules, in order.
fn css_rules(css: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out = Vec::new();
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let selector = strip_comments(&rest[..open]).trim().to_owned();
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        let body = &rest[open + 1..open + close];
        let decls = body
            .split(';')
            .filter_map(|decl| {
                let (name, value) = decl.split_once(':')?;
                Some((name.trim().to_owned(), value.trim().to_owned()))
            })
            .filter(|(name, value)| !name.is_empty() && !value.is_empty())
            .collect();
        out.push((selector, decls));
        rest = &rest[open + close + 1..];
    }
    out
}

fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start..].find("*/") {
            Some(end) => rest = &rest[start + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// An element's opening tag in the slide block.
struct Element {
    line: usize,
    tag: String,
    classes: Vec<String>,
    placeholder: Option<String>,
}

fn elements(block: &[String]) -> Vec<Element> {
    block
        .iter()
        .enumerate()
        .filter_map(|(line, text)| {
            let t = text.trim_start();
            let rest = t.strip_prefix('<')?;
            if rest.starts_with(['/', '!']) {
                return None;
            }
            let tag: String = rest
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            let open_end = tag_end(t)?;
            let open = &t[..open_end];
            Some(Element {
                line,
                tag,
                classes: attr(open, "class")
                    .map(|c| c.split_whitespace().map(str::to_owned).collect())
                    .unwrap_or_default(),
                placeholder: attr(open, "placeholder").map(str::to_owned),
            })
        })
        .collect()
}

/// The end of the opening tag at the start of `text` (the index of its `>`).
fn tag_end(text: &str) -> Option<usize> {
    let mut quote = false;
    for (i, c) in text.char_indices() {
        match c {
            '"' => quote = !quote,
            '>' if !quote => return Some(i),
            _ => {}
        }
    }
    None
}

fn attr<'a>(open: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let start = open.find(&key)? + key.len();
    let len = open[start..].find('"')?;
    Some(&open[start..start + len])
}

/// Replace (or add, or remove) attribute `name` in the opening tag of `line`.
fn set_attr(line: &mut String, name: &str, value: Option<&str>) {
    let Some(end) = tag_end(line) else {
        return;
    };
    let key = format!(" {name}=\"");
    let open = &line[..end];
    if let Some(start) = open.find(&key) {
        let value_end = start + key.len() + open[start + key.len()..].find('"').unwrap_or(0) + 1;
        let replacement = value.map_or_else(String::new, |v| format!("{key}{v}\""));
        line.replace_range(start..value_end, &replacement);
    } else if let Some(v) = value {
        let at = if line[..end].ends_with('/') {
            end - 1
        } else {
            end
        };
        line.insert_str(at, &format!("{key}{v}\""));
    }
}

const POSITION: [&str; 5] = ["position", "left", "top", "width", "height"];

fn normalize(
    block: &[String],
    rules: &[(String, Vec<(String, String)>)],
    cx: Context<'_>,
) -> Extracted {
    let mut lines = block.to_vec();
    let mut notes = Vec::new();
    let mut css = String::new();
    let by_class: HashMap<&str, &Vec<(String, String)>> = rules
        .iter()
        .filter_map(|(sel, decls)| Some((sel.strip_prefix('.')?, decls)))
        .filter(|(sel, _)| !sel.contains([' ', ',', ':']))
        .collect();
    let tokens = color_tokens(cx.layout, cx.tpl);
    let (heading, body) = fonts(cx.layout, cx.tpl);
    let layout_ref = cx.layout.and_then(|layout| {
        cx.brief
            .layouts
            .iter()
            .find(|l| l.part == layout.zip_path)
            .map(|l| l.reference.clone())
    });
    let els = elements(&lines);
    let used: BTreeSet<String> = els.iter().filter_map(|e| e.placeholder.clone()).collect();
    let mut assets = BTreeSet::new();
    let mut counter = 0;

    for el in &els {
        // One rule per element: its classes' declarations merged in order.
        let mut decls: Vec<(String, String)> = Vec::new();
        for class in &el.classes {
            for (name, value) in by_class.get(class.as_str()).copied().into_iter().flatten() {
                decls.retain(|(n, _)| n != name);
                decls.push((name.clone(), value.clone()));
            }
        }
        let snippet = snippet(&lines[el.line]);
        let line = &mut lines[el.line];
        if el.tag == "slide" {
            if let Some(reference) = &layout_ref {
                set_attr(line, "layout", Some(reference));
            }
            let background = cx.layout.and_then(|l| l.background);
            decls.retain(|(name, value)| !(name == "background" && same_color(value, background)));
        }
        let ph = el
            .placeholder
            .as_deref()
            .and_then(|spec| cx.layout.and_then(|layout| layout.placeholder(spec).ok()));
        let mut bind = None;
        if let Some(ph) = ph {
            inherit_placeholder(&mut decls, ph, &snippet, &mut notes);
        } else if el.tag != "slide"
            && matches!(el.tag.as_str(), "p" | "h1" | "h2" | "h3" | "ul" | "ol")
            && let Some(layout) = cx.layout
            && let Some(free) = layout.placeholders.iter().find(|ph| {
                !used.contains(&ph.binding_spec())
                    && !ph.is_footer_slot()
                    && !matches!(
                        ph.ph_type.as_deref(),
                        Some("pic" | "chart" | "tbl" | "media")
                    )
                    && frame_of(&decls).is_some_and(|f| same_frame(f, ph.frame()))
            })
        {
            bind = Some(free.binding_spec());
            inherit_placeholder(&mut decls, free, &snippet, &mut notes);
        }
        if let Some(spec) = &bind {
            set_attr(line, "placeholder", Some(spec));
        }
        if el.tag == "box" && line.contains(" group") {
            notes.push(format!(
                "{snippet}: a group of shapes; keep it only if they move together"
            ));
        }
        for (name, value) in &mut decls {
            *value = tokenize(name, value, &tokens, &heading, &body, &snippet, &mut notes);
        }
        tokenize_attrs(line, &tokens, &snippet, &mut notes);
        if let Some(src) = attr(line, "src").map(str::to_owned)
            && src.starts_with("assets/")
        {
            set_attr(line, "src", Some(&format!("{}/{src}", cx.asset_prefix)));
            assets.insert(src);
        }
        if decls.is_empty() {
            set_attr(line, "class", None);
        } else {
            counter += 1;
            let class = format!("sample{}-{}", cx.number, counter);
            set_attr(line, "class", Some(&class));
            let _ = writeln!(css, ".{class} {{");
            for (name, value) in &decls {
                let _ = writeln!(css, "  {name}: {value};");
            }
            css.push_str("}\n\n");
        }
    }
    if let Some(layout) = cx.layout {
        let footers: Vec<String> = layout
            .placeholders
            .iter()
            .filter(|ph| ph.is_footer_slot())
            .map(TemplatePlaceholder::binding_spec)
            .collect();
        if !footers.is_empty() && !footers.iter().any(|spec| used.contains(spec)) {
            notes.push(
                "the sample shows none of its layout's footers; in a deck with \
                 footers=\"template\", add no-footer to the slide to keep it that way"
                    .into(),
            );
        }
    }
    let mut html = lines.join("\n");
    html.push('\n');
    Extracted {
        html,
        css,
        assets,
        notes,
    }
}

/// Drop what a placeholder supplies: its frame, and text properties equal to the layout's.
fn inherit_placeholder(
    decls: &mut Vec<(String, String)>,
    ph: &TemplatePlaceholder,
    snippet: &str,
    notes: &mut Vec<String>,
) {
    match frame_of(decls) {
        Some(frame) if !same_frame(frame, ph.frame()) => notes.push(format!(
            "{snippet}: moved off the layout's {} frame; remove its position to inherit the frame",
            ph.binding_spec()
        )),
        _ => decls.retain(|(name, _)| !POSITION.contains(&name.as_str())),
    }
    decls.retain(|(name, value)| match name.as_str() {
        "font-size" => match (pt(value), ph.text.font_size_pt) {
            (Some(own), Some(layout)) if (own - layout).abs() < 0.05 => false,
            (Some(own), Some(layout)) => {
                notes.push(format!(
                    "{snippet}: sets {} pt where the layout gives {} pt; remove it to inherit, or \
                     approve the size in template-policy.json",
                    fmt_pt(own),
                    fmt_pt(layout)
                ));
                true
            }
            _ => true,
        },
        "font-family" => !ph
            .text
            .font_family
            .as_deref()
            .is_some_and(|face| unquote(value).eq_ignore_ascii_case(face)),
        "color" => !same_color(value, ph.text.color),
        _ => true,
    });
}

/// Replace theme colours and faces in a declaration value with tokens, and note literal ones.
fn tokenize(
    name: &str,
    value: &str,
    tokens: &[(Color, &'static str)],
    heading: &Option<String>,
    body: &Option<String>,
    snippet: &str,
    notes: &mut Vec<String>,
) -> String {
    if name == "font-family" {
        let face = unquote(value);
        if heading
            .as_deref()
            .is_some_and(|h| h.eq_ignore_ascii_case(face))
        {
            return "heading".into();
        }
        if body
            .as_deref()
            .is_some_and(|b| b.eq_ignore_ascii_case(face))
        {
            return "body".into();
        }
        if value.trim_start().starts_with("var(--font-") {
            return value
                .replace("var(--font-heading)", "heading")
                .replace("var(--font-body)", "body");
        }
        notes.push(format!(
            "{snippet}: uses the face {face}, which is not a theme font; use heading or body, or \
             declare template-exception=\"font: reason\""
        ));
        return value.to_owned();
    }
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('#') {
        out.push_str(&rest[..start]);
        let hex: String = rest[start + 1..]
            .chars()
            .take_while(char::is_ascii_hexdigit)
            .collect();
        let literal = &rest[start..start + 1 + hex.len()];
        match Color::from_hex(literal) {
            Some(color) if hex.len() == 6 => {
                let matches: Vec<&str> = tokens
                    .iter()
                    .filter(|(c, _)| c.r == color.r && c.g == color.g && c.b == color.b)
                    .map(|(_, t)| *t)
                    .collect();
                // dk1 to lt2 are the slots behind text to surface; a colour matching both says
                // nothing new. Different roles sharing a colour are worth a look.
                let roles: Vec<&str> = matches
                    .iter()
                    .copied()
                    .filter(|t| !matches!(*t, "dk1" | "lt1" | "dk2" | "lt2"))
                    .collect();
                if let Some(first) = matches.first() {
                    out.push_str(first);
                    if roles.len() > 1 {
                        notes.push(format!(
                            "{snippet}: {literal} is the theme's {}; it became {first}",
                            roles.join(" and ")
                        ));
                    }
                } else {
                    out.push_str(literal);
                    notes.push(format!(
                        "{snippet}: {name} {literal} is not a theme colour; use a token, or \
                         declare template-exception=\"color: reason\""
                    ));
                }
            }
            _ => out.push_str(literal),
        }
        rest = &rest[start + 1 + hex.len()..];
    }
    out.push_str(rest);
    // Decompile's own theme variables.
    for (color_var, token) in [
        ("var(--theme-dk1)", "dk1"),
        ("var(--theme-lt1)", "lt1"),
        ("var(--theme-dk2)", "dk2"),
        ("var(--theme-lt2)", "lt2"),
    ] {
        out = out.replace(color_var, token);
    }
    for n in 1..=6 {
        out = out.replace(&format!("var(--theme-accent{n})"), &format!("accent{n}"));
    }
    out
}

/// Replace theme colours in the opening tag's attributes (`border-color="#000000"`) with tokens.
fn tokenize_attrs(
    line: &mut String,
    tokens: &[(Color, &'static str)],
    snippet: &str,
    notes: &mut Vec<String>,
) {
    let Some(end) = tag_end(line) else {
        return;
    };
    let mut open = line[..end].to_owned();
    let mut from = 0;
    while let Some(found) = open[from..].find("=\"#") {
        let start = from + found + 2;
        let len = open[start..].find('"').unwrap_or(0);
        let value = open[start..start + len].to_owned();
        let name = open[..from + found]
            .rsplit(' ')
            .next()
            .unwrap_or("colour")
            .to_owned();
        let token = tokenize(&name, &value, tokens, &None, &None, snippet, notes);
        open.replace_range(start..start + len, &token);
        from = start + token.len();
    }
    line.replace_range(..end, &open);
}

/// The layout's theme colours with the token to write for each, preferring the tokens that
/// follow the colour map.
fn color_tokens(
    layout: Option<&TemplateSlideLayout>,
    tpl: &TemplatePackage,
) -> Vec<(Color, &'static str)> {
    const ORDER: [&str; 14] = [
        "text",
        "background",
        "muted",
        "surface",
        "accent1",
        "accent2",
        "accent3",
        "accent4",
        "accent5",
        "accent6",
        "dk1",
        "lt1",
        "dk2",
        "lt2",
    ];
    let colors = layout
        .map(|l| &l.theme_colors)
        .filter(|c| !c.is_empty())
        .unwrap_or(&tpl.theme_colors);
    ORDER
        .iter()
        .filter_map(|token| colors.get(*token).map(|c| (*c, *token)))
        .collect()
}

fn fonts(
    layout: Option<&TemplateSlideLayout>,
    tpl: &TemplatePackage,
) -> (Option<String>, Option<String>) {
    (
        layout
            .and_then(|l| l.heading_font.clone())
            .or_else(|| tpl.heading_font.clone()),
        layout
            .and_then(|l| l.body_font.clone())
            .or_else(|| tpl.body_font.clone()),
    )
}

fn frame_of(decls: &[(String, String)]) -> Option<[f32; 4]> {
    let get = |name: &str| {
        decls
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| pt(v))
    };
    Some([get("left")?, get("top")?, get("width")?, get("height")?])
}

fn same_frame(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= 0.6)
}

fn pt(value: &str) -> Option<f32> {
    value.trim().strip_suffix("pt")?.trim().parse().ok()
}

fn unquote(value: &str) -> &str {
    value.trim().trim_matches(['"', '\''])
}

fn same_color(value: &str, color: Option<Color>) -> bool {
    match (Color::from_hex(value.trim()), color) {
        (Some(a), Some(b)) => a.r == b.r && a.g == b.g && a.b == b.b,
        _ => false,
    }
}

/// A short description of the element on `line`, for notes: its tag and first words.
fn snippet(line: &str) -> String {
    let t = line.trim();
    let tag: String = t
        .trim_start_matches('<')
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    let text: String = tag_end(t)
        .map(|end| &t[end + 1..])
        .unwrap_or("")
        .split('<')
        .next()
        .unwrap_or("")
        .trim()
        .chars()
        .take(32)
        .collect();
    if text.is_empty() {
        format!("<{tag}>")
    } else {
        format!("<{tag}> \"{text}\"")
    }
}

fn header(
    file: &str,
    tpl: &TemplatePackage,
    sample: &presentlib_ir::TemplateSample,
    notes: &[String],
) -> String {
    let mut out = format!(
        "<!-- Sample slide {} of {} (template sha256 {}, slide sha256 {}), extracted by\n     \
         `presentlib template extract-slide`. Copy the <slide> into deck.html and its rules from\n     \
         slide-{:02}.css into your stylesheet, then adapt the content.",
        sample.number,
        file,
        &tpl.sha256[..12],
        &sample.content_sha256[..12],
        sample.number
    );
    if notes.is_empty() {
        out.push_str(" Nothing is left to resolve.");
    } else {
        out.push_str(" Resolve these, then delete this comment:");
        let mut seen: Vec<(&String, usize)> = Vec::new();
        for note in notes {
            match seen.iter_mut().find(|(n, _)| *n == note) {
                Some((_, count)) => *count += 1,
                None => seen.push((note, 1)),
            }
        }
        for (note, count) in seen {
            let times = if count > 1 {
                format!(" ({count} times)")
            } else {
                String::new()
            };
            let _ = write!(out, "\n     - {}{times}", note.replace("--", "-"));
        }
    }
    out.push_str(" -->\n");
    out
}

/// An SVG preview of the extracted slide on the template.
fn preview(
    extracted: &Extracted,
    template: &Path,
    decompiled: &Path,
    asset_prefix: &str,
) -> CliResult<String> {
    let dir = tempfile::tempdir()?;
    for asset in &extracted.assets {
        let to = dir.path().join(asset);
        if let Some(parent) = to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(decompiled.join(asset), to)?;
    }
    std::fs::write(dir.path().join("slide.css"), &extracted.css)?;
    let body = extracted
        .html
        .replace(&format!("src=\"{asset_prefix}/assets/"), "src=\"assets/");
    std::fs::write(
        dir.path().join("deck.html"),
        format!("<deck>\n<link rel=\"stylesheet\" href=\"slide.css\" />\n{body}</deck>\n"),
    )?;
    let svgs = super::previews::render(&dir.path().join("deck.html"), Some(template))?;
    svgs.into_iter()
        .next()
        .ok_or_else(|| "the extracted slide did not render".into())
}
