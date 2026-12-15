//! Sandboxed QuickJS runtime: resource limits, the JS prelude, script evaluation and error mapping.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use presentlib_ir::security::limits;

use rquickjs::{Context, Function, Runtime};
use serde_json::Value;

use crate::extensions::ExtensionKind;
use crate::sources::{ScriptSource, normalize_exports, read_script_asset};
use crate::{ExtensionRegistry, ScriptError};

const JS_MAX_STACK_BYTES: usize = 1024 * 1024;

const JS_PRELUDE: &str = r#"
globalThis.presentlib = (() => {
  const invoke = __presentlib_invoke;
  const parse = JSON.parse;
  const stringify = JSON.stringify;
  const execute = (provider, name, args) => {
    if (typeof name !== "string") throw new TypeError("expected an extension name");
    const json = stringify(args, (_, value) => {
      if (value === null || typeof value === "string" || typeof value === "boolean"
          || typeof value === "object" || (typeof value === "number" && Number.isFinite(value))) {
        return value;
      }
      throw new TypeError("extension '" + name + "' requires JSON-compatible arguments");
    });
    const response = parse(invoke(provider, name, json));
    if (!response.ok) throw new Error(response.error);
    return response.value;
  };
  return Object.freeze({
    call: (name, args = null) => execute(false, name, args),
    data: (name, args = null) => execute(true, name, args)
  });
})();
delete globalThis.__presentlib_invoke;

function loadJSON(relPath) {
  return JSON.parse(__presentlib_read_file(String(relPath)));
}

