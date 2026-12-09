mod dev;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use clap::{Parser, Subcommand};
use presentlib_decompile::{DecompileOptions, LayoutMode, decompile_pptx_file};
use presentlib_ir::Diagnostic;
use presentlib_layout::layout_deck_with_base;
use presentlib_parse::parse_deck_file;
use presentlib_pptx::write_pptx_file;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs};

#[derive(Parser)]
#[command(
    name = "presentlib",
    version,
    about = "HTML + CSS + JS compiler for native editable PowerPoint (.pptx) slides"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Start a live-reloading SVG preview studio with instant hot-reload
    Dev {
        /// Path to the input .html deck file
        input: PathBuf,
        /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
        #[arg(long)]
        css: Vec<PathBuf>,
        /// Port to bind the studio server on
        #[arg(short, long, default_value_t = 3030)]
        port: u16,
        /// Host address to bind
        #[arg(long, default_value = "127.0.0.1")]
        host: String,
    },
    /// Compile an HTML slide deck to native .pptx (and optional SVG previews)
    Build {
        /// Path to the input .html deck file
        input: PathBuf,
        /// Output .pptx path (defaults to <input>.pptx)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
        #[arg(long)]
        css: Vec<PathBuf>,
        /// Optional directory to write per-slide SVG previews
        #[arg(long)]
        svg: Option<PathBuf>,
        /// Draw dashed layout bounding-box overlays in SVG output
        #[arg(long)]
        show_boxes: bool,
        /// Fail with non-zero exit code if any layout overflow or bounds warning is emitted
        #[arg(long)]
        strict: bool,
    },
    /// Check a slide deck for text overflow or out-of-bounds layout warnings
    Lint {
        /// Path to the input .html deck file
        input: PathBuf,
        /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
        #[arg(long)]
        css: Vec<PathBuf>,
        /// Fail with non-zero exit code if any warning is emitted
        #[arg(long)]
        strict: bool,
    },
    /// Inspect the compiled internal IR or resolved LayoutTree as JSON
    Inspect {
        /// Path to the input .html deck file
        input: PathBuf,
        /// Dump the resolved LayoutTree instead of the pre-layout DocumentIR
        #[arg(long)]
        layout: bool,
    },
    /// Scaffold a starter HTML + CSS + JS slide deck project
    Init {
        /// Target directory (defaults to current directory)
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Build .pptx and render ground-truth PNGs via LibreOffice (if installed)
    Verify {
        /// Path to the input .html deck file
        input: PathBuf,
        /// Output directory for .pptx and rendered PNGs
        #[arg(short, long)]
        output: Option<PathBuf>,
    },
    /// Decompile a .pptx file into editable presentlib HTML + CSS + JS source
    Decompile {
        /// Path to the input .pptx file
        input: PathBuf,
        /// Output project directory (defaults to `<input-stem>-decompiled`)
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Emit each slide into its own file under slides/slide-NN.html
        #[arg(long)]
        split_slides: bool,
        /// Use pure absolute positioning (skip flex/grid layout inference)
        #[arg(long)]
        exact: bool,
        /// Emit semantic flex/grid HTML plus an exact-overrides.css layer for 1:1 positioning
        #[arg(long)]
        exact_overrides: bool,
        /// Optional path to write a JSON fidelity & warning report
        #[arg(long)]
        report: Option<PathBuf>,
        /// Re-compile the emitted deck and report parse, layout, and geometry fidelity
        #[arg(long)]
        verify_roundtrip: bool,
        /// Fail with non-zero exit code if any unsupported OOXML warning is emitted
        #[arg(long)]
        strict: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(code) => code,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match cli.command {
        Commands::Dev {
            input,
            css,
            port,
            host,
        } => {
            dev::run_dev_server(input, css, host, port)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Build {
            input,
            output,
            css,
            svg,
            show_boxes,
            strict,
        } => {
            let t0 = Instant::now();
            let mut deck = parse_deck_file(&input)?;
            append_extra_css(&mut deck, &css)?;
            let styled = style_deck(&deck);
            let laid = layout_deck_with_base(&styled, input.parent());

            print_diagnostics(&laid.diagnostics);
            if strict && !laid.diagnostics.is_empty() {
                return Ok(ExitCode::FAILURE);
            }

            let out_path = output.unwrap_or_else(|| input.with_extension("pptx"));
            write_pptx_file(&laid, &out_path, input.parent())?;
            let elapsed = t0.elapsed();
            println!(
                "wrote {} ({} slides in {:.1}ms)",
                out_path.display(),
                laid.slides.len(),
                elapsed.as_secs_f64() * 1000.0
            );

            if let Some(svg_dir) = svg {
                write_svgs(
                    &laid,
                    &svg_dir,
                    SvgOptions {
                        show_boxes,
                        base_dir: input.parent().map(PathBuf::from),
                    },
                )?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Lint { input, css, strict } => {
            let mut deck = parse_deck_file(&input)?;
            append_extra_css(&mut deck, &css)?;
            let styled = style_deck(&deck);
            let laid = layout_deck_with_base(&styled, input.parent());
            print_diagnostics(&laid.diagnostics);
            if laid.diagnostics.is_empty() {
                println!("ok: no layout warnings ({} slides)", laid.slides.len());
                Ok(ExitCode::SUCCESS)
            } else if strict {
                Ok(ExitCode::FAILURE)
            } else {
                Ok(ExitCode::SUCCESS)
            }
        }
        Commands::Inspect { input, layout } => {
            let deck = parse_deck_file(&input)?;
            if layout {
                let styled = style_deck(&deck);
                let laid = layout_deck_with_base(&styled, input.parent());
                println!("{}", serde_json::to_string_pretty(&laid)?);
            } else {
                println!("{}", serde_json::to_string_pretty(&deck)?);
            }
            Ok(ExitCode::SUCCESS)
        }
        Commands::Init { dir } => {
            init_project(&dir)?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Verify { input, output } => {
            verify_with_libreoffice(&input, output.as_deref())?;
            Ok(ExitCode::SUCCESS)
        }
        Commands::Decompile {
            input,
            output,
            split_slides,
            exact,
            exact_overrides,
            report,
            verify_roundtrip,
            strict,
        } => {
            let t0 = Instant::now();
            let out_dir = output.unwrap_or_else(|| {
                let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("deck");
                input
                    .parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(format!("{stem}-decompiled"))
            });

            let layout_mode = if exact {
                LayoutMode::Exact
            } else if exact_overrides {
                LayoutMode::HybridWithExactOverrides
            } else {
                LayoutMode::Hybrid
            };

            let opts = DecompileOptions {
                split_slides,
                layout_mode,
                extract_data_js: true,
                verify_roundtrip,
            };

            let rep = decompile_pptx_file(&input, &out_dir, &opts)?;
            let elapsed = t0.elapsed();

            println!(
                "decompiled {} -> {} ({} slides, {:.0}x{:.0}pt in {:.1}ms)",
                input.display(),
                out_dir.display(),
                rep.slide_count,
                rep.slide_size_pt.0,
                rep.slide_size_pt.1,
                elapsed.as_secs_f64() * 1000.0
            );
            println!(
                "  elements: {} text, {} shapes, {} images, {} tables, {} charts, {} groups ({} transitions, {} animations)",
                rep.stats.text_boxes,
                rep.stats.shapes,
                rep.stats.images,
                rep.stats.tables,
                rep.stats.charts,
                rep.stats.groups,
                rep.stats.transitions,
                rep.stats.animations
            );

            for w in &rep.warnings {
                let prefix = match (w.slide, &w.element) {
                    (Some(s), Some(el)) => format!("[slide {s} · {el}]"),
                    (Some(s), None) => format!("[slide {s}]"),
                    _ => "[deck]".to_string(),
                };
                eprintln!("warning {prefix} ({}): {}", w.ooxml_tag, w.message);
            }

            if let Some(rt) = &rep.roundtrip {
                if rt.compile_ok {
                    println!(
                        "  round-trip: OK ({} slides, {} bytes .pptx, {:.1}% text retention, {:.1}pt mean drift, {} layout warnings)",
                        rt.recompiled_slides,
                        rt.recompiled_pptx_bytes,
                        rt.overall_text_retention_pct,
                        rt.overall_mean_pos_drift_pt,
                        rt.layout_warnings.len()
                    );
                } else {
                    eprintln!(
                        "  round-trip: FAILED ({})",
                        rt.error.as_deref().unwrap_or("unknown error")
                    );
                }
            }

            if let Some(report_path) = report {
                if let Some(parent) = report_path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::write(&report_path, serde_json::to_string_pretty(&rep)?)?;
                println!("  wrote report: {}", report_path.display());
            }

            println!(
                "\nNext steps:\n  presentlib dev {}\n  presentlib build {}",
                out_dir.join("deck.html").display(),
                out_dir.join("deck.html").display()
            );

            if strict && !rep.warnings.is_empty() {
                return Ok(ExitCode::FAILURE);
            }
            if rep.roundtrip.as_ref().is_some_and(|rt| !rt.compile_ok) {
                return Ok(ExitCode::FAILURE);
            }
            Ok(ExitCode::SUCCESS)
        }
    }
}

fn init_project(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let css_path = dir.join("theme.css");
    let html_path = dir.join("deck.html");

    if !css_path.exists() {
        std::fs::write(
            &css_path,
            ":root {\n  --accent: #0F62FE;\n  --surface: #F4F4F4;\n  --border: #E0E0E0;\n  --muted: #525252;\n}\n\nslide {\n  padding: 28pt 36pt;\n  gap: 16pt;\n}\n\n.hero { font-size: 34pt; font-weight: bold; }\n.sub { font-size: 15pt; color: var(--muted); }\n.card {\n  background: var(--surface);\n  border: 1pt solid var(--border);\n  border-radius: 8pt;\n  padding: 18pt;\n  gap: 8pt;\n}\n",
        )?;
        println!("created {}", css_path.display());
    }
    if !html_path.exists() {
        std::fs::write(
            &html_path,
            "<!doctype html>\n<deck title=\"My Presentation\" theme=\"default\" size=\"16:9\">\n  <link rel=\"stylesheet\" href=\"theme.css\" />\n\n  <script>\n    export const highlights = [\n      { kicker: '01 · FAST', title: 'Instant Live Preview', body: 'Run presentlib dev deck.html for hot-reload SVG previews.' },\n      { kicker: '02 · NATIVE', title: 'Editable PowerPoint', body: 'Compiles to native OOXML shapes, tables, and charts.' },\n      { kicker: '03 · SAFE', title: 'Zero Overflow', body: 'Layout metrics catch text clipping before you present.' },\n    ];\n  </script>\n\n  <slide name=\"Welcome\" transition=\"fade\">\n    <h1 class=\"hero\">Welcome to presentlib</h1>\n    <p class=\"sub\">HTML + CSS + JS compiled to native editable <b>.pptx</b>.</p>\n    <divider />\n    <grid columns=\"3\" gap=\"16pt\" flex=\"1\">\n      <box class=\"card\" p-for=\"h in highlights\" animate=\"fly-in\">\n        <p color=\"primary\" weight=\"bold\" size=\"11\">{{ h.kicker }}</p>\n        <h2>{{ h.title }}</h2>\n        <p>{{ h.body }}</p>\n      </box>\n    </grid>\n  </slide>\n</deck>\n",
        )?;
        println!("created {}", html_path.display());
    }
    println!(
        "\nNext steps:\n  presentlib dev {}\n  presentlib build {} --strict",
        html_path.display(),
        html_path.display()
    );
    Ok(())
}

fn verify_with_libreoffice(
    input: &Path,
    out_dir: Option<&Path>,
) -> Result<(), Box<dyn std::error::Error>> {
    let dir = out_dir.map(|p| p.to_path_buf()).unwrap_or_else(|| {
        input
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join("verify")
    });
    std::fs::create_dir_all(&dir)?;

    let deck = parse_deck_file(input)?;
    let styled = style_deck(&deck);
    let laid = layout_deck_with_base(&styled, input.parent());
    print_diagnostics(&laid.diagnostics);

    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("deck");
    let pptx_path = dir.join(format!("{stem}.pptx"));
    write_pptx_file(&laid, &pptx_path, input.parent())?;
    println!("wrote {}", pptx_path.display());

    let status = std::process::Command::new("soffice")
        .args(["--headless", "--convert-to", "pdf", "--outdir"])
        .arg(&dir)
        .arg(&pptx_path)
        .status();

    match status {
        Ok(st) if st.success() => {
            println!("rendered ground-truth PDF in {}", dir.display());
            Ok(())
        }
        Ok(st) => Err(format!("LibreOffice exited with status {st}").into()),
        Err(_) => Err(
            "LibreOffice (`soffice`) not found on PATH. Install via `brew install --cask libreoffice` to run ground-truth verification."
                .into(),
        ),
    }
}

pub(crate) fn append_extra_css(
    deck: &mut presentlib_ir::Deck,
    css_files: &[PathBuf],
) -> Result<(), Box<dyn std::error::Error>> {
    for path in css_files {
        let raw = std::fs::read_to_string(path)?;
        deck.stylesheets
            .push(presentlib_parse::css::parse_stylesheet(&raw));
    }
    Ok(())
}

fn write_svgs(
    laid: &presentlib_layout::LayoutDeck,
    dir: &Path,
    opts: SvgOptions,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir)?;
    let svgs = render_deck_svgs(laid, opts);
    for (idx, svg) in svgs.iter().enumerate() {
        let p = dir.join(format!("slide-{}.svg", idx + 1));
        std::fs::write(&p, svg)?;
        println!("wrote {}", p.display());
    }
    Ok(())
}

fn print_diagnostics(diags: &[Diagnostic]) {
    for d in diags {
        let loc = match (d.slide, d.span) {
            (Some(s), Some(sp)) => format!("slide {s} ({}:{})", sp.line, sp.col),
            (Some(s), None) => format!("slide {s}"),
            _ => "deck".to_string(),
        };
        eprintln!("warning [{loc}]: {}", d.message);
    }
}
