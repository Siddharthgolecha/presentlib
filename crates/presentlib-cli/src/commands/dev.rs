use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, State};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use cosmic_text::FontSystem;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use presentlib_ir::Diagnostic;
use presentlib_layout::{LayoutOptions, layout_deck_with};
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs_with_fonts};
use serde::Serialize;
use tokio::sync::{RwLock, broadcast};

const STUDIO_HTML: &str = include_str!("../studio.html");

#[derive(Debug, Clone, Serialize)]
pub struct SlidePayload {
    pub index: usize,
    pub name: Option<String>,
    pub notes: Option<String>,
    pub svg: String,
    pub svg_boxes: String,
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
}

struct AppState {
    input: PathBuf,
    extra_css: Vec<PathBuf>,
    template: Option<PathBuf>,
    font_system: Mutex<FontSystem>,
    latest: RwLock<StudioState>,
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
    /// Port to bind the studio server on
    #[arg(short, long, default_value_t = 3030)]
    port: u16,
    /// Host address to bind
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
}

pub(crate) fn run(args: DevArgs) -> crate::pipeline::CliResult<std::process::ExitCode> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(serve(
        args.input,
        args.css,
        args.template,
        args.host,
        args.port,
    ))?;
    Ok(std::process::ExitCode::SUCCESS)
}

/// File extensions whose changes trigger a rebuild.
const WATCHED_EXTENSIONS: &[&str] = &[
    "html", "htm", "css", "pcss", "js", "json", "csv", "png", "jpg", "jpeg", "gif", "webp", "svg",
];

/// True for create/modify/remove events touching a deck source or asset file.
fn is_relevant_event(event: &notify::Event) -> bool {
    matches!(
        event.kind,
        EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
    ) && event.paths.iter().any(|p| {
        p.extension()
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
) -> Result<(), Box<dyn std::error::Error>> {
    let font_system = FontSystem::new();
    let (tx, _) = broadcast::channel::<String>(16);

    let state = Arc::new(AppState {
        input: input.clone(),
        extra_css,
        template,
        font_system: Mutex::new(font_system),
        latest: RwLock::new(StudioState {
            title: None,
            width_pt: 960.0,
            height_pt: 540.0,
            build_ms: 0.0,
            error: None,
            diagnostics: Vec::new(),
            slides: Vec::new(),
        }),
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
    let mut watcher: RecommendedWatcher =
        notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res
                && is_relevant_event(&event)
            {
                let _ = fs_tx.send(());
            }
        })?;
    watcher.watch(&watch_dir, RecursiveMode::Recursive)?;

    spawn_rebuild_task(&state, watcher, fs_rx);

    let app = build_router(state);

    let addr: SocketAddr = format!("{host}:{port}").parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    println!("presentlib Studio running at http://{addr}");
    println!("watching {} for changes...", watch_dir.display());
    axum::serve(listener, app).await?;
    Ok(())
}

async fn compile_once(state: &Arc<AppState>) -> StudioState {
    let t0 = Instant::now();
    let result: Result<_, String> = {
        let mut fonts = state
            .font_system
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        parse_deck_file(&state.input)
            .map_err(|e| e.to_string())
            .and_then(|mut deck| {
                crate::pipeline::append_extra_css(&mut deck, &state.extra_css)
                    .map_err(|e| e.to_string())?;
                crate::pipeline::apply_template_override(&mut deck, state.template.as_deref())
                    .map_err(|e| e.to_string())?;
                let styled = style_deck(&deck);
                let laid = layout_deck_with(
                    &styled,
                    LayoutOptions {
                        base_dir: state.input.parent(),
                        font_system: Some(&mut fonts),
                    },
                );
                let base_dir = state.input.parent().map(PathBuf::from);
                let svgs = render_deck_svgs_with_fonts(
                    &laid,
                    &mut fonts,
                    SvgOptions {
                        show_boxes: false,
                        base_dir: base_dir.clone(),
                    },
                );
                let svgs_boxes = render_deck_svgs_with_fonts(
                    &laid,
                    &mut fonts,
                    SvgOptions {
                        show_boxes: true,
                        base_dir,
                    },
                );
                Ok((laid, svgs, svgs_boxes))
            })
    };
    let build_ms = t0.elapsed().as_secs_f64() * 1000.0;

    let next = match result {
        Ok((laid, svgs, svgs_boxes)) => {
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
                })
                .collect();
            StudioState {
                title: laid.title,
                width_pt: laid.width_pt,
                height_pt: laid.height_pt,
                build_ms,
                error: None,
                diagnostics: laid.diagnostics,
                slides,
            }
        }
        Err(err) => {
            let mut prev = state.latest.read().await.clone();
            prev.build_ms = build_ms;
            prev.error = Some(err.to_string());
            prev
        }
    };

    *state.latest.write().await = next.clone();
    next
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
    let current = state.latest.read().await.clone();
    match serde_json::to_string(&current) {
        Ok(json) => ([(header::CONTENT_TYPE, "application/json")], json).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn download_pptx_handler(State(state): State<Arc<AppState>>) -> Response {
    let bytes = {
        let mut fonts = state
            .font_system
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        parse_deck_file(&state.input)
            .map_err(|e| e.to_string())
            .and_then(|mut deck| {
                crate::pipeline::append_extra_css(&mut deck, &state.extra_css)
                    .map_err(|e| e.to_string())?;
                crate::pipeline::apply_template_override(&mut deck, state.template.as_deref())
                    .map_err(|e| e.to_string())?;
                let styled = style_deck(&deck);
                let laid = layout_deck_with(
                    &styled,
                    LayoutOptions {
                        base_dir: state.input.parent(),
                        font_system: Some(&mut fonts),
                    },
                );
                render_pptx_bytes(&laid, state.input.parent()).map_err(|e| e.to_string())
            })
    };

    match bytes {
        Ok(data) => {
            let filename = state
                .input
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("deck");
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

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> Response {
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
    let Ok(canonical_base) = std::fs::canonicalize(base_dir) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(canonical) = std::fs::canonicalize(base_dir.join(rel_path)) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !canonical.starts_with(&canonical_base) || !canonical.is_file() {
        return StatusCode::FORBIDDEN.into_response();
    }

    match std::fs::read(&canonical) {
        Ok(bytes) => (
            [
                (header::CONTENT_TYPE, mime_for_path(&canonical)),
                (header::CACHE_CONTROL, "no-cache"),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            input: dir.join("deck.html"),
            extra_css: Vec::new(),
            template: None,
            font_system: Mutex::new(FontSystem::new()),
            latest: RwLock::new(StudioState {
                title: None,
                width_pt: 960.0,
                height_pt: 540.0,
                build_ms: 0.0,
                error: None,
                diagnostics: Vec::new(),
                slides: Vec::new(),
            }),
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
