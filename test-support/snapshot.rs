//! Tiny snapshot-test helper shared by several crates through `#[path]`.
//!
//! ```ignore
//! #[path = "../../../test-support/snapshot.rs"]
//! mod snapshot;
//!
//! snapshot::assert_snapshot("name", &actual_string);
//! ```
//!
//! The expected text lives in `<crate>/tests/snapshots/<name>.txt`. Run the tests with
//! `UPDATE_SNAPSHOTS=1` to create or rewrite those files after an intentional output change,
//! then review the diff.

use std::path::PathBuf;

fn snapshot_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/snapshots")
        .join(format!("{name}.txt"))
}

/// Compare `actual` with the stored snapshot `name`, or rewrite it when `UPDATE_SNAPSHOTS` is set.
pub fn assert_snapshot(name: &str, actual: &str) {
    let path = snapshot_path(name);
    if std::env::var_os("UPDATE_SNAPSHOTS").is_some() {
        std::fs::create_dir_all(path.parent().expect("snapshot dir")).expect("create snapshot dir");
        std::fs::write(&path, actual).expect("write snapshot");
        return;
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|_| {
        panic!(
            "missing snapshot {}; run with UPDATE_SNAPSHOTS=1 to create it",
            path.display()
        )
    });
    let expected = expected.replace("\r\n", "\n");
    if expected != actual {
        let line = expected
            .lines()
            .zip(actual.lines())
            .position(|(e, a)| e != a)
            .map_or_else(
                || expected.lines().count().min(actual.lines().count()) + 1,
                |i| i + 1,
            );
        panic!(
            "snapshot {} differs (first difference at line {line}); \
             rerun with UPDATE_SNAPSHOTS=1 and review the diff if the change is intended",
            path.display()
        );
    }
}
