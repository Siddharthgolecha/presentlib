//! Sandboxed QuickJS runtime: resource limits, the JS prelude, script evaluation and error mapping.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use presentlib_ir::security::limits;

use rquickjs::context::EvalOptions;
use rquickjs::function::Constructor;
use rquickjs::{Context, Function, Runtime};
use serde_json::Value;

use crate::extensions::ExtensionKind;
use crate::sources::{JsonDataBlock, ScriptSource, read_script_asset};
use crate::{ExtensionRegistry, ScriptError};

const JS_MAX_STACK_BYTES: usize = 1024 * 1024;

/// `presentlib.motion`, evaluated before [`JS_PRELUDE`], which moves it onto `presentlib`.
const MOTION_JS: &str = include_str!("motion.js");
/// `presentlib.sankey`, evaluated after [`MOTION_JS`], whose step helpers it uses.
const SANKEY_JS: &str = include_str!("sankey.js");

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
    data: (name, args = null) => execute(true, name, args),
    motion: globalThis.__presentlib_motion,
    sankey: globalThis.__presentlib_sankey
  });
})();
delete globalThis.__presentlib_invoke;
delete globalThis.__presentlib_motion;
delete globalThis.__presentlib_sankey;

// QuickJS builds without Intl use deterministic decimal formatting for these
// locales. Leave the built-in implementation in place on engines with Intl.
if (typeof Intl === "undefined") {
  Object.defineProperty(Number.prototype, "toLocaleString", {
    configurable: true,
    writable: true,
    value(locales, options = {}) {
      const number = Number.prototype.valueOf.call(this);
      const names = locales === undefined ? ["en-US"] :
        typeof locales === "string" ? [locales] : Array.from(locales);
      const supported = {
        en: [",", ".", 3], "en-us": [",", ".", 3], "en-gb": [",", ".", 3],
        "en-in": [",", ".", 2], hi: [",", ".", 2], "hi-in": [",", ".", 2],
        de: [".", ",", 3], "de-de": [".", ",", 3],
        fr: ["\u202f", ",", 3], "fr-fr": ["\u202f", ",", 3],
      };
      const key = names.map(name => String(name).toLowerCase()).find(name => Object.hasOwn(supported, name)) ?? "en-us";
      if (options.style !== undefined && options.style !== "decimal") {
        throw new RangeError("toLocaleString supports decimal formatting only");
      }
      const digits = (raw, fallback, least, most) => {
        if (raw === undefined) return fallback;
        const value = Math.floor(Number(raw));
        if (!(value >= least && value <= most)) throw new RangeError("Invalid decimal digit count");
        return value;
      };
      const minFraction = digits(options.minimumFractionDigits, 0, 0, 20);
      const maxFraction = digits(options.maximumFractionDigits, Math.max(3, minFraction), minFraction, 20);
      const minInteger = digits(options.minimumIntegerDigits, 1, 1, 21);
      const [separator, decimal, subsequent] = supported[key];
      if (Number.isNaN(number)) return "NaN";
      const sign = number < 0 || Object.is(number, -0) ? "-" : "";
      if (!Number.isFinite(number)) return sign + "∞";
      const [mantissa, exponent] = Math.abs(number).toFixed(maxFraction).split("e+");
      let [integer, fraction = ""] = mantissa.split(".");
      if (exponent !== undefined) {
        integer = (integer + fraction).padEnd(Number(exponent) + 1, "0");
        fraction = "";
      }
      integer = integer.padStart(minInteger, "0");
      if (options.useGrouping !== false && integer.length > 3) {
        const groups = [integer.slice(-3)];
        for (let end = integer.length - 3; end > 0; end -= subsequent) {
          groups.push(integer.slice(Math.max(0, end - subsequent), end));
        }
        integer = groups.reverse().join(separator);
      }
      fraction = fraction.replace(/0+$/, "").padEnd(minFraction, "0");
      return sign + integer + (fraction ? decimal + fraction : "");
    },
  });
  const originalDateLocale = Date.prototype.toLocaleDateString;
  Object.defineProperty(Date.prototype, "toLocaleDateString", {
    configurable: true,
    writable: true,
    value(locales, options) {
      const names = locales === undefined ? [] :
        typeof locales === "string" ? [locales] : Array.from(locales);
      const formats = { "en-gb": "/", "fr": "/", "fr-fr": "/", "en-in": "/", "hi": "/", "hi-in": "/", "de": ".", "de-de": "." };
      const key = names.map(name => String(name).toLowerCase()).find(name => Object.hasOwn(formats, name));
      if (!key || (options !== undefined && Object.keys(options).length !== 0)) {
        return originalDateLocale.call(this, locales, options);
      }
      if (!Number.isFinite(Date.prototype.getTime.call(this))) return "Invalid Date";
      const pad = value => String(value).padStart(2, "0");
      return [pad(this.getDate()), pad(this.getMonth() + 1), this.getFullYear()].join(formats[key]);
    },
  });

}

