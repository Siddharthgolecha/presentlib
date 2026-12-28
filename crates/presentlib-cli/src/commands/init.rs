use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use crate::commands::template::{Brief, write_brief};
use crate::pipeline::CliResult;

const STARTER_THEME_CSS: &str = ":root {\n  --accent: #0F62FE;\n  --surface: #F4F4F4;\n  --border: #E0E0E0;\n  --muted: #525252;\n}\n\nslide {\n  padding: 28pt 36pt;\n  gap: 16pt;\n}\n\n.hero { font-size: 34pt; font-weight: bold; }\n.sub { font-size: 15pt; color: var(--muted); }\n.card {\n  background: var(--surface);\n  border: 1pt solid var(--border);\n  border-radius: 8pt;\n  padding: 18pt;\n  gap: 8pt;\n}\n";

const STARTER_DECK_HTML: &str = "<!doctype html>\n<deck title=\"My Presentation\" theme=\"default\" size=\"16:9\">\n  <link rel=\"stylesheet\" href=\"theme.css\" />\n\n  <script>\n    export const highlights = [\n      { kicker: '01 · FAST', title: 'Instant Live Preview', body: 'Run presentlib dev deck.html for hot-reload SVG previews.' },\n      { kicker: '02 · NATIVE', title: 'Editable PowerPoint', body: 'Compiles to native OOXML shapes, tables, and charts.' },\n      { kicker: '03 · SAFE', title: 'Zero Overflow', body: 'Layout metrics catch text clipping before you present.' },\n    ];\n  </script>\n\n  <slide name=\"Welcome\" transition=\"fade\">\n    <h1 class=\"hero\">Welcome to presentlib</h1>\n    <p class=\"sub\">HTML + CSS + JS compiled to native editable <b>.pptx</b>.</p>\n    <divider />\n    <grid columns=\"3\" gap=\"16pt\" flex=\"1\">\n      <box class=\"card\" p-for=\"h in highlights\" animate=\"fly-in\">\n        <p color=\"primary\" weight=\"bold\" size=\"11\">{{ h.kicker }}</p>\n        <h2>{{ h.title }}</h2>\n        <p>{{ h.body }}</p>\n      </box>\n    </grid>\n  </slide>\n</deck>\n";

#[derive(Args)]
pub(crate) struct InitArgs {
    /// Target directory (defaults to current directory)
    #[arg(default_value = ".")]
    dir: PathBuf,
    /// Start from a corporate .potx or .pptx template: copy it into template/ with its brief
    /// (TEMPLATE.md) and previews, accept it in template-policy.json, and write a deck with one
    /// slide per layout family
    #[arg(long)]
    template: Option<PathBuf>,
    /// With --template, track template/ in git; by default it is ignored, since it is derived
    /// from the template
    #[arg(long, requires = "template")]
    commit_template: bool,
    /// Add a new revision of the project's template under `template/rev-<sha>/`, beside the
    /// accepted one, which stays current until the deck is migrated
    #[arg(long, conflicts_with = "template")]
    refresh: Option<PathBuf>,
    /// Skip the template previews
    #[arg(long)]
    no_previews: bool,
}

pub(crate) fn run(args: InitArgs) -> CliResult<ExitCode> {
    if let Some(template) = &args.template {
        return init_template(&args, template);
    }
    if let Some(revision) = &args.refresh {
        return refresh_template(&args, revision);
    }
    std::fs::create_dir_all(&args.dir)?;
    write_if_missing(&args.dir.join("theme.css"), STARTER_THEME_CSS)?;
    let html_path = args.dir.join("deck.html");
    write_if_missing(&html_path, STARTER_DECK_HTML)?;
    println!(
        "\nNext steps:\n  presentlib dev {}\n  presentlib build {} --strict",
        html_path.display(),
        html_path.display()
    );
    Ok(ExitCode::SUCCESS)
}

fn write_if_missing(path: &Path, contents: &str) -> CliResult<()> {
    if !path.exists() {
        std::fs::write(path, contents)?;
        println!("created {}", path.display());
    }
    Ok(())
}

