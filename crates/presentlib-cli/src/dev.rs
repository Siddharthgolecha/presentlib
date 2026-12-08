use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::http::{StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use cosmic_text::FontSystem;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use presentlib_ir::Diagnostic;
use presentlib_layout::layout_deck_with_fonts;
use presentlib_parse::parse_deck_file;
use presentlib_pptx::render_pptx_bytes;
use presentlib_style::style_deck;
use presentlib_svg::{SvgOptions, render_deck_svgs_with_fonts};
use serde::Serialize;
use tokio::sync::{RwLock, broadcast};

const STUDIO_HTML: &str = include_str!("studio.html");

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
    font_system: Mutex<FontSystem>,
    latest: RwLock<StudioState>,
    tx: broadcast::Sender<String>,
}

pub fn run_dev_server(
    input: PathBuf,
    extra_css: Vec<PathBuf>,
    host: String,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    rt.block_on(serve(input, extra_css, host, port))
}

async fn serve(
    input: PathBuf,
    extra_css: Vec<PathBuf>,
    host: String,
    port: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    let font_system = FontSystem::new();
    let (tx, _) = broadcast::channel::<String>(16);

    let state = Arc::new(AppState {
        input: input.clone(),
        extra_css,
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
    let watch_dir = input
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();

    let (fs_tx, mut fs_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
    let mut watcher: RecommendedWatcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(event) = res
            && matches!(
                event.kind,
                EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
            )
        {
            let relevant = event.paths.iter().any(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|ext| {
                        matches!(
                            ext.to_ascii_lowercase().as_str(),
                            "html" | "htm" | "css" | "pcss" | "js" | "json" | "csv"
                        )
                    })
            });
            if relevant {
                let _ = fs_tx.send(());
            }
        }
    })?;
    watcher.watch(&watch_dir, RecursiveMode::Recursive)?;

    // Debounced rebuild task
    let rebuild_state = Arc::clone(&state);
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

    let app = Router::new()
        .route("/", get(index_handler))
        .route("/api/state", get(state_handler))
        .route("/api/download.pptx", get(download_pptx_handler))
        .route("/ws", get(ws_handler))
        .with_state(state);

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
        let mut fonts = state.font_system.lock().expect("font_system lock");
        parse_deck_file(&state.input)
            .map_err(|e| e.to_string())
            .and_then(|mut deck| {
                crate::append_extra_css(&mut deck, &state.extra_css).map_err(|e| e.to_string())?;
                let styled = style_deck(&deck);
                let laid = layout_deck_with_fonts(&styled, &mut fonts);
                let svgs = render_deck_svgs_with_fonts(&laid, &mut fonts, SvgOptions { show_boxes: false });
                let svgs_boxes = render_deck_svgs_with_fonts(&laid, &mut fonts, SvgOptions { show_boxes: true });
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
        let mut fonts = state.font_system.lock().expect("font_system lock");
        parse_deck_file(&state.input)
            .map_err(|e| e.to_string())
            .and_then(|mut deck| {
                crate::append_extra_css(&mut deck, &state.extra_css).map_err(|e| e.to_string())?;
                let styled = style_deck(&deck);
                let laid = layout_deck_with_fonts(&styled, &mut fonts);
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

async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> Response {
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
