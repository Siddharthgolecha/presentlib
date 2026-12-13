use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Router};
use cosmic_text::FontSystem;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use presentlib_ir::{Diagnostic, SlideSection};
use presentlib_layout::{LayoutDeck, LayoutOptions};
use presentlib_pptx::render_pptx_bytes;
use presentlib_svg::{SvgOptions, render_deck_svgs_with_fonts};
use serde::Serialize;
use tokio::sync::{RwLock, broadcast};

use crate::diagrams::DiagramHost;
use crate::pipeline::{compile_layout_with, has_errors};

use super::dev_inspect::{self, InspectObject};

const STUDIO_HTML: &str = include_str!("../studio.html");

#[derive(Debug, Clone, Serialize)]
pub struct SlidePayload {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub svg: String,
    pub svg_boxes: String,
    objects: Vec<InspectObject>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StudioState {
    pub title: Option<String>,
    pub width_pt: f32,
    pub height_pt: f32,
    pub build_ms: f64,
    pub error: Option<String>,
    pub diagnostics: Vec<Diagnostic>,
    pub slides: Vec<SlidePayload>,
    pub sections: Vec<SlideSection>,
}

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

struct StudioRevision {
    preview: StudioState,
    layout: Option<Arc<LayoutDeck>>,
}

impl Default for StudioRevision {
    fn default() -> Self {
        Self {
            preview: StudioState {
                title: None,
                width_pt: 960.0,
                height_pt: 540.0,
                build_ms: 0.0,
                error: None,
                diagnostics: Vec::new(),
                slides: Vec::new(),
                sections: Vec::new(),
            },
            layout: None,
        }
    }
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
        args.input,
        args.css,
        args.template,
        args.host,
        args.port,
        diagram_host,
        presentlib_ir::security::compile_options(),
    ))?;
    Ok(std::process::ExitCode::SUCCESS)
}

/// File extensions whose changes trigger a rebuild.
const WATCHED_EXTENSIONS: &[&str] = &[
    "html", "htm", "css", "pcss", "js", "json", "csv", "png", "jpg", "jpeg", "gif", "webp", "svg",
    "drawio", "dio", "xml", "mmd", "mermaid", "mjs", "cjs",
];

/// True for create/modify/remove events touching a deck source or asset file.
fn is_relevant_event(event: &notify::Event, custom_sources: bool) -> bool {
    matches!(
        event.kind,
        EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
    ) && event.paths.iter().any(|p| {
        if p.components().any(|part| matches!(part, Component::Normal(dir) if matches!(dir.to_str(), Some(".git" | "node_modules" | "target")))) {
            return false;
        }
        custom_sources || p.extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| WATCHED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
    })
}

/// Directory containing the deck, falling back to the current directory.
fn watch_dir_of(input: &Path) -> PathBuf {
    input
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf()
}

/// Rebuild after each (debounced) file-change signal and broadcast the result to clients.
fn spawn_rebuild_task(
    state: &Arc<AppState>,
    watcher: RecommendedWatcher,
    mut fs_rx: tokio::sync::mpsc::UnboundedReceiver<()>,
) {
    let rebuild_state = Arc::clone(state);
    tokio::spawn(async move {
        let _keep_watcher_alive = watcher;
        while fs_rx.recv().await.is_some() {
            // Debounce bursty editor saves (50ms)
            tokio::time::sleep(Duration::from_millis(50)).await;
            while fs_rx.try_recv().is_ok() {}

            let next = compile_once(&rebuild_state).await;
            if let Some(err) = &next.error {
                eprintln!("rebuild error: {err}");
            } else {
                println!(
                    "rebuilt {} ({} slides in {:.1}ms, {} warnings)",
                    rebuild_state.input.display(),
                    next.slides.len(),
                    next.build_ms,
                    next.diagnostics.len()
                );
            }
            if let Ok(json) = serde_json::to_string(&next) {
                let _ = rebuild_state.tx.send(json);
            }
        }
    });
}

