//! Sandboxed QuickJS runtime: resource limits, the JS prelude, script evaluation and error mapping.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use rquickjs::{Context, Function, Runtime};
use serde_json::Value;

use crate::ScriptError;
use crate::sources::{normalize_exports, resolve_safe_path};

/// Heap ceiling for the sandboxed QuickJS runtime.
const JS_MEMORY_LIMIT_BYTES: usize = 32 * 1024 * 1024;
/// Native stack ceiling for the sandboxed QuickJS runtime.
const JS_MAX_STACK_BYTES: usize = 1024 * 1024;
/// Wall-clock budget before a running script is interrupted.
const JS_SCRIPT_TIMEOUT: Duration = Duration::from_millis(500);

const JS_PRELUDE: &str = r#"
function loadJSON(relPath) {
  return JSON.parse(__presentlib_read_file(String(relPath)));
}

function loadCSV(relPath) {
  const raw = __presentlib_read_file(String(relPath));
  const lines = raw.replace(/\r\n/g, "\n").split("\n").filter(l => l.trim().length > 0);
  if (lines.length === 0) return [];
  const parseLine = (line) => {
    const out = [];
    let cur = "";
    let inQ = false;
    for (let i = 0; i < line.length; i++) {
      const ch = line[i];
      if (ch === '"') {
        if (inQ && line[i + 1] === '"') { cur += '"'; i++; }
        else { inQ = !inQ; }
      } else if (ch === ',' && !inQ) {
        out.push(cur.trim());
        cur = "";
      } else {
        cur += ch;
      }
    }
    out.push(cur.trim());
    return out;
  };
  const headers = parseLine(lines[0]);
  return lines.slice(1).map(line => {
    const cols = parseLine(line);
    const obj = {};
    for (let i = 0; i < headers.length; i++) {
      const v = cols[i] ?? "";
      const num = Number(v);
      obj[headers[i]] = (v !== "" && !Number.isNaN(num)) ? num : v;
    }
    return obj;
  });
}
"#;

pub(crate) fn js_err(err: impl std::fmt::Display) -> ScriptError {
    ScriptError::Js(err.to_string())
}

/// A QuickJS runtime with memory, stack and wall-clock limits; `timed_out` is raised on timeout.
pub(crate) fn build_runtime(timed_out: &Arc<AtomicBool>) -> Result<Runtime, ScriptError> {
    let runtime = Runtime::new().map_err(js_err)?;
    runtime.set_memory_limit(JS_MEMORY_LIMIT_BYTES);
    runtime.set_max_stack_size(JS_MAX_STACK_BYTES);

    let timed_out = Arc::clone(timed_out);
    let deadline = Instant::now() + JS_SCRIPT_TIMEOUT;
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let expired = Instant::now() > deadline;
        if expired {
            timed_out.store(true, Ordering::Relaxed);
        }
        expired
    })));
    Ok(runtime)
}

/// Registers the deck-scoped read-only file helper and evaluates the JS prelude.
pub(crate) fn install_prelude(
    context: &Context,
    base_dir: Option<&Path>,
    timed_out: &AtomicBool,
) -> Result<(), ScriptError> {
    let base_owned: Option<PathBuf> = base_dir.map(Path::to_path_buf);
    context.with(|ctx| {
        let read_fn = Function::new(
            ctx.clone(),
            move |rel: String| -> rquickjs::Result<String> {
                let path = resolve_safe_path(&rel, base_owned.as_deref()).map_err(|_| {
                    rquickjs::Error::new_from_js_message("string", "path", "disallowed path")
                })?;
                std::fs::read_to_string(&path).map_err(|_| {
                    rquickjs::Error::new_from_js_message("string", "file", "failed to read file")
                })
            },
        )
        .map_err(js_err)?;

        ctx.globals()
            .set("__presentlib_read_file", read_fn)
            .map_err(js_err)?;
        ctx.eval::<(), _>(JS_PRELUDE)
            .map_err(|e| format_js_err(&ctx, e, timed_out))
    })
}

/// Evaluates the collected scripts in document order.
pub(crate) fn run_scripts(
    context: &Context,
    scripts: &[String],
    timed_out: &AtomicBool,
) -> Result<(), ScriptError> {
    context.with(|ctx| {
        for src in scripts {
            ctx.eval::<(), _>(normalize_exports(src))
                .map_err(|e| format_js_err(&ctx, e, timed_out))?;
        }
        Ok(())
    })
}

fn build_scoped_js(expr: &str, scope: &HashMap<String, Value>) -> String {
    if scope.is_empty() {
        return format!("JSON.stringify(({expr}) ?? null)");
    }
    let scope_json = serde_json::to_string(scope).unwrap_or_else(|_| "{}".to_string());
    let destructure: Vec<&str> = scope.keys().map(|k| k.as_str()).collect();
    let keys = destructure.join(", ");
    format!(
        "((__s) => {{ const {{ {keys} }} = __s; return JSON.stringify(({expr}) ?? null); }})({scope_json})"
    )
}

pub(crate) fn eval_json(
    expr: &str,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
    scope: &HashMap<String, Value>,
) -> Result<Value, ScriptError> {
    let code = build_scoped_js(expr, scope);
    let raw: String = ctx
        .eval(code)
        .map_err(|e| format_js_err(ctx, e, timed_out))?;
    serde_json::from_str(&raw).map_err(|e| ScriptError::Js(e.to_string()))
}

pub(crate) fn eval_bool(
    expr: &str,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
    scope: &HashMap<String, Value>,
) -> Result<bool, ScriptError> {
    let val = eval_json(&format!("Boolean({expr})"), ctx, timed_out, scope)?;
    Ok(val.as_bool().unwrap_or(false))
}

fn format_js_err(
    ctx: &rquickjs::Ctx<'_>,
    err: rquickjs::Error,
    timed_out: &AtomicBool,
) -> ScriptError {
    if timed_out.load(Ordering::Relaxed) {
        return ScriptError::Timeout;
    }
    if err.is_exception() {
        let exc = ctx.catch();
        if let Some(obj) = exc.as_object()
            && let Ok(msg) = obj.get::<_, String>("message")
        {
            return ScriptError::Js(msg);
        }
        return ScriptError::Js(format!("{exc:?}"));
    }
    ScriptError::Js(err.to_string())
}
