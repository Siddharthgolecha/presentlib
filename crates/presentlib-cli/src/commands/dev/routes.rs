//! HTTP and WebSocket routes of the studio server, with Host/Origin validation.

use std::net::SocketAddr;
use std::path::{Component, Path};
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use axum::{Extension, Json, Router};
use presentlib_pptx::render_pptx_bytes;
use presentlib_svg::playback::LayerMode;

use super::AppState;
use crate::pipeline::{file_stem_or_deck, parent_or_cwd};

const STUDIO_HTML: &str = include_str!("../../studio.html");

pub(super) fn build_router(state: Arc<AppState>, addr: SocketAddr) -> Router {
    Router::new()
        .route("/", get(index_handler))
        .route("/api/state", get(state_handler))
        .route(
            "/api/playback/{revision}/{index}/{mode}",
            get(playback_handler),
        )
        .route("/player/{asset}", get(player_asset))
        .route("/api/download.pptx", get(download_pptx_handler))
        .route("/ws", get(ws_handler))
        .route("/{*path}", get(asset_handler))
        .with_state(state)
        .layer(middleware::from_fn(validate_host_header))
        .layer(Extension(addr))
}

fn allowed_host_header(host: &str, addr: SocketAddr) -> bool {
    let port = addr.port();
    if addr.ip().is_loopback() {
        host.eq_ignore_ascii_case(&format!("127.0.0.1:{port}"))
            || host.eq_ignore_ascii_case(&format!("localhost:{port}"))
            || host.eq_ignore_ascii_case(&format!("[::1]:{port}"))
    } else {
        host.eq_ignore_ascii_case(&addr.to_string())
    }
}

async fn validate_host_header(
    Extension(addr): Extension<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let valid = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|host| allowed_host_header(host, addr));
    if !valid {
        return StatusCode::FORBIDDEN.into_response();
    }
    next.run(req).await
}

async fn index_handler() -> Response {
    (
        [
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::X_FRAME_OPTIONS, "DENY"),
            (
                header::CONTENT_SECURITY_POLICY,
                "frame-ancestors 'none'; object-src 'none'; base-uri 'none'",
            ),
        ],
        Html(STUDIO_HTML),
    )
        .into_response()
}

async fn player_asset(AxumPath(asset): AxumPath<String>) -> Response {
    let (content_type, body) = match asset.as_str() {
        "player.mjs" => ("text/javascript", include_str!("../../player/player.mjs")),
        "effects.mjs" => ("text/javascript", include_str!("../../player/effects.mjs")),
        "object-player.mjs" => (
            "text/javascript",
            include_str!("../../player/object-player.mjs"),
        ),
        "object-effects.mjs" => (
            "text/javascript",
            include_str!("../../player/object-effects.mjs"),
        ),
        "object-scene.mjs" => (
            "text/javascript",
            include_str!("../../player/object-scene.mjs"),
        ),
        "transitions.css" => ("text/css", include_str!("../../player/transitions.css")),
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body,
    )
        .into_response()
}

