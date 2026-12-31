//! Registration and invocation of trusted compiler extensions.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use presentlib_ir::{RawElement, RawNode};
use serde_json::Value;

type Result<T> = std::result::Result<T, String>;
type JsonHandler = dyn Fn(Value, &ExtensionContext<'_>) -> Result<Value> + Send + Sync;
type ElementHandler = dyn Fn(RawElement) -> Result<RawElement> + Send + Sync;
type Transform = dyn Fn(&mut Vec<RawNode>) -> Result<()> + Send + Sync;

/// Project access granted by the compiler to a registered handler.
pub struct ExtensionContext<'a> {
    pub(crate) base_dir: Option<&'a Path>,
}

impl ExtensionContext<'_> {
    /// Read a UTF-8 asset through the same project policy used by deck scripts.
    pub fn read_text(&self, path: &str) -> Result<String> {
        crate::sources::read_script_asset(path, self.base_dir).map_err(|error| error.to_string())
    }
}

/// Registry installed explicitly by a native compiler host. Callbacks are trusted Rust code.
#[derive(Clone, Default)]
pub struct ExtensionRegistry {
    functions: BTreeMap<String, Arc<JsonHandler>>,
    providers: BTreeMap<String, Arc<JsonHandler>>,
    elements: BTreeMap<String, Arc<ElementHandler>>,
    transforms: Vec<(String, Arc<Transform>)>,
}

