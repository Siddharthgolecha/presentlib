//! `presentlib dev`: a local studio server that rebuilds the deck on every file change.

mod routes;
mod studio;
mod watch;

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use cosmic_text::FontSystem;
use tokio::sync::{RwLock, broadcast};

use crate::diagrams::DiagramHost;
use studio::{StudioRevision, compile_once};

struct AppState {
    compile: Arc<presentlib_ir::security::CompileOptions>,
    input: PathBuf,
    extra_css: Vec<PathBuf>,
    template: Option<PathBuf>,
    diagram_host: DiagramHost,
    font_system: Mutex<FontSystem>,
    latest: RwLock<StudioRevision>,
    tx: broadcast::Sender<String>,
}

#[derive(clap::Args)]
pub(crate) struct DevArgs {
    /// Path to the input .html deck file
    input: PathBuf,
    /// Extra .css / .pcss stylesheet file(s) to apply (repeatable)
    #[arg(long)]
    css: Vec<PathBuf>,
    /// Optional corporate .pptx or .potx template to inherit theme, masters, and layouts from
    #[arg(long)]
    template: Option<PathBuf>,
    /// Local configuration for optional draw.io, Mermaid and custom diagram providers
    #[arg(long)]
    diagram_config: Option<PathBuf>,
    /// Port to bind the studio server on
    #[arg(short, long, default_value_t = 3030)]
    port: u16,
    /// Host address to bind
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
}

pub(crate) fn run(args: DevArgs) -> crate::pipeline::CliResult<std::process::ExitCode> {
    let diagram_host = DiagramHost::load(args.diagram_config.as_deref())?;
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(serve(
        args,
        diagram_host,
        presentlib_ir::security::compile_options(),
    ))?;
    Ok(std::process::ExitCode::SUCCESS)
}

fn studio_font_system(compile: &presentlib_ir::security::CompileOptions) -> FontSystem {
    if compile.run(presentlib_ir::security::allows_filesystem_assets) {
        FontSystem::new()
    } else {
        presentlib_fonts::bundled_font_system()
    }
}

async fn serve(
    args: DevArgs,
    diagram_host: DiagramHost,
    compile: Arc<presentlib_ir::security::CompileOptions>,
) -> Result<(), Box<dyn std::error::Error>> {
    let font_system = studio_font_system(&compile);
    let (tx, _) = broadcast::channel::<String>(16);

    let state = Arc::new(AppState {
        compile,
        input: args.input.clone(),
        extra_css: args.css,
        template: args.template,
        diagram_host,
        font_system: Mutex::new(font_system),
        latest: RwLock::new(StudioRevision::default()),
        tx,
    });

    // Initial compile
    let initial = compile_once(&state).await;
    println!("compiled {} ({})", args.input.display(), initial.summary());

    // Watch deck directory for file changes
    let watch_dir = watch::watch_dir_of(&args.input);
    watch::spawn(&state, &watch_dir)?;

    let addr: SocketAddr = format!("{}:{}", args.host, args.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let local_addr = listener.local_addr()?;
    let app = routes::build_router(state, local_addr);
    println!("presentlib Studio running at http://{addr}");
    println!("watching {} for changes...", watch_dir.display());
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use axum::extract::State;
    use axum::http::StatusCode;

    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn studio_reuses_provider_output_and_recovers_after_a_source_error() {
        let temp = tempfile::tempdir().unwrap();
        let input = temp.path().join("deck.html");
        let source = temp.path().join("source.custom");
        let config = temp.path().join("providers.json");
        std::fs::write(
            &input,
            r#"<deck><slide><diagram engine="demo" src="source.custom"></diagram></slide></deck>"#,
        )
        .unwrap();
        let response = serde_json::json!({
            "version": 1, "type": "svg",
            "svg": "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 20 10\"><rect width=\"20\" height=\"10\"/></svg>",
        });
        std::fs::write(&config, serde_json::json!({
                "providers": {"demo": {"command": "/bin/sh", "args": [
                    "-c", "echo run >> calls; if grep -q invalid; then exit 8; fi; printf '%s' \"$1\"", "demo", response.to_string()
                ]}}
            }).to_string()).unwrap();
        let (tx, _) = broadcast::channel::<String>(4);
        let state = Arc::new(AppState {
            compile: presentlib_ir::security::compile_options(),
            input,
            extra_css: Vec::new(),
            template: None,
            diagram_host: DiagramHost::load(Some(&config)).unwrap(),
            font_system: Mutex::new(FontSystem::new()),
            latest: RwLock::new(StudioRevision::default()),
            tx,
        });

        std::fs::write(&source, "valid").unwrap();
        let first = compile_once(&state).await;
        assert!(first.error.is_none(), "{:?}", first.error);
        assert_eq!(
            routes::download_pptx_handler(State(Arc::clone(&state)))
                .await
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            std::fs::read_to_string(temp.path().join("calls"))
                .unwrap()
                .lines()
                .count(),
            1
        );

        std::fs::write(&source, "invalid").unwrap();
        let failed = compile_once(&state).await;
        assert!(failed.error.is_some());
        assert_eq!(failed.slides[0].svg, first.slides[0].svg);
        assert_eq!(
            routes::download_pptx_handler(State(Arc::clone(&state)))
                .await
                .status(),
            StatusCode::CONFLICT
        );

        std::fs::write(&source, "valid again").unwrap();
        let recovered = compile_once(&state).await;
        assert!(recovered.error.is_none());
        assert_eq!(
            routes::download_pptx_handler(State(state)).await.status(),
            StatusCode::OK
        );
        assert_eq!(
            std::fs::read_to_string(temp.path().join("calls"))
                .unwrap()
                .lines()
                .count(),
            3
        );
    }
}