async fn playback_handler(
    State(state): State<Arc<AppState>>,
    AxumPath((revision, index, mode)): AxumPath<(u64, usize, LayerMode)>,
) -> Response {
    match super::studio::artwork(state, revision, index, mode).await {
        Ok(artwork) => (
            [
                (header::CACHE_CONTROL, "no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            Json(artwork),
        )
            .into_response(),
        Err(error) => (StatusCode::CONFLICT, error).into_response(),
    }
}

async fn state_handler(State(state): State<Arc<AppState>>) -> Response {
    let current = state.latest.read().await.preview.clone();
    match serde_json::to_string(&current) {
        Ok(json) => (
            [
                (header::CONTENT_TYPE, "application/json"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
                (header::CACHE_CONTROL, "no-store"),
            ],
            json,
        )
            .into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

pub(super) async fn download_pptx_handler(State(state): State<Arc<AppState>>) -> Response {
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
        Ok(data) => pptx_download_response(&state, data),
        Err(err) => (StatusCode::BAD_REQUEST, err).into_response(),
    }
}

fn pptx_download_response(state: &AppState, data: Vec<u8>) -> Response {
    let filename = safe_download_name(file_stem_or_deck(&state.input));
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
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        data,
    )
        .into_response()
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
    let Some(host) = origin.strip_prefix("http://") else {
        return false;
    };
    allowed_host_header(host, addr)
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

fn mime_for_path(path: &Path) -> Option<&'static str> {
    Some(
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
            _ => return None,
        },
    )
}

fn has_hidden_component(path: &Path) -> bool {
    path.components().any(|c| match c {
        Component::Normal(s) => s.to_str().is_some_and(|name| name.starts_with('.')),
        Component::ParentDir | Component::RootDir | Component::Prefix(_) => true,
        Component::CurDir => false,
    })
}

async fn asset_handler(
    AxumPath(rel): AxumPath<String>,
    State(state): State<Arc<AppState>>,
) -> Response {
    let rel_path = Path::new(&rel);
    if rel.is_empty() || has_hidden_component(rel_path) {
        return StatusCode::FORBIDDEN.into_response();
    }

    let base_dir = parent_or_cwd(&state.input);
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
            let Some(mime) = mime_for_path(&path) else {
                return StatusCode::FORBIDDEN.into_response();
            };
            asset_response(mime, bytes)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            StatusCode::NOT_FOUND.into_response()
        }
        _ => StatusCode::FORBIDDEN.into_response(),
    }
}

fn asset_response(mime: &'static str, bytes: Vec<u8>) -> Response {
    (
        [
            (header::CONTENT_TYPE, mime),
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

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use cosmic_text::FontSystem;
    use tokio::sync::{RwLock, broadcast};

    use super::*;
    use crate::commands::dev::studio::StudioRevision;
    use crate::diagrams::DiagramHost;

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
    async fn http_get_with_host(addr: SocketAddr, path: &str, host: &str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).await.unwrap();
        String::from_utf8_lossy(&buf).to_string()
    }

    async fn http_get(addr: SocketAddr, path: &str) -> String {
        http_get_with_host(addr, path, &addr.to_string()).await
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
            let _ = axum::serve(listener, build_router(state, addr)).await;
        });

        let index_http = http_get(addr, "/").await;
        assert!(index_http.starts_with("HTTP/1.1 200 OK"), "{index_http}");
        assert!(index_http.contains("presentlib Studio"));
        assert!(
            index_http
                .to_ascii_lowercase()
                .contains("x-frame-options: deny"),
            "{index_http}"
        );

        let asset_http = http_get(addr, "/assets/sample.png").await;
        assert!(asset_http.starts_with("HTTP/1.1 200 OK"), "{asset_http}");
        assert!(
            asset_http
                .to_ascii_lowercase()
                .contains("content-type: image/png"),
            "{asset_http}"
        );

        // Reject DNS rebinding Host headers, dotfiles, and non-asset extensions
        let rebind = http_get_with_host(addr, "/api/state", "evil.example:3030").await;
        assert!(rebind.starts_with("HTTP/1.1 403"), "{rebind}");

        std::fs::write(dir.join(".env"), "SECRET=1").unwrap();
        std::fs::write(dir.join("notes.txt"), "private").unwrap();
        let dotfile = http_get(addr, "/.env").await;
        assert!(dotfile.starts_with("HTTP/1.1 403"), "{dotfile}");
        let non_asset = http_get(addr, "/notes.txt").await;
        assert!(non_asset.starts_with("HTTP/1.1 403"), "{non_asset}");

        server.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn allowed_ws_origin_matches_loopback_hosts_only() {
        let addr: SocketAddr = "127.0.0.1:4173".parse().unwrap();
        assert!(allowed_ws_origin("http://127.0.0.1:4173", addr));
        assert!(allowed_ws_origin("http://localhost:4173", addr));
        assert!(allowed_ws_origin("http://[::1]:4173", addr));
        assert!(!allowed_ws_origin("http://evil.example:4173", addr));
        assert!(!allowed_ws_origin("http://localhost:9999", addr));
    }
}
