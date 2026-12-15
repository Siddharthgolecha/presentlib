//! File watching: rebuild the studio preview when the deck or its assets change.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use super::AppState;
use super::studio::compile_once;

/// File extensions whose changes trigger a rebuild.
const WATCHED_EXTENSIONS: &[&str] = &[
    "html", "htm", "css", "pcss", "js", "json", "csv", "png", "jpg", "jpeg", "gif", "webp", "svg",
    "drawio", "dio", "xml", "mmd", "mermaid", "mjs", "cjs",
];

/// Directories whose contents never trigger a rebuild.
const IGNORED_DIRS: &[&str] = &[".git", "node_modules", "target"];

/// Which changed files trigger a rebuild.
#[derive(Clone, Copy)]
enum WatchScope {
    /// Only deck sources and assets with a known extension.
    KnownExtensions,
    /// Any file, because custom diagram providers may read arbitrary source files.
    AnyFile,
}

/// Watch the deck directory and rebuild after each (debounced) change.
pub(super) fn spawn(
    state: &Arc<AppState>,
    watch_dir: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let scope = if state.diagram_host.has_custom_providers() {
        WatchScope::AnyFile
    } else {
        WatchScope::KnownExtensions
    };
    let (fs_tx, fs_rx) = tokio::sync::mpsc::unbounded_channel::<()>();
    let mut watcher: RecommendedWatcher =
        notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res
                && is_relevant_event(&event, scope)
            {
                let _ = fs_tx.send(());
            }
        })?;
    watcher.watch(watch_dir, RecursiveMode::Recursive)?;
    spawn_rebuild_task(state, watcher, fs_rx);
    Ok(())
}

/// True for create/modify/remove events touching a deck source or asset file.
fn is_relevant_event(event: &notify::Event, scope: WatchScope) -> bool {
    matches!(
        event.kind,
        EventKind::Modify(_) | EventKind::Create(_) | EventKind::Remove(_)
    ) && event
        .paths
        .iter()
        .any(|path| !in_ignored_dir(path) && matches_scope(path, scope))
}

fn in_ignored_dir(path: &Path) -> bool {
    path.components().any(|part| {
        matches!(part, Component::Normal(dir) if dir.to_str().is_some_and(|dir| IGNORED_DIRS.contains(&dir)))
    })
}

fn matches_scope(path: &Path, scope: WatchScope) -> bool {
    match scope {
        WatchScope::AnyFile => true,
        WatchScope::KnownExtensions => path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| WATCHED_EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())),
    }
}

/// Directory containing the deck, falling back to the current directory.
pub(super) fn watch_dir_of(input: &Path) -> PathBuf {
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
                    "rebuilt {} ({})",
                    rebuild_state.input.display(),
                    next.summary()
                );
            }
            if let Ok(json) = serde_json::to_string(&next) {
                let _ = rebuild_state.tx.send(json);
            }
        }
    });
}