fn valid_part(part: &str) -> bool {
    part.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
        && part
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

fn validate_name(name: &str, separator: char) -> Result<()> {
    if name
        .split_once(separator)
        .is_some_and(|(left, right)| valid_part(left) && right.split('-').all(valid_part))
    {
        Ok(())
    } else {
        Err(format!("invalid extension name '{name}'"))
    }
}

fn insert<T>(map: &mut BTreeMap<String, T>, name: &str, value: T) -> Result<()> {
    if map.contains_key(name) {
        return Err(format!("duplicate extension registration '{name}'"));
    }
    map.insert(name.to_owned(), value);
    Ok(())
}

pub(crate) enum ExtensionKind {
    Function,
    DataProvider,
}

impl ExtensionRegistry {
    pub fn register_function(
        &mut self,
        name: &str,
        handler: impl Fn(Value, &ExtensionContext<'_>) -> Result<Value> + Send + Sync + 'static,
    ) -> Result<()> {
        validate_name(name, '.')?;
        insert(&mut self.functions, name, Arc::new(handler))
    }

    pub fn register_data_provider(
        &mut self,
        name: &str,
        handler: impl Fn(Value, &ExtensionContext<'_>) -> Result<Value> + Send + Sync + 'static,
    ) -> Result<()> {
        validate_name(name, '.')?;
        insert(&mut self.providers, name, Arc::new(handler))
    }

    pub fn register_element(
        &mut self,
        tag: &str,
        handler: impl Fn(RawElement) -> Result<RawElement> + Send + Sync + 'static,
    ) -> Result<()> {
        validate_name(tag, '-')?;
        if matches!(
            tag,
            "slide-number"
                | "slide-count"
                | "plot-area"
                | "ref-line"
                | "error-bars"
                | "chart-callout"
        ) {
            return Err(format!("'{tag}' is a built-in element"));
        }
        insert(&mut self.elements, tag, Arc::new(handler))
    }

    pub fn register_transform(
        &mut self,
        name: &str,
        handler: impl Fn(&mut Vec<RawNode>) -> Result<()> + Send + Sync + 'static,
    ) -> Result<()> {
        validate_name(name, '.')?;
        if self
            .transforms
            .iter()
            .any(|(registered, _)| registered == name)
        {
            return Err(format!("duplicate extension registration '{name}'"));
        }
        self.transforms.push((name.to_owned(), Arc::new(handler)));
        Ok(())
    }

    pub(crate) fn invoke(
        &self,
        kind: ExtensionKind,
        name: &str,
        arguments: Value,
        base_dir: Option<&Path>,
    ) -> Result<Value> {
        let entries = match kind {
            ExtensionKind::Function => &self.functions,
            ExtensionKind::DataProvider => &self.providers,
        };
        let handler = entries
            .get(name)
            .ok_or_else(|| format!("unavailable extension '{name}'"))?;
        handler(arguments, &ExtensionContext { base_dir })
            .map_err(|error| format!("extension '{name}': {error}"))
    }

    /// Lower custom tags, then run transforms in registration order.
    pub fn expand_elements(&self, nodes: &mut Vec<RawNode>) -> Result<()> {
        if self.elements.is_empty() && self.transforms.is_empty() {
            return Ok(());
        }
        if !presentlib_ir::security::allows_scripts() {
            return Ok(());
        }
        check_output(nodes)?;
        let max_calls = presentlib_ir::security::limits().template_nodes.min(4096);
        let limits = presentlib_ir::security::limits();
        let mut budget = ElementBudget {
            calls: max_calls,
            nodes: limits.template_nodes,
            bytes: limits.input_bytes,
        };
        self.lower(nodes, &mut budget)?;
        check_output(nodes)?;
        for (name, transform) in &self.transforms {
            transform(nodes).map_err(|error| format!("extension '{name}': {error}"))?;
            check_output(nodes)?;
        }
        Ok(())
    }

    fn lower(&self, nodes: &mut [RawNode], budget: &mut ElementBudget) -> Result<()> {
        for node in nodes {
            let RawNode::Element(element) = node else {
                continue;
            };
            self.lower(&mut element.children, budget)?;
            let Some(handler) = self.elements.get(&element.tag) else {
                continue;
            };
            budget.charge_call()?;
            let span = element.span;
            let file = element.source_file.clone();
            let tag = element.tag.clone();
            let mut replacement = handler(element.clone()).map_err(|error| {
                let file = file
                    .as_deref()
                    .map_or_else(|| "<deck>".to_owned(), |path| path.display().to_string());
                format!(
                    "{file}:{}:{}: extension '<{tag}>': {error}",
                    span.line, span.col
                )
            })?;
            replacement.span = span;
            replacement.source_file = file;
            replacement.attrs.remove("p-extension");
            let expanded = RawNode::Element(replacement);
            let (count, bytes) = check_output(std::slice::from_ref(&expanded))?;
            budget.charge_output(count, bytes)?;
            *node = expanded;
        }
        Ok(())
    }
}

struct ElementBudget {
    calls: usize,
    nodes: usize,
    bytes: u64,
}

impl ElementBudget {
    fn charge_call(&mut self) -> Result<()> {
        self.calls = self
            .calls
            .checked_sub(1)
            .ok_or("extension element call limit exceeded")?;
        Ok(())
    }

    fn charge_output(&mut self, nodes: usize, bytes: u64) -> Result<()> {
        self.nodes = self
            .nodes
            .checked_sub(nodes)
            .ok_or("cumulative extension node budget exceeded")?;
        self.bytes = self
            .bytes
            .checked_sub(bytes)
            .ok_or("cumulative extension byte budget exceeded")?;
        Ok(())
    }
}

fn check_output(nodes: &[RawNode]) -> Result<(usize, u64)> {
    let limits = presentlib_ir::security::limits();
    let mut pending = vec![(nodes.iter(), 0)];
    let mut count = 0;
    let mut bytes = 0u64;
    while let Some((iter, depth)) = pending.last_mut() {
        let Some(node) = iter.next() else {
            pending.pop();
            continue;
        };
        count += 1;
        if count > limits.template_nodes || *depth > limits.template_depth.min(128) {
            return Err("extension output exceeds node or depth budget".into());
        }
        match node {
            RawNode::Text(text) | RawNode::LocatedText { text, .. } => {
                bytes = bytes.saturating_add(text.len() as u64);
            }
            RawNode::Element(element) => {
                bytes = bytes.saturating_add(element.tag.len() as u64);
                for (name, value) in &element.attrs {
                    bytes = bytes
                        .saturating_add(name.len() as u64)
                        .saturating_add(value.len() as u64);
                }
                let next = *depth + 1;
                pending.push((element.children.iter(), next));
            }
        }
        if bytes > limits.input_bytes {
            return Err("extension output exceeds byte budget".into());
        }
    }
    Ok((count, bytes))
}

/// Register the quarterly review example used by the stock native hosts.
pub fn register_review_extensions(registry: &mut ExtensionRegistry) -> Result<()> {
    registry.register_data_provider("review.metrics", |args, context| {
        let path = args.as_str().ok_or("expected a project JSON path")?;
        serde_json::from_str(&context.read_text(path)?).map_err(|error| error.to_string())
    })?;
    registry.register_function("review.growth", |args, _| {
        let values = args
            .as_array()
            .filter(|values| values.len() == 2)
            .ok_or("expected [previous, current]")?;
        let previous = values[0]
            .as_f64()
            .filter(|v| *v != 0.0)
            .ok_or("previous must be a nonzero number")?;
        let current = values[1].as_f64().ok_or("current must be a number")?;
        let growth = 100.0 * (current / previous - 1.0);
        if !growth.is_finite() {
            return Err("growth exceeds the numeric range".into());
        }
        Ok(Value::String(format!("{growth:+.1}%")))
    })?;
    registry.register_element("review-kpi", |mut element| {
        let value = element.attrs.remove("value").ok_or("missing 'value'")?;
        let label = element.attrs.remove("label").ok_or("missing 'label'")?;
        for (tag, text) in [("h2", value), ("p", label)] {
            element.children.push(RawNode::Element(RawElement {
                tag: tag.into(),
                attrs: Default::default(),
                children: vec![RawNode::Text(text)],
                span: element.span,
                source_file: element.source_file.clone(),
            }));
        }
        element.tag = "card".into();
        Ok(element)
    })
}