function loadCSV(relPath) {
  const raw = __presentlib_read_file(String(relPath));
  const text = raw.replace(/^\uFEFF/, "").replace(/\r\n/g, "\n").replace(/\r/g, "\n");
  const rows = [];
  let row = [], cur = "", quoted = false, inQ = false, closed = false;
  const finishField = () => {
    row.push(quoted ? cur : cur.trim());
    cur = ""; quoted = false; closed = false;
  };
  const finishRow = () => {
    finishField();
    if (row.length > 1 || row[0] !== "") rows.push(row);
    row = [];
  };
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQ) {
      if (ch === '"' && text[i + 1] === '"') { cur += '"'; i++; }
      else if (ch === '"') { inQ = false; closed = true; }
      else cur += ch;
    } else if (ch === ',' || ch === '\n') {
      if (ch === ',') finishField();
      else finishRow();
    } else if (closed) {
      if (!/\s/.test(ch)) throw new Error("unexpected text after quoted CSV field");
    } else if (ch === '"') {
      if (cur.trim() !== "") throw new Error("unexpected quote in CSV field");
      cur = ""; inQ = true; quoted = true;
    } else {
      cur += ch;
    }
  }
  if (inQ) throw new Error("unterminated quoted CSV field");
  if (row.length || cur.length || quoted) finishRow();
  if (!rows.length) return [];
  const headers = rows[0];
  return rows.slice(1).map(cols => {
    const obj = Object.create(null);
    for (let i = 0; i < headers.length; i++) {
      const v = cols[i] ?? "";
      const num = Number(v);
      obj[headers[i]] = (v !== "" && Number.isFinite(num)) ? num : v;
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
    let limits = limits();
    runtime.set_memory_limit(limits.script_heap_bytes.max(1));
    runtime.set_max_stack_size(JS_MAX_STACK_BYTES);

    let timed_out = Arc::clone(timed_out);
    let deadline = Instant::now() + limits.script_timeout;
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
    extensions: &ExtensionRegistry,
) -> Result<(), ScriptError> {
    let extensions = extensions.clone();
    let extension_base = base_dir.map(Path::to_path_buf);
    let base_owned: Option<PathBuf> = base_dir.map(Path::to_path_buf);
    context.with(|ctx| {
        let read_fn = Function::new(
            ctx.clone(),
            move |rel: String| -> rquickjs::Result<String> {
                read_script_asset(&rel, base_owned.as_deref()).map_err(|_| {
                    rquickjs::Error::new_from_js_message("string", "file", "asset is unavailable")
                })
            },
        )
        .map_err(js_err)?;

        ctx.globals()
            .set("__presentlib_read_file", read_fn)
            .map_err(js_err)?;
        let remaining = std::cell::Cell::new(limits().template_nodes.min(4096));
        let max_bytes = limits().input_bytes.min(limits().script_heap_bytes as u64);
        let remaining_bytes = std::cell::Cell::new(max_bytes);
        let invoke = Function::new(
            ctx.clone(),
            move |provider: bool, name: String, json: String| {
                let result = (|| {
                    let count = remaining
                        .get()
                        .checked_sub(1)
                        .ok_or("extension call limit exceeded")?;
                    remaining.set(count);
                    if json.len() as u64 > max_bytes {
                        return Err("extension arguments exceed byte budget".to_owned());
                    }
                    let arguments =
                        serde_json::from_str(&json).map_err(|error| error.to_string())?;
                    let kind = if provider {
                        ExtensionKind::DataProvider
                    } else {
                        ExtensionKind::Function
                    };
                    let output =
                        extensions.invoke(kind, &name, arguments, extension_base.as_deref())?;
                    let encoded = serde_json::json!({"ok": true, "value": output}).to_string();
                    let bytes = (json.len() as u64).saturating_add(encoded.len() as u64);
                    remaining_bytes.set(
                        remaining_bytes
                            .get()
                            .checked_sub(bytes)
                            .ok_or("extension calls exceed cumulative byte budget")?,
                    );
                    Ok(encoded)
                })();
                result.unwrap_or_else(|error: String| {
                    serde_json::json!({"ok": false, "error": error}).to_string()
                })
            },
        )
        .map_err(js_err)?;
        ctx.globals()
            .set("__presentlib_invoke", invoke)
            .map_err(js_err)?;
        ctx.eval::<(), _>(JS_PRELUDE)
            .map_err(|e| format_js_err(&ctx, e, timed_out))
    })
}

/// Evaluates the collected scripts in document order.
pub(crate) fn run_scripts(
    context: &Context,
    scripts: &[ScriptSource],
    timed_out: &AtomicBool,
) -> Result<(), ScriptError> {
    context.with(|ctx| {
        for src in scripts {
            ctx.eval::<(), _>(normalize_exports(&src.text))
                .map_err(|e| match format_js_err(&ctx, e, timed_out) {
                    ScriptError::Js(message) => {
                        ScriptError::Js(format!("{}: {message}", src.origin))
                    }
                    other => other,
                })?;
        }
        Ok(())
    })
}

/// ASCII identifiers used by the DSL. Reserved words and compiler helper names
/// cannot be introduced as lexical bindings; they remain accessible through props.
pub(crate) fn is_valid_js_ident(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        && !matches!(
            s,
            "await"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "debugger"
                | "default"
                | "delete"
                | "do"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "false"
                | "finally"
                | "for"
                | "function"
                | "if"
                | "implements"
                | "import"
                | "in"
                | "instanceof"
                | "interface"
                | "let"
                | "new"
                | "null"
                | "package"
                | "private"
                | "protected"
                | "public"
                | "return"
                | "static"
                | "super"
                | "switch"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "typeof"
                | "var"
                | "void"
                | "while"
                | "with"
                | "yield"
                | "eval"
                | "arguments"
                | "__presentlib_scope"
                | "__presentlib_stringify"
        )
}

fn build_scoped_js(expr: &str, scope: &HashMap<String, Value>) -> String {
    if scope.is_empty() {
        return format!("JSON.stringify(({expr}) ?? null)");
    }
    let scope_json = serde_json::to_string(scope).unwrap_or_else(|_| "{}".to_string());
    let encoded = serde_json::to_string(&scope_json).unwrap_or_else(|_| "\"{}\"".to_string());
    let mut destructure: Vec<&str> = scope
        .keys()
        .map(String::as_str)
        .filter(|key| is_valid_js_ident(key))
        .collect();
    destructure.sort_unstable();
    let keys = destructure.join(", ");
    format!(
        "((__presentlib_scope, __presentlib_stringify) => {{ const {{ {keys} }} = __presentlib_scope; return __presentlib_stringify(({expr}) ?? null); }})(JSON.parse({encoded}), JSON.stringify)"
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
