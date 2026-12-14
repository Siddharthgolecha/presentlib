//! Launch configured local diagram engines and validate their output.

mod media;
pub(crate) mod process;
mod protocol;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use presentlib_ir::Color;
use presentlib_layout::diagram::{
    DiagramOutputMode, DiagramProvider, DiagramRequest, RenderedDiagram,
};
use serde::Deserialize;

use crate::pipeline::{CliResult, parent_or_cwd};

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Config {
    drawio: Option<PathBuf>,
    mermaid: Option<PathBuf>,
    mermaid_puppeteer_config: Option<PathBuf>,
    providers: BTreeMap<String, CustomProvider>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CustomProvider {
    command: PathBuf,
    #[serde(default)]
    args: Vec<String>,
}

#[derive(Default)]
pub(crate) struct DiagramHost {
    dir: PathBuf,
    config: Config,
}

impl DiagramHost {
    pub(crate) fn has_custom_providers(&self) -> bool {
        !self.config.providers.is_empty()
    }

    pub(crate) fn load(path: Option<&Path>) -> CliResult<Self> {
        let Some(path) = path else {
            return Ok(Self::default());
        };
        let dir = parent_or_cwd(path).canonicalize()?;
        let config: Config = serde_json::from_slice(&fs::read(path)?)
            .map_err(|err| format!("{}: {err}", path.display()))?;
        for name in config.providers.keys() {
            if matches!(name.as_str(), "presentlib" | "drawio" | "mermaid")
                || name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            {
                return Err(format!("invalid or reserved diagram provider name {name:?}").into());
            }
        }
        Ok(Self { dir, config })
    }

    fn command(&self, path: &Path) -> Command {
        // Allow a single command name on PATH. Resolve explicit relative paths from the config.
        if !path.is_absolute() && path.components().count() > 1 {
            Command::new(self.dir.join(path))
        } else {
            Command::new(path)
        }
    }

    fn builtin(
        &self,
        engine: &str,
        request: &DiagramRequest<'_>,
    ) -> Result<RenderedDiagram, String> {
        if request.output == DiagramOutputMode::Native {
            return Err(format!(
                "{engine} supplies image output; use output=\"auto\" or \"svg\""
            ));
        }
        let kind = if engine == "drawio" {
            BuiltinEngine::Drawio
        } else {
            BuiltinEngine::Mermaid
        };
        let executable = self.builtin_executable(kind).ok_or_else(|| format!("configure {engine} in --diagram-config (see the diagram provider installation guide)"))?;
        let work = tempfile::tempdir().map_err(|err| err.to_string())?;
        let target = BuiltinTarget {
            engine: kind,
            executable,
            work: work.path(),
        };
        let job = BuiltinJob::prepare(self, target, request)?;
        job.render_image(request.output)
    }

    fn builtin_executable(&self, kind: BuiltinEngine) -> Option<&Path> {
        match kind {
            BuiltinEngine::Drawio => self.config.drawio.as_deref(),
            BuiltinEngine::Mermaid => self.config.mermaid.as_deref(),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum BuiltinEngine {
    Drawio,
    Mermaid,
}

impl BuiltinEngine {
    fn input_file_name(self) -> &'static str {
        match self {
            Self::Drawio => "diagram.drawio",
            Self::Mermaid => "diagram.mmd",
        }
    }
}

/// Which built-in engine to run, and where its executable and scratch directory are.
#[derive(Clone, Copy)]
struct BuiltinTarget<'a> {
    engine: BuiltinEngine,
    executable: &'a Path,
    work: &'a Path,
}

/// One built-in engine invocation: the staged input plus everything needed to export it.
struct BuiltinJob<'a> {
    host: &'a DiagramHost,
    engine: BuiltinEngine,
    executable: &'a Path,
    work: &'a Path,
    input: PathBuf,
    dark: bool,
    width_pt: f32,
    height_pt: f32,
}

impl<'a> BuiltinJob<'a> {
    fn prepare(
        host: &'a DiagramHost,
        target: BuiltinTarget<'a>,
        request: &DiagramRequest<'_>,
    ) -> Result<Self, String> {
        let BuiltinTarget {
            engine,
            executable,
            work,
        } = target;
        let input = work.join(engine.input_file_name());
        fs::write(&input, request.source).map_err(|err| err.to_string())?;
        let job = Self {
            host,
            engine,
            executable,
            work,
            input,
            dark: dark_background(request.theme.background),
            width_pt: request.width_pt,
            height_pt: request.height_pt,
        };
        if engine == BuiltinEngine::Mermaid {
            job.write_mermaid_config()?;
        }
        Ok(job)
    }

    fn mermaid_config_path(&self) -> PathBuf {
        self.work.join("mermaid.json")
    }

    fn write_mermaid_config(&self) -> Result<(), String> {
        let config = serde_json::json!({
            "htmlLabels": false,
            "securityLevel": "strict",
            "deterministicIds": true,
            "deterministicIDSeed": "presentlib",
            "theme": if self.dark { "dark" } else { "default" },
        });
        fs::write(self.mermaid_config_path(), config.to_string()).map_err(|err| err.to_string())
    }

    /// Prefer vector output; fall back to an engine-produced PNG when the mode allows it.
    fn render_image(&self, mode: DiagramOutputMode) -> Result<RenderedDiagram, String> {
        let svg = String::from_utf8(self.export("svg")?).map_err(|err| err.to_string())?;
        let svg = match self.engine {
            BuiltinEngine::Drawio => strip_drawio_doctype(svg),
            BuiltinEngine::Mermaid => svg,
        };
        match media::svg_image(svg) {
            Ok(output) => Ok(RenderedDiagram {
                output,
                warning: None,
            }),
            Err(reason) if mode == DiagramOutputMode::Auto => {
                let png = self.export("png").map_err(|err| {
                    format!("vector export failed ({reason}); PNG export failed: {err}")
                })?;
                Ok(RenderedDiagram {
                    output: media::png_image(&png)?,
                    warning: Some(format!(
                        "embedded renderer-produced PNG because vector output was unavailable: {reason}"
                    )),
                })
            }
            Err(reason) => Err(format!("vector output unavailable: {reason}")),
        }
    }

    fn export(&self, format: &str) -> Result<Vec<u8>, String> {
        let output = self.work.join(format!("diagram.{format}"));
        let mut cmd = self.host.command(self.executable);
        match self.engine {
            BuiltinEngine::Drawio => self.add_drawio_args(&mut cmd, format, &output),
            BuiltinEngine::Mermaid => self.add_mermaid_args(&mut cmd, format, &output),
        }
        let invocation = process::Invocation {
            work: self.work,
            input: None,
            output_file: Some(&output),
        };
        process::run(cmd, invocation)?;
        process::read_limited(&output)
    }

    fn add_drawio_args(&self, cmd: &mut Command, format: &str, output: &Path) {
        let theme = if self.dark { "dark" } else { "light" };
        cmd.args([
            "--export",
            "--format",
            format,
            "--page-index",
            "1",
            "--transparent",
            "--theme",
            theme,
            "--disable-update",
            "--no-silent-update",
        ]);
        if format == "svg" {
            cmd.arg("--embed-svg-images")
                .args(["--embed-svg-fonts", "false"]);
        } else {
            cmd.arg("--width")
                .arg(drawio_fitted_px(self.width_pt))
                .arg("--height")
                .arg(drawio_fitted_px(self.height_pt));
        }
        cmd.arg("--output").arg(output).arg(&self.input);
    }

    fn add_mermaid_args(&self, cmd: &mut Command, format: &str, output: &Path) {
        cmd.arg("--input")
            .arg(&self.input)
            .arg("--output")
            .arg(output)
            .arg("--configFile")
            .arg(self.mermaid_config_path())
            .args(["--backgroundColor", "transparent"]);
        if format == "png" {
            cmd.args(["--scale", "2"]);
        }
        if let Some(path) = &self.host.config.mermaid_puppeteer_config {
            cmd.arg("--puppeteerConfigFile")
                .arg(self.host.dir.join(path));
        }
    }
}

/// draw.io PNG export size in pixels for a viewport side in points.
fn drawio_fitted_px(pt: f32) -> String {
    (pt * 2.0).round().clamp(256.0, 2048.0).to_string()
}

impl DiagramProvider for DiagramHost {
    fn render(
        &self,
        engine: &str,
        request: &DiagramRequest<'_>,
    ) -> Result<RenderedDiagram, String> {
        if matches!(engine, "drawio" | "mermaid") {
            return self.builtin(engine, request);
        }
        let provider = self.config.providers.get(engine).ok_or_else(|| {
            format!("unknown diagram provider {engine:?}; register it in --diagram-config")
        })?;
        let mut cmd = self.command(&provider.command);
        cmd.args(&provider.args).current_dir(&self.dir);
        let work = tempfile::tempdir().map_err(|err| err.to_string())?;
        let input = serde_json::to_vec(request).map_err(|err| err.to_string())?;
        let invocation = process::Invocation {
            work: work.path(),
            input: Some(&input),
            output_file: None,
        };
        let output = process::run(cmd, invocation)?;
        protocol::decode(&output, request)
    }
}

fn strip_drawio_doctype(svg: String) -> String {
    // Drop only the fixed declaration draw.io emits. The SVG parser still rejects arbitrary DTDs.
    const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>"#;
    const DTD: &str = r#"<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">"#;
    let start = svg.strip_prefix(XML).unwrap_or(&svg).trim_start();
    match start.strip_prefix(DTD) {
        Some(body) => body.trim_start().to_owned(),
        None => svg,
    }
}

fn dark_background(color: Color) -> bool {
    0.2126 * f32::from(color.r) + 0.7152 * f32::from(color.g) + 0.0722 * f32::from(color.b) < 128.0
}
