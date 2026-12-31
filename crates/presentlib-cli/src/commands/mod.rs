//! One module per CLI subcommand. Each exposes an `Args` struct and a `run` function.

pub(crate) mod build;
pub(crate) mod decompile;
pub(crate) mod dev;
mod dev_inspect;
pub(crate) mod init;
pub(crate) mod inspect;
pub(crate) mod lint;
pub(crate) mod render;
pub(crate) mod template;
pub(crate) mod verify;

mod native_report;
