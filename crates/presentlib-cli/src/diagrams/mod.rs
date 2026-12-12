//! Launch configured local diagram engines and validate their output.

mod media;
mod process;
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
        let drawio = engine == "drawio";
        if request.output == DiagramOutputMode::Native {
            return Err(format!(
                "{engine} supplies image output; use output=\"auto\" or \"svg\""
            ));
        }
        let executable = (if drawio { &self.config.drawio } else { &self.config.mermaid })
            .as_deref().ok_or_else(|| format!("configure {engine} in --diagram-config (see the diagram provider installation guide)"))?;
        let work = tempfile::tempdir().map_err(|err| err.to_string())?;
        let input = work.path().join(if drawio {
            "diagram.drawio"
        } else {
            "diagram.mmd"
        });
        fs::write(&input, request.source).map_err(|err| err.to_string())?;
        let dark = dark_background(request.theme.background);
        let theme = if dark { "dark" } else { "light" };
        let mermaid_json = work.path().join("mermaid.json");
        if !drawio {
            let config = serde_json::json!({
                "htmlLabels": false,
                "securityLevel": "strict",
                "deterministicIds": true,
                "deterministicIDSeed": "presentlib",
                "theme": if dark { "dark" } else { "default" },
            });
            fs::write(&mermaid_json, config.to_string()).map_err(|err| err.to_string())?;
        }
        let export = |format: &str| -> Result<Vec<u8>, String> {
            let output = work.path().join(format!("diagram.{format}"));
            let mut cmd = self.command(executable);
            if drawio {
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
                    let fitted_px = |pt: f32| (pt * 2.0).round().clamp(256.0, 2048.0).to_string();
                    cmd.arg("--width")
                        .arg(fitted_px(request.width_pt))
                        .arg("--height")
                        .arg(fitted_px(request.height_pt));
                }
                cmd.arg("--output").arg(&output).arg(&input);
            } else {
                cmd.arg("--input")
                    .arg(&input)
                    .arg("--output")
                    .arg(&output)
                    .arg("--configFile")
                    .arg(&mermaid_json)
                    .args(["--backgroundColor", "transparent"]);
                if format == "png" {
                    cmd.args(["--scale", "2"]);
                }
                if let Some(path) = &self.config.mermaid_puppeteer_config {
                    cmd.arg("--puppeteerConfigFile").arg(self.dir.join(path));
                }
            }
            process::run(cmd, work.path(), None, Some(&output))?;
            process::read_limited(&output)
        };
        let svg = String::from_utf8(export("svg")?).map_err(|err| err.to_string())?;
        let svg = if drawio {
            strip_drawio_doctype(svg)
        } else {
            svg
        };
        match media::svg_image(svg) {
            Ok(output) => Ok(RenderedDiagram {
                output,
                warning: None,
            }),
            Err(reason) if request.output == DiagramOutputMode::Auto => {
                let png = export("png").map_err(|err| {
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
        let output = process::run(cmd, work.path(), Some(&input), None)?;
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
