//! HTTP and WebSocket routes of the studio server, with Host/Origin validation.

use std::net::SocketAddr;
use std::path::{Component, Path};
use std::sync::Arc;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path as AxumPath, Request, State};
use axum::http::{StatusCode, header};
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
        .layer(middleware::from_fn(validate_browser_request))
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

async fn validate_browser_request(
    Extension(addr): Extension<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let headers = req.headers();
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .filter(|host| allowed_host_header(host, addr))
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let same_origin = headers.get_all(header::ORIGIN).iter().all(|origin| {
        origin
            .to_str()
            .ok()
            .and_then(|s| s.strip_prefix("http://"))
            .is_some_and(|origin_host| origin_host.eq_ignore_ascii_case(host))
    });
    let opening_studio = req.uri().path() == "/"
        && headers
            .get("sec-fetch-mode")
            .is_some_and(|mode| mode == "navigate");
    let local_request = headers
        .get_all("sec-fetch-site")
        .iter()
        .all(|site| site == "same-origin" || site == "none");
    if !same_origin || !(opening_studio || local_request) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    response.headers_mut().insert(
        "cross-origin-resource-policy",
        header::HeaderValue::from_static("same-origin"),
    );
    response
}

async fn index_handler() -> Response {
    (
        [
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::X_FRAME_OPTIONS, "DENY"),
            (
                header::CONTENT_SECURITY_POLICY,
                concat!(
                    "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; ",
                    "img-src 'self' data: blob:; media-src blob:; connect-src 'self'; ",
                    "frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
                ),
            ),
        ],
        Html(STUDIO_HTML),
    )
        .into_response()
}

async fn player_asset(AxumPath(asset): AxumPath<String>) -> Response {
    let (content_type, body) = match asset.as_str() {
        "studio.mjs" => ("text/javascript", include_str!("../../player/studio.mjs")),
        "player.mjs" => ("text/javascript", include_str!("../../player/player.mjs")),
        "navigation.mjs" => (
            "text/javascript",
            include_str!("../../player/navigation.mjs"),
        ),
        "audio.mjs" => ("text/javascript", include_str!("../../player/audio.mjs")),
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

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<Arc<AppState>>) -> Response {
    ws.max_frame_size(1024)
        .max_message_size(1024)
        .on_upgrade(|socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    let mut rx = state.tx.subscribe();
    loop {
        tokio::select! {
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {},
                _ => break,
            },
            outgoing = rx.recv() => match outgoing {
                Ok(msg) => {
                    if !matches!(tokio::time::timeout(
                        std::time::Duration::from_secs(5),
                        socket.send(Message::Text(msg.into()))
                    ).await, Ok(Ok(()))) {
                        break;
                    }
                }
                Err(_) => break,
            },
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
    let Some(mime) = mime_for_path(rel_path) else {
        return StatusCode::FORBIDDEN.into_response();
    };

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
            if mime_for_path(&path) != Some(mime) {
                return StatusCode::FORBIDDEN.into_response();
            }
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
    fn rejects_unsafe_header_filename() {
        assert_eq!(safe_download_name("test\"\nname"), "test__name");
    }

    /// Minimal HTTP/1.1 GET against `addr`, returning the raw response.
    async fn http_get_with_host(addr: SocketAddr, path: &str, host: &str) -> String {
        http_get_with_headers(addr, path, host, "").await
    }

    async fn http_get_with_headers(
        addr: SocketAddr,
        path: &str,
        host: &str,
        headers: &str,
    ) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req =
            format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n{headers}\r\n");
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
        let updates = state.tx.clone();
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
        assert!(index_http.contains("script-src 'self'"));
        assert!(index_http.contains(r#"src="/player/studio.mjs""#));
        let script_http = http_get(addr, "/player/studio.mjs").await;
        assert!(script_http.starts_with("HTTP/1.1 200 OK"));
        assert!(script_http.contains("content-type: text/javascript"));
        let navigation_http = http_get(addr, "/player/navigation.mjs").await;
        assert!(navigation_http.starts_with("HTTP/1.1 200 OK"));
        assert!(navigation_http.contains("content-type: text/javascript"));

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

        for headers in [
            "Sec-Fetch-Site: cross-site\r\n",
            "Sec-Fetch-Site: same-site\r\n",
            "Origin: https://example.com\r\n",
        ] {
            for path in [
                "/api/state",
                "/api/download.pptx",
                "/ws",
                "/assets/sample.png",
            ] {
                let response = http_get_with_headers(addr, path, &addr.to_string(), headers).await;
                assert!(response.starts_with("HTTP/1.1 403"), "{response}");
            }
        }
        let headers = format!("Origin: http://{addr}\r\nSec-Fetch-Site: same-origin\r\n");
        let state_http =
            http_get_with_headers(addr, "/api/state", &addr.to_string(), &headers).await;
        assert!(state_http.starts_with("HTTP/1.1 200 OK"));
        assert!(state_http.contains("cross-origin-resource-policy: same-origin"));

        std::fs::write(dir.join(".env"), "SECRET=1").unwrap();
        std::fs::write(dir.join("notes.txt"), "private").unwrap();
        let dotfile = http_get(addr, "/.env").await;
        assert!(dotfile.starts_with("HTTP/1.1 403"), "{dotfile}");
        let non_asset = http_get(addr, "/notes.txt").await;
        assert!(non_asset.starts_with("HTTP/1.1 403"), "{non_asset}");

        check_idle_socket_disconnect(addr, &updates).await;
        server.abort();
        let _ = std::fs::remove_dir_all(&dir);
    }

    async fn check_idle_socket_disconnect(addr: SocketAddr, updates: &broadcast::Sender<String>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut socket = tokio::net::TcpStream::connect(addr).await.unwrap();
        let request = format!(
            "GET /ws HTTP/1.1\r\nHost: {addr}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
        );
        socket.write_all(request.as_bytes()).await.unwrap();
        let mut status = [0; 12];
        socket.read_exact(&mut status).await.unwrap();
        assert_eq!(&status, b"HTTP/1.1 101");
        let wait_until = |count| {
            let updates = updates.clone();
            async move {
                tokio::time::timeout(std::time::Duration::from_secs(2), async {
                    while updates.receiver_count() != count {
                        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                    }
                })
                .await
                .unwrap();
            }
        };
        wait_until(1).await;
        drop(socket);
        wait_until(0).await;
    }

    #[test]
    fn allowed_host_matches_loopback_hosts_only() {
        let addr: SocketAddr = "127.0.0.1:4173".parse().unwrap();
        assert!(allowed_host_header("127.0.0.1:4173", addr));
        assert!(allowed_host_header("localhost:4173", addr));
        assert!(allowed_host_header("[::1]:4173", addr));
        assert!(!allowed_host_header("evil.example:4173", addr));
        assert!(!allowed_host_header("localhost:9999", addr));
    }
}