async fn serve(
    input: PathBuf,
    extra_css: Vec<PathBuf>,
    template: Option<PathBuf>,
    host: String,
    port: u16,
    diagram_host: DiagramHost,
    compile: Arc<presentlib_ir::security::CompileOptions>,
) -> Result<(), Box<dyn std::error::Error>> {
    let font_system = FontSystem::new();
    let (tx, _) = broadcast::channel::<String>(16);

    let state = Arc::new(AppState {
        compile,
        input: input.clone(),
        extra_css,
        template,
        diagram_host,
        font_system: Mutex::new(font_system),
        latest: RwLock::new(StudioRevision::default()),
        tx,
    });

    // Initial compile
    let initial = compile_once(&state).await;
    println!(
        "compiled {} ({} slides in {:.1}ms, {} warnings)",
        input.display(),
        initial.slides.len(),
        initial.build_ms,
        initial.diagnostics.len()
    );

    // Watch deck directory for file changes
    let watch_dir = watch_dir_of(&input);
    let (fs_tx, fs_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
    let custom_sources = state.diagram_host.has_custom_providers();
    let mut watcher: RecommendedWatcher =
        notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res
                && is_relevant_event(&event, custom_sources)
            {
                let _ = fs_tx.send(());
            }
        })?;
    watcher.watch(&watch_dir, RecursiveMode::Recursive)?;

    spawn_rebuild_task(&state, watcher, fs_rx);

    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let app = build_router(state).layer(Extension(listener.local_addr()?));
    println!("presentlib Studio running at http://{addr}");
    println!("watching {} for changes...", watch_dir.display());
    axum::serve(listener, app).await?;
    Ok(())
}

async fn compile_once(state: &Arc<AppState>) -> StudioState {
    let t0 = Instant::now();
    state.latest.write().await.layout = None;
    let build_state = Arc::clone(state);
    let result = tokio::task::spawn_blocking(move || {
        build_state.compile.run(|| build_revision(&build_state))
    })
    .await
    .map_err(|err| err.to_string())
    .and_then(|result| result);
    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let mut latest = state.latest.write().await;
    match result {
        Ok(revision) => *latest = revision,
        Err(err) => {
            latest.preview.error = Some(err);
        }
    }
    latest.preview.build_ms = build_ms;
    latest.preview.clone()
}

fn build_revision(state: &AppState) -> Result<StudioRevision, String> {
    let mut fonts = state
        .font_system
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let base_dir = state.input.parent();
    let laid = compile_layout_with(
        &state.input,
        &state.extra_css,
        state.template.as_deref(),
        LayoutOptions {
            base_dir,
            font_system: Some(&mut fonts),
            ..Default::default()
        },
        Some(&state.diagram_host),
    )
    .map_err(|err| err.to_string())?;
    if has_errors(&laid.diagnostics) {
        let errors = laid
            .diagnostics
            .iter()
            .filter(|d| d.level == presentlib_ir::DiagnosticLevel::Error)
            .map(|d| {
                d.slide.map_or_else(
                    || d.message.clone(),
                    |n| format!("slide {n}: {}", d.message),
                )
            })
            .collect::<Vec<_>>();
        return Err(errors.join("\n"));
    }
    let render = |fonts: &mut FontSystem, show_boxes| {
        render_deck_svgs_with_fonts(
            &laid,
            fonts,
            SvgOptions {
                show_boxes,
                base_dir: base_dir.map(PathBuf::from),
                ..Default::default()
            },
        )
    };
    let svgs = render(&mut fonts, false);
    let svgs_boxes = render(&mut fonts, true);
    let slides = laid
        .slides
        .iter()
        .zip(svgs.into_iter().zip(svgs_boxes))
        .map(|(s, (svg, svg_boxes))| SlidePayload {
            index: s.index,
            name: s.name.clone(),
            notes: s.notes.clone(),
            svg,
            svg_boxes,
            objects: dev_inspect::objects(&s.root, base_dir),
        })
        .collect();
    Ok(StudioRevision {
        preview: StudioState {
            title: laid.title.clone(),
            width_pt: laid.width_pt,
            height_pt: laid.height_pt,
            build_ms: 0.0,
            error: None,
            diagnostics: laid.diagnostics.clone(),
            sections: laid.sections.clone(),
            slides,
        },
        layout: Some(Arc::new(laid)),
    })
}

fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/api/state", get(state_handler))
        .route("/api/download.pptx", get(download_pptx_handler))
        .route("/ws", get(ws_handler))
        .route("/{*path}", get(asset_handler))
        .with_state(state)
}

async fn index_handler() -> Html<&'static str> {
    Html(STUDIO_HTML)
}

async fn state_handler(State(state): State<Arc<AppState>>) -> Response {
    let current = state.latest.read().await.preview.clone();
    match serde_json::to_string(&current) {
        Ok(json) => ([(header::CONTENT_TYPE, "application/json")], json).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn download_pptx_handler(State(state): State<Arc<AppState>>) -> Response {
    let layout = state.latest.read().await.layout.clone();
    let Some(layout) = layout else {
        return (
            StatusCode::CONFLICT,
            "No successful build for the current preview revision",
        )
            .into_response();
    };
    let input = state.input.clone();
    let compile = Arc::clone(&state.compile);
    let bytes = tokio::task::spawn_blocking(move || {
        compile.run(|| render_pptx_bytes(&layout, input.parent()).map_err(|err| err.to_string()))
    })
    .await
    .map_err(|err| err.to_string())
    .and_then(|result| result);

    match bytes {
        Ok(data) => {
            let filename = state
                .input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("deck");
            let filename = safe_download_name(filename);
            (
                [
                    (
                        header::CONTENT_TYPE,
                        "application/vnd.openxmlformats-officedocument.presentationml.presentation"
                            .to_string(),
                    ),
                    (
                        header::CONTENT_DISPOSITION,
                        format!("attachment; filename=\"{filename}.pptx\""),
                    ),
                ],
                data,
            )
                .into_response()
        }
        Err(err) => (StatusCode::BAD_REQUEST, err).into_response(),
    }
}

fn safe_download_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.trim_matches(['.', ' ']).is_empty() {
        "deck".into()
    } else {
        safe
    }
}

fn allowed_ws_origin(origin: &str, addr: SocketAddr) -> bool {
    if origin == format!("http://{addr}") {
        return true;
    }
    addr.ip().is_loopback() && origin == format!("http://localhost:{}", addr.port())
}

async fn ws_handler(
    ws: WebSocketUpgrade,
    Extension(addr): Extension<SocketAddr>,
    headers: HeaderMap,
    State(state): State<Arc<AppState>>,
) -> Response {
    if let Some(origin) = headers.get(header::ORIGIN)
        && !origin
            .to_str()
            .is_ok_and(|value| allowed_ws_origin(value, addr))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.tx.subscribe();
    while let Ok(msg) = rx.recv().await {
        if socket.send(Message::Text(msg.into())).await.is_err() {
            break;
        }
    }
}

fn mime_for_path(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("css") => "text/css; charset=utf-8",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        _ => "application/octet-stream",
    }
}