const TEMPLATE_THEME_CSS: &str =
    "/* The template supplies colours and fonts. Write its theme tokens bare (color: accent1;
   accent1 to accent6, text, background, muted, surface) and leave font-family unset, or write
   heading or body, so slides follow the template when its theme changes. Add a colour here only
   when the theme has no slot for it, and declare it where you use it:
   template-exception=\"color: reason\". */
:root {
}
";

/// `init --template`: a project seeded from a corporate template.
fn init_template(args: &InitArgs, source: &Path) -> CliResult<ExitCode> {
    let bytes = presentlib_ir::security::read_input(source)?;
    let tpl = presentlib_parse::parse_template(&bytes)?;
    let file = template_file_name(source)?;
    let dir = &args.dir;
    let template_dir = dir.join("template");
    if let Some(existing) = current_template(&template_dir)? {
        let same = presentlib_parse::sha256_hex(&std::fs::read(&existing)?) == tpl.sha256;
        if !same {
            return Err(format!(
                "{} already holds {}; add a new revision with `presentlib init --refresh {}`",
                template_dir.display(),
                existing.display(),
                source.display()
            )
            .into());
        }
    }
    std::fs::create_dir_all(&template_dir)?;
    let copy = template_dir.join(&file);
    if !copy.exists() {
        std::fs::write(&copy, &bytes)?;
        println!("created {}", copy.display());
    }
    let existing = crate::pipeline::load_template_policy(&dir.join("deck.html"))?;
    let brief = Brief::with_policy(&file, &tpl, existing.as_ref());
    brief.announce_guidance();
    for path in write_brief(&brief, &copy, &template_dir, !args.no_previews)? {
        println!("wrote {}", path.display());
    }
    if !args.commit_template {
        write_if_missing(
            &template_dir.join(".gitignore"),
            "# Derived from the corporate template: recreate it with `presentlib init --template`.\n*\n",
        )?;
    }
    let policy = presentlib_ir::TemplatePolicy {
        accepted_revisions: vec![tpl.sha256],
        fidelity_profile: Some(presentlib_ir::TemplateFidelityProfile::Guided),
        ..Default::default()
    };
    write_if_missing(
        &dir.join("template-policy.json"),
        &(serde_json::to_string_pretty(&policy)? + "\n"),
    )?;
    write_if_missing(&dir.join("theme.css"), TEMPLATE_THEME_CSS)?;
    let html_path = dir.join("deck.html");
    write_if_missing(
        &html_path,
        &template_deck(&brief, &format!("template/{file}")),
    )?;
    println!(
        "\nRead {} before writing slides.\n\nNext steps:\n  presentlib dev {}\n  presentlib build {} --fidelity guided",
        template_dir.join("TEMPLATE.md").display(),
        html_path.display(),
        html_path.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// `init --refresh`: put a new template revision beside the accepted one.
fn refresh_template(args: &InitArgs, source: &Path) -> CliResult<ExitCode> {
    let template_dir = args.dir.join("template");
    let Some(current) = current_template(&template_dir)? else {
        return Err(format!(
            "{} holds no template; start the project with `presentlib init --template {}`",
            template_dir.display(),
            source.display()
        )
        .into());
    };
    let bytes = presentlib_ir::security::read_input(source)?;
    let tpl = presentlib_parse::parse_template(&bytes)?;
    if presentlib_parse::sha256_hex(&std::fs::read(&current)?) == tpl.sha256 {
        println!("{} is already the project's template", source.display());
        return Ok(ExitCode::SUCCESS);
    }
    let file = template_file_name(source)?;
    let rev_dir = template_dir.join(format!("rev-{}", &tpl.sha256[..12]));
    std::fs::create_dir_all(&rev_dir)?;
    let copy = rev_dir.join(&file);
    std::fs::write(&copy, &bytes)?;
    println!("created {}", copy.display());
    let brief = Brief::new(&file, &tpl);
    for path in write_brief(&brief, &copy, &rev_dir, !args.no_previews)? {
        println!("wrote {}", path.display());
    }
    println!(
        "\nThe accepted template stays {}. Compare the revisions, then migrate the deck:\n  \
         presentlib template diff {} {}\n  presentlib template migrate {} --to {}",
        current.display(),
        current.display(),
        copy.display(),
        args.dir.join("deck.html").display(),
        copy.display()
    );
    Ok(ExitCode::SUCCESS)
}

/// The template file directly in `template/`, if there is one.
fn current_template(template_dir: &Path) -> CliResult<Option<PathBuf>> {
    if !template_dir.is_dir() {
        return Ok(None);
    }
    let mut found = Vec::new();
    for entry in std::fs::read_dir(template_dir)? {
        let path = entry?.path();
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if path.is_file() && matches!(ext.to_ascii_lowercase().as_str(), "potx" | "pptx") {
            found.push(path);
        }
    }
    found.sort();
    match found.len() {
        0 | 1 => Ok(found.pop()),
        _ => Err(format!(
            "{} holds more than one template; keep only the accepted one there",
            template_dir.display()
        )
        .into()),
    }
}

fn template_file_name(source: &Path) -> CliResult<String> {
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("the template path has no file name")?;
    let ext = source
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "potx" && ext != "pptx" {
        return Err("the template must be a .potx or .pptx file".into());
    }
    Ok(name.to_owned())
}

/// A starter deck with one slide per layout family that has a title, each holding stand-in
/// content for the family's placeholders.
fn template_deck(brief: &Brief, template: &str) -> String {
    let mut html = format!(
        "<!doctype html>\n<!-- One slide per layout family of {}. The layouts, their placeholders and the\n     \
         sizes to use are in template/TEMPLATE.md; the contact sheet is template/previews/index.html. -->\n\
         <deck title=\"My Presentation\" template=\"{}\" bind=\"auto\" footers=\"template\">\n  \
         <link rel=\"stylesheet\" href=\"theme.css\" />\n",
        escape(&brief.file),
        escape(template)
    );
    let mut untitled = Vec::new();
    for i in 0..brief.families.len() {
        let Some(layout) = brief.family_layout(i) else {
            continue;
        };
        let has_title = layout
            .placeholders
            .iter()
            .any(|ph| matches!(ph.kind.as_str(), "title" | "ctrTitle"));
        if !has_title {
            untitled.push(layout.reference.clone());
            continue;
        }
        html.push_str(&format!(
            "\n  <slide layout=\"{}\">\n",
            escape(&layout.reference)
        ));
        let mut points = 0;
        for ph in &layout.placeholders {
            let line = match ph.kind.as_str() {
                "ctrTitle" => "    <h1>The deck's one-line message</h1>".to_owned(),
                "title" => "    <h1>What should the audience take away?</h1>".to_owned(),
                "subTitle" => "    <p>Who it is for, and when</p>".to_owned(),
                "body" if ph.frame[3] < 100.0 * brief.scale => {
                    "    <p>A line that introduces what follows</p>".to_owned()
                }
                "obj" | "body" => {
                    points += 1;
                    format!(
                        "    <ul>\n      <li>Supporting point {points}</li>\n      \
                         <li>Evidence for it</li>\n    </ul>"
                    )
                }
                "pic" | "clipArt" => format!(
                    "    <!-- {} is a picture slot: an <img src=\"...\" alt=\"...\"> binds to it. -->",
                    ph.binding
                ),
                "chart" => format!(
                    "    <!-- {} is a chart slot: a <chart> binds to it. -->",
                    ph.binding
                ),
                "tbl" => format!(
                    "    <!-- {} is a table slot: a <table> binds to it. -->",
                    ph.binding
                ),
                "media" => format!(
                    "    <!-- {} is a media slot: a <video> or <audio> binds to it. -->",
                    ph.binding
                ),
                _ => continue,
            };
            html.push_str(&line);
            html.push('\n');
        }
        html.push_str("  </slide>\n");
    }
    if !untitled.is_empty() {
        html.push_str(&format!(
            "\n  <!-- Layouts without a title slot: {}. A slide on one still needs a title. -->\n",
            escape(&untitled.join(", "))
        ));
    }
    html.push_str("</deck>\n");
    html
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
