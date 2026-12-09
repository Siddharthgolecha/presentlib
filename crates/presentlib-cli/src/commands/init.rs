use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Args;

use crate::pipeline::CliResult;

const STARTER_THEME_CSS: &str = ":root {\n  --accent: #0F62FE;\n  --surface: #F4F4F4;\n  --border: #E0E0E0;\n  --muted: #525252;\n}\n\nslide {\n  padding: 28pt 36pt;\n  gap: 16pt;\n}\n\n.hero { font-size: 34pt; font-weight: bold; }\n.sub { font-size: 15pt; color: var(--muted); }\n.card {\n  background: var(--surface);\n  border: 1pt solid var(--border);\n  border-radius: 8pt;\n  padding: 18pt;\n  gap: 8pt;\n}\n";

const STARTER_DECK_HTML: &str = "<!doctype html>\n<deck title=\"My Presentation\" theme=\"default\" size=\"16:9\">\n  <link rel=\"stylesheet\" href=\"theme.css\" />\n\n  <script>\n    export const highlights = [\n      { kicker: '01 · FAST', title: 'Instant Live Preview', body: 'Run presentlib dev deck.html for hot-reload SVG previews.' },\n      { kicker: '02 · NATIVE', title: 'Editable PowerPoint', body: 'Compiles to native OOXML shapes, tables, and charts.' },\n      { kicker: '03 · SAFE', title: 'Zero Overflow', body: 'Layout metrics catch text clipping before you present.' },\n    ];\n  </script>\n\n  <slide name=\"Welcome\" transition=\"fade\">\n    <h1 class=\"hero\">Welcome to presentlib</h1>\n    <p class=\"sub\">HTML + CSS + JS compiled to native editable <b>.pptx</b>.</p>\n    <divider />\n    <grid columns=\"3\" gap=\"16pt\" flex=\"1\">\n      <box class=\"card\" p-for=\"h in highlights\" animate=\"fly-in\">\n        <p color=\"primary\" weight=\"bold\" size=\"11\">{{ h.kicker }}</p>\n        <h2>{{ h.title }}</h2>\n        <p>{{ h.body }}</p>\n      </box>\n    </grid>\n  </slide>\n</deck>\n";

#[derive(Args)]
pub(crate) struct InitArgs {
    /// Target directory (defaults to current directory)
    #[arg(default_value = ".")]
    dir: PathBuf,
}

pub(crate) fn run(args: InitArgs) -> CliResult<ExitCode> {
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
