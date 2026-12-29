//! Project-local ES module resolution for opt-in module scripts.

use std::path::{Path, PathBuf};

use rquickjs::loader::{ImportAttributes, Loader, Resolver};
use rquickjs::module::Declared;
use rquickjs::{Ctx, Error, Function, Module, Object, Runtime};

use crate::sources::{ScriptSource, read_script_asset};

pub(crate) fn install_module_loader(runtime: &Runtime, base_dir: Option<&Path>) {
    runtime.set_loader(
        ProjectResolver,
        ProjectLoader(base_dir.map(Path::to_path_buf)),
    );
}

struct ProjectResolver;

impl Resolver for ProjectResolver {
    fn resolve<'js>(
        &mut self,
        _: &Ctx<'js>,
        base: &str,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<String> {
        let error = || {
            Error::new_resolving_message(
                base,
                name,
                "expected a relative module path inside the project",
            )
        };
        if !(name.starts_with("./") || name.starts_with("../"))
            || name.contains(['\\', ':', '#', '?', '\0'])
        {
            return Err(error());
        }
        let mut parts = base
            .rsplit_once('/')
            .map_or_else(Vec::new, |(dir, _)| dir.split('/').collect());
        for part in name.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    parts.pop().ok_or_else(error)?;
                }
                _ => parts.push(part),
            }
        }
        if parts.is_empty() || name.ends_with('/') {
            return Err(error());
        }
        Ok(parts.join("/"))
    }
}

struct ProjectLoader(Option<PathBuf>);

impl Loader for ProjectLoader {
    fn load<'js>(
        &mut self,
        ctx: &Ctx<'js>,
        name: &str,
        _: Option<ImportAttributes<'js>>,
    ) -> rquickjs::Result<Module<'js, Declared>> {
        let text = read_script_asset(name, self.0.as_deref())
            .map_err(|error| Error::new_loading_message(name, error.to_string()))?;
        Module::declare(ctx.clone(), name, text)
    }
}

// Keep exports live and preserve their JS types. Reserve the namespace as a safe
// way to access exports that aren't valid identifiers, including `default`.
pub(crate) fn create_export_publisher<'js>(ctx: &Ctx<'js>) -> rquickjs::Result<Function<'js>> {
    ctx.eval(
        r#"
        (() => {
          const define = Object.defineProperty;
          const own = Object.getOwnPropertyNames;
          const hasOwn = Object.hasOwn;
          const allExports = Object.create(null);
          const globals = globalThis;
          define(globals, "moduleExports", { value: allExports });
          return (module, namespace) => {
            if (namespace !== null) {
              if (hasOwn(allExports, namespace)) {
                throw new SyntaxError("Duplicate deck module namespace: " + namespace);
              }
              define(allExports, namespace, { value: module, enumerable: true });
              return;
            }
            for (const name of own(module)) {
              if (hasOwn(allExports, name) ||
                  (name !== "default" && hasOwn(globals, name))) {
                throw new SyntaxError("Duplicate deck module export: " + name);
              }
              const descriptor = { get: () => module[name], enumerable: true };
              define(allExports, name, descriptor);
              if (name !== "default") define(globals, name, descriptor);
            }
          };
        })()
        "#,
    )
}

pub(crate) fn reject_global_binding_exports(
    ctx: &Ctx<'_>,
    namespace: &Object<'_>,
    timed_out: &std::sync::atomic::AtomicBool,
) -> rquickjs::Result<()> {
    for name in namespace.keys::<String>() {
        let name = name?;
        if name == "default" || !crate::runtime::is_valid_js_ident(&name) {
            continue;
        }

        if crate::runtime::has_global_binding(&name, ctx, timed_out)
            .map_err(|error| Error::new_from_js_message("string", "module", error.to_string()))?
        {
            return Err(Error::new_from_js_message(
                "string",
                "module",
                format!("Duplicate deck module export: {name}"),
            ));
        }
    }
    Ok(())
}

pub(crate) fn run_module<'js>(
    ctx: &Ctx<'js>,
    source: &ScriptSource,
    index: usize,
) -> rquickjs::Result<Object<'js>> {
    if let Some(path) = &source.path {
        let invalid =
            || Error::new_loading_message(path, "expected a project-relative module path");
        if path.starts_with('/') || path.starts_with("../") || path.is_empty() {
            return Err(invalid());
        }
        let specifier = format!("./{path}");
        Module::import(ctx, specifier)?.finish()
    } else {
        let name = format!("#presentlib-inline-{index}");
        let (module, evaluated) =
            Module::declare(ctx.clone(), name, source.text.as_str())?.eval()?;
        evaluated.finish::<()>()?;
        module.namespace()
    }
}