function loadJSON(relPath) {
  return JSON.parse(__presentlib_read_file(String(relPath)));
}

const loadJSONBlock = (() => {
  const read = __presentlib_read_json_block;
  const parse = JSON.parse;
  return id => {
    const [text, site] = read(String(id));
    if (site === undefined) throw new Error(`Unknown JSON data block '${id}'`);
    try { return parse(text); }
    catch (error) { throw new SyntaxError(`JSON data block '${id}' at ${site}: ${error.message}`); }
  };
})();

function loadCSV(relPath, options = {}) {
  const path = String(relPath);
  const raw = __presentlib_read_file(path);
  const text = raw.replace(/^\uFEFF/, "");
  let record = 1;
  const malformed = (message, atRecord = record) => { throw new Error(`${path} record ${atRecord}: ${message}`); };
  if (options === null || typeof options !== "object" || Array.isArray(options)) {
    throw new TypeError("loadCSV options must be an object");
  }
  const strings = options.strings ?? [];
  if (!Array.isArray(strings) || strings.some(name => typeof name !== "string")) {
    throw new TypeError("loadCSV strings must be an array of header names");
  }
  const allowedOptions = new Set(["strings"]);
  for (const name of Object.keys(options)) {
    if (!allowedOptions.has(name)) malformed(`unknown option '${name}'`, 1);
  }
  const stringHeaders = new Set(strings);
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
    record++;
  };
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (inQ) {
      if (ch === '"' && text[i + 1] === '"') { cur += '"'; i++; }
      else if (ch === '"') { inQ = false; closed = true; }
      else cur += ch;
    } else if (ch === ',') {
      finishField();
    } else if (ch === '\r' || ch === '\n') {
      finishRow();
      if (ch === '\r' && text[i + 1] === '\n') i++;
    } else if (closed) {
      if (!/\s/.test(ch)) malformed("unexpected text after quoted CSV field");
    } else if (ch === '"') {
      if (cur.trim() !== "") malformed("unexpected quote in CSV field");
      cur = ""; inQ = true; quoted = true;
    } else {
      cur += ch;
    }
  }
  if (inQ) malformed("unterminated quoted CSV field");
  if (row.length || cur.length || quoted) finishRow();
  if (!rows.length) return [];
  const headers = rows[0];
  const firstColumn = new Map();
  for (let i = 0; i < headers.length; i++) {
    if (firstColumn.has(headers[i])) {
      malformed(`duplicate header '${headers[i]}' at columns ${firstColumn.get(headers[i])} and ${i + 1}`, 1);
    }
    firstColumn.set(headers[i], i + 1);
  }
  for (const name of stringHeaders) {
    if (!firstColumn.has(name)) malformed(`strings selector '${name}' does not match a header`, 1);
  }
  return rows.slice(1).map((cols, index) => {
    if (cols.length > headers.length) {
      malformed(`record has ${cols.length} fields; header has ${headers.length}`, index + 2);
    }
    const obj = Object.create(null);
    for (let i = 0; i < headers.length; i++) {
      const v = cols[i] ?? "";
      const num = Number(v);
      obj[headers[i]] = stringHeaders.has(headers[i]) || v === "" || !Number.isFinite(num) ? v : num;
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
    let started = Instant::now();
    runtime.set_interrupt_handler(Some(Box::new(move || {
        let expired = started.elapsed() >= limits.script_timeout;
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
    data: HashMap<String, JsonDataBlock>,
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
        let read_data = Function::new(ctx.clone(), move |id: String| {
            data.get(&id).map_or_else(Vec::new, |block| {
                vec![block.text.clone(), block.site.clone()]
            })
        })
        .map_err(js_err)?;
        ctx.globals()
            .set("__presentlib_read_json_block", read_data)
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
        ctx.eval::<(), _>(MOTION_JS)
            .map_err(|e| format_js_err(&ctx, e, timed_out))?;
        ctx.eval::<(), _>(SANKEY_JS)
            .map_err(|e| format_js_err(&ctx, e, timed_out))?;
        ctx.eval::<(), _>(JS_PRELUDE)
            .map_err(|e| format_js_err(&ctx, e, timed_out))
    })
}

fn legacy_export_offsets(source: &str) -> HashMap<usize, usize> {
    let mut offset = 0;
    source
        .split_inclusive('\n')
        .enumerate()
        .filter_map(|(index, line)| {
            let trimmed = line.trim_start_matches([' ', '\t']);
            let start = offset + line.len() - trimmed.len();
            offset += line.len();
            trimmed
                .strip_prefix("export ")
                .and_then(|rest| rest.split_whitespace().next())
                .filter(|word| matches!(*word, "const" | "let" | "var" | "function" | "class"))
                .map(|_| (index + 1, start))
        })
        .collect()
}

fn normalize_exports(
    ctx: &rquickjs::Ctx<'_>,
    constructor: &Constructor<'_>,
    source: &str,
) -> rquickjs::Result<String> {
    let mut offsets = legacy_export_offsets(source);
    let mut normalized = source.to_owned();
    for _ in 0..offsets.len().min(128) {
        let probe = format!("\"use strict\";\n{normalized}");
        match constructor.construct::<_, Function<'_>>((probe,)) {
            Ok(_) => break,
            Err(error) if error.is_exception() => {
                let exception = ctx.catch();
                let Some(object) = exception.as_object() else {
                    break;
                };
                if object.get::<_, String>("message").ok().as_deref()
                    != Some("unsupported keyword: export")
                {
                    break;
                }
                let stack: String = object.get("stack")?;
                let Some((line, column)) = stack
                    .lines()
                    .find_map(|frame| frame.trim().strip_prefix("at <input>:"))
                    .and_then(|site| site.split_once(':'))
                    .and_then(|(line, column)| {
                        Some((
                            line.parse::<usize>().ok()?.checked_sub(3)?,
                            column.parse::<usize>().ok()?,
                        ))
                    })
                else {
                    break;
                };
                let Some(offset) = offsets.remove(&line) else {
                    break;
                };
                let line_start = source[..offset].rfind('\n').map_or(0, |index| index + 1);
                if offset - line_start + 1 != column {
                    break;
                }
                normalized.replace_range(offset..offset + "export ".len(), "       ");
            }
            Err(error) => return Err(error),
        }
    }
    Ok(normalized)
}

/// Evaluates the collected scripts in document order.
pub(crate) fn run_scripts(
    context: &Context,
    scripts: &[ScriptSource],
    timed_out: &AtomicBool,
) -> Result<(), ScriptError> {
    context.with(|ctx| {
        let classic_constructor: Constructor<'_> = ctx.globals().get("Function").map_err(js_err)?;
        let mut publish: Option<Function<'_>> = None;
        let mut published = Vec::new();
        for (index, src) in scripts.iter().enumerate() {
            let mut run = || -> rquickjs::Result<()> {
                if !src.module {
                    let mut options = EvalOptions::default();
                    options.filename = Some(src.source_name.clone());
                    let source = normalize_exports(&ctx, &classic_constructor, &src.text)?;
                    return ctx.eval_with_options::<(), _>(source, options);
                }
                let publisher = match &publish {
                    Some(publisher) => publisher,
                    None => publish.insert(crate::modules::create_export_publisher(&ctx)?),
                };
                let mut inline_source = None;
                let source = if src.module && src.path.is_none() {
                    inline_source.insert(ScriptSource {
                        source_name: format!("#presentlib-inline-{index}"),
                        ..ScriptSource {
                            text: src.text.clone(),
                            origin: src.origin.clone(),
                            source_name: src.source_name.clone(),
                            fallback_location: src.fallback_location.clone(),
                            line_offset: src.line_offset,
                            module: src.module,
                            namespace: src.namespace.clone(),
                            path: src.path.clone(),
                        }
                    })
                } else {
                    src
                };
                let exports = crate::modules::run_module(&ctx, source, index)?;
                if let Some(namespace) = src.namespace.as_deref() {
                    publisher.call::<_, ()>((exports, namespace))?;
                } else if !published.contains(&exports) {
                    crate::modules::reject_global_binding_exports(&ctx, &exports, timed_out)?;
                    publisher
                        .call::<_, ()>((exports.clone(), rquickjs::Value::new_null(ctx.clone())))?;
                    published.push(exports);
                }
                Ok(())
            };
            run().map_err(|e| match format_js_err(&ctx, e, timed_out) {
                ScriptError::Js(message) => {
                    let message = attach_script_location(&message, src);
                    let inline_module = src.module && src.path.is_none();
                    if inline_module {
                        if let Some(mapped) = inline_module_location(
                            &message,
                            &src.source_name,
                            &src.text,
                            src.line_offset.saturating_add(1),
                            src.fallback_location
                                .rsplit(':')
                                .next()
                                .and_then(|v| v.parse().ok())
                                .unwrap_or(1),
                        ) {
                            ScriptError::Js(mapped)
                        } else {
                            ScriptError::Js(message)
                        }
                    } else {
                        ScriptError::Js(message)
                    }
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

/// Keep lexical bindings in their original JavaScript context, including object identity.
pub(crate) type Scope<'js> = HashMap<String, ScopeValue<'js>>;

#[derive(Clone)]
pub(crate) enum ScopeValue<'js> {
    Live(rquickjs::Value<'js>),
    Literal(Rc<str>),
}

pub(crate) fn scope_value<'js>(value: &Value) -> ScopeValue<'js> {
    ScopeValue::Literal(value.to_string().into())
}

pub(crate) fn has_global_binding(
    name: &str,
    ctx: &rquickjs::Ctx<'_>,
    timed_out: &AtomicBool,
) -> Result<bool, ScriptError> {
    debug_assert!(is_valid_js_ident(name));
    let code = format!(
        "(() => {{ try {{ void {name}; return true; }} catch (e) {{ if (e instanceof ReferenceError) return false; throw e; }} }})()"
    );
    ctx.eval(code)
        .map_err(|error| format_js_err(ctx, error, timed_out))
}

pub(crate) fn eval_value<'js>(
    expr: &str,
    ctx: &rquickjs::Ctx<'js>,
    timed_out: &AtomicBool,
    scope: &Scope<'js>,
) -> Result<rquickjs::Value<'js>, ScriptError> {
    let result = (|| {
        // Escaped identifiers and direct eval can refer to a binding without spelling it out.
        let dynamic = expr.contains("eval") || expr.contains('\\');
        let mut bindings: Vec<_> = scope
            .iter()
            .filter(|(name, _)| dynamic || expr.contains(name.as_str()))
            .collect();
        if bindings.is_empty() {
            return ctx.eval(format!("({expr})"));
        }
        bindings.sort_unstable_by_key(|(name, _)| *name);
        let keys = bindings
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let values = rquickjs::Array::new(ctx.clone())?;
        for (index, (_, value)) in bindings.into_iter().enumerate() {
            let value = match value {
                ScopeValue::Live(value) => value.clone(),
                ScopeValue::Literal(json) => ctx.json_parse(json.to_string())?,
            };
            values.set(index, value)?;
        }
        let function: Function<'js> = ctx.eval(format!("(([{keys}]) => ({expr}))"))?;
        function.call((values,))
    })();
    result.map_err(|error| format_js_err(ctx, error, timed_out))
}

pub(crate) fn eval_json<'js>(
    expr: &str,
    ctx: &rquickjs::Ctx<'js>,
    timed_out: &AtomicBool,
    scope: &Scope<'js>,
) -> Result<Value, ScriptError> {
    let value = eval_value(expr, ctx, timed_out, scope)?;
    let raw = ctx
        .json_stringify(value)
        .map_err(|error| format_js_err(ctx, error, timed_out))?;
    raw.map_or(Ok(Value::Null), |raw| {
        let raw = raw
            .to_string()
            .map_err(|error| format_js_err(ctx, error, timed_out))?;
        serde_json::from_str(&raw).map_err(|error| ScriptError::Js(error.to_string()))
    })
}

pub(crate) fn eval_bool<'js>(
    expr: &str,
    ctx: &rquickjs::Ctx<'js>,
    timed_out: &AtomicBool,
    scope: &Scope<'js>,
) -> Result<bool, ScriptError> {
    let value = eval_value(&format!("Boolean({expr})"), ctx, timed_out, scope)?;
    Ok(value.as_bool().unwrap_or(false))
}

pub(crate) fn format_js_err(
    ctx: &rquickjs::Ctx<'_>,
    err: rquickjs::Error,
    timed_out: &AtomicBool,
) -> ScriptError {
    if timed_out.load(Ordering::Relaxed) {
        return ScriptError::Timeout;
    }
    if err.is_exception() {
        let exc = ctx.catch();
        if let Some(obj) = exc.as_object() {
            let message = obj
                .get::<_, String>("message")
                .unwrap_or_else(|_| format!("{exc:?}"));
            let location = obj
                .get::<_, String>("stack")
                .ok()
                .and_then(|stack| stack_location(&stack));
            if let Some(location) = location {
                return ScriptError::Js(format!("source at {location}: {message}"));
            }
            return ScriptError::Js(message);
        }
        return ScriptError::Js(format!("{exc:?}"));
    }
    ScriptError::Js(err.to_string())
}

fn stack_location(stack: &str) -> Option<String> {
    for frame in stack
        .lines()
        .filter_map(|line| line.trim().strip_prefix("at "))
    {
        let location = frame
            .rsplit_once('(')
            .map_or(frame, |(_, location)| location.trim_end_matches(')'))
            .trim();
        let Some((file_and_line, column)) = location.rsplit_once(':') else {
            continue;
        };
        let Some((file, line)) = file_and_line.rsplit_once(':') else {
            continue;
        };
        if line.parse::<usize>().is_err() || column.parse::<usize>().is_err() {
            continue;
        }
        if file.starts_with("eval_script") || file.starts_with("<eval>") || file == "native" {
            continue;
        }
        return Some(location.to_owned());
    }
    None
}

fn attach_script_location(message: &str, source: &ScriptSource) -> String {
    let Some(located) = message.strip_prefix("source at ") else {
        return format!(
            "source at {}: {message} (script tag at {})",
            source.fallback_location, source.origin
        );
    };
    let Some((location, detail)) = located.split_once(": ") else {
        return format!("source at {}: {message}", source.fallback_location);
    };
    let mut parts = location.rsplitn(3, ':');
    let Some(column) = parts.next().and_then(|part| part.parse::<usize>().ok()) else {
        return format!("source at {}: {message}", source.fallback_location);
    };
    let Some(mut line) = parts.next().and_then(|part| part.parse::<usize>().ok()) else {
        return format!("source at {}: {message}", source.fallback_location);
    };
    let Some(file) = parts.next() else {
        return format!("source at {}: {message}", source.fallback_location);
    };
    if source.line_offset > 0 && file == source.source_name {
        line += source.line_offset;
    }
    format!(
        "source at {file}:{line}:{column}: {detail} (script tag at {})",
        source.origin
    )
}

pub(crate) fn inline_module_location(
    message: &str,
    source_name: &str,
    inline_text: &str,
    tag_line: usize,
    tag_col: usize,
) -> Option<String> {
    let (location, detail) = message.strip_prefix("source at ")?.split_once(": ")?;
    let mut parts = location.rsplitn(3, ':');
    let column = parts.next()?.parse::<usize>().ok()?;
    let line = parts.next()?.parse::<usize>().ok()?;
    let file = parts.next()?;
    if file != source_name
        && !file.starts_with("#presentlib-inline-")
        && !file.starts_with("eval_script")
        && !file.starts_with("<eval>")
    {
        return None;
    }
    let source_lines: Vec<_> = inline_text.lines().collect();
    let mapped_line = tag_line.saturating_add(line.saturating_sub(1));
    let source_line = source_lines
        .get(line.saturating_sub(1))
        .copied()
        .unwrap_or("");
    let mapped_col = if line == 1 {
        let ws = source_line.len() - source_line.trim_start().len();
        tag_col
            .saturating_add(ws)
            .saturating_add(column.saturating_sub(1))
    } else {
        column
    };
    Some(format!(
        "source at {source_name}:{mapped_line}:{mapped_col}: {detail}"
    ))
}