async fn asset_handler(
    AxumPath(rel): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let rel_path = Path::new(&rel);
    if rel.is_empty()
        || rel_path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
    {
        return StatusCode::FORBIDDEN.into_response();
    }

    let base_dir = state
        .input
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    match state
        .compile
        .run(|| presentlib_ir::security::read_asset(Some(base_dir), rel_path))
    {
        Ok((path, bytes))
            if presentlib_ir::security::validate_package_part(
                path.to_str().unwrap_or(""),
                &bytes,
            ) =>
        {
            (
                [
                    (header::CONTENT_TYPE, mime_for_path(&path)),
                    (header::CACHE_CONTROL, "no-cache"),
                    (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                    (
                        header::CONTENT_SECURITY_POLICY,
                        "sandbox; default-src 'none'",
                    ),
                ],
                bytes,
            )
                .into_response()
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            StatusCode::NOT_FOUND.into_response()
        }
        _ => StatusCode::FORBIDDEN.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_cross_origin_websocket_and_unsafe_header_filename() {
        let addr: SocketAddr = "127.0.0.1:3030".parse().unwrap();
        assert!(allowed_ws_origin("http://127.0.0.1:3030", addr));
        assert!(allowed_ws_origin("http://localhost:3030", addr));
        assert!(!allowed_ws_origin("http://example.org:3030", addr));
        assert!(!allowed_ws_origin("null", addr));
        assert!(!allowed_ws_origin("http://localhost:3031", addr));
        assert_eq!(safe_download_name("test\"\nname"), "test__name");
    }

    /// Minimal HTTP/1.1 GET against `addr`, returning the raw response.
    async fn http_get(addr: SocketAddr, path: &str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.unwrap();
        String::from_utf8_lossy(&buf).to_string()
    }

    #[tokio::test]
    async fn asset_handler_serves_deck_images_and_blocks_traversal() {
        let dir =
            std::env::temp_dir().join(format!("presentlib-dev-asset-test-{}", std::process::id()));
        let assets = dir.join("assets");
        std::fs::create_dir_all(&assets).unwrap();
        let img_path = assets.join("sample.png");
        let fake_png = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        std::fs::write(&img_path, fake_png).unwrap();

        let (tx, _) = broadcast::channel::<String>(4);
        let state = Arc::new(AppState {
            compile: presentlib_ir::security::compile_options(),
            input: dir.join("deck.html"),
            extra_css: Vec::new(),
            template: None,
            diagram_host: DiagramHost::default(),
            font_system: Mutex::new(FontSystem::new()),
            latest: RwLock::new(StudioRevision::default()),
            tx,
        });

        let ok_resp = asset_handler(
            AxumPath("assets/sample.png".to_string()),
            State(Arc::clone(&state)),
        )
        .await;
        assert_eq!(ok_resp.status(), StatusCode::OK);
        assert_eq!(
            ok_resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "image/png"
        );
        assert_eq!(
            ok_resp.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-cache"
        );

        let bad_resp = asset_handler(
            AxumPath("../etc/passwd".to_string()),
            State(Arc::clone(&state)),
        )
        .await;
        assert_eq!(bad_resp.status(), StatusCode::FORBIDDEN);

        let missing_resp = asset_handler(
            AxumPath("assets/missing.png".to_string()),
            State(Arc::clone(&state)),
        )
        .await;
        assert_eq!(missing_resp.status(), StatusCode::NOT_FOUND);

        // End-to-end HTTP check through the live axum Router (verifies `/{*path}` syntax and priority)
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, build_router(state)).await;
        });

        let index_http = http_get(addr, "/").await;
        assert!(index_http.starts_with("HTTP/1.1 200 OK"), "{index_http}");
        assert!(index_http.contains("presentlib Studio"));

        let asset_http = http_get(addr, "/assets/sample.png").await;
        assert!(asset_http.starts_with("HTTP/1.1 200 OK"), "{asset_http}");
        assert!(
            asset_http
                .to_ascii_lowercase()
                .contains("content-type: image/png"),
            "{asset_http}"
        );

        server.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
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
        download_pptx_handler(State(Arc::clone(&state)))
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
        download_pptx_handler(State(Arc::clone(&state)))
            .await
            .status(),
        StatusCode::CONFLICT
    );

    std::fs::write(&source, "valid again").unwrap();
    let recovered = compile_once(&state).await;
    assert!(recovered.error.is_none());
    assert_eq!(
        download_pptx_handler(State(state)).await.status(),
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
