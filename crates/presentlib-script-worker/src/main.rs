//! Standalone WASI program run in a dedicated browser worker. The host supplies
//! the in-memory project on stdin and receives expanded markup on stdout.

use std::collections::BTreeMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use presentlib_ir::security::{CompileOptions, ResourceLimits, SecurityPolicy};
use presentlib_ir::{MemoryAssets, RawNode, normalize_asset_path, pack_expanded_markup};
use presentlib_parse::{ParseError, expand_project_markup};
use serde::{Deserialize, Serialize};

const MAX_REQUEST_BYTES: u64 = 12 * 1024 * 1024;
const MAX_EXPANDED_BYTES: usize = 8 * 1024 * 1024;

#[derive(Deserialize)]
struct Request {
    entry: String,
    files: BTreeMap<String, String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Failure {
    error: String,
    code: &'static str,
    file: Option<String>,
    line: Option<usize>,
    column: Option<usize>,
}

impl Failure {
    fn new(error: impl ToString) -> Self {
        Self {
            error: error.to_string(),
            code: "script-expansion",
            file: None,
            line: None,
            column: None,
        }
    }

    fn parse(error: ParseError, entry: &str) -> Self {
        match error {
            ParseError::Html { line, col, message } => Self {
                error: message,
                code: "html-parse",
                file: Some(entry.to_owned()),
                line: Some(line),
                column: Some(col),
            },
            ParseError::InFile { path, source } => Self::parse(*source, &path),
            ParseError::Script(error) => {
                let mut failure = Self::new(&error);
                let message = error.to_string();
                if message == "Script execution exceeded its time budget" {
                    failure.code = "script-timeout";
                }
                let location = message
                    .strip_prefix("JavaScript error: ")
                    .map(|value| {
                        value
                            .strip_prefix("element at ")
                            .or_else(|| value.strip_prefix("source at "))
                            .unwrap_or(value)
                    })
                    .and_then(|value| value.split_once(": ").map(|(location, _)| location))
                    .map(|value| {
                        value
                            .strip_suffix(')')
                            .and_then(|context| context.rsplit_once(" (script at "))
                            .map_or(value, |(_, site)| site)
                    })
                    .and_then(|value| value.rsplit_once(':'))
                    .and_then(|(location, column)| {
                        let (file, line) = location.rsplit_once(':')?;
                        Some((
                            file,
                            line.parse::<usize>().ok()?,
                            column.parse::<usize>().ok()?,
                        ))
                    });
                if let Some((file, line, column)) = location {
                    failure.file = Some(file.to_owned());
                    failure.line = Some(line);
                    failure.column = Some(column);
                } else {
                    failure.file = Some(entry.to_owned());
                }
                failure
            }
            ParseError::Io { path, source } => Self {
                file: Some(entry.to_owned()),
                code: "missing-asset",
                ..Self::new(format!("{path}: {source}"))
            },
            other => Self {
                file: Some(entry.to_owned()),
                ..Self::new(other)
            },
        }
    }
}

fn main() -> io::Result<()> {
    let mut bytes = Vec::new();
    io::stdin()
        .lock()
        .take(MAX_REQUEST_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let response = run(&bytes).and_then(|roots| {
        let encoded = serde_json::to_vec(&pack_expanded_markup(roots)).map_err(Failure::new)?;
        if encoded.len() > MAX_EXPANDED_BYTES {
            return Err(Failure::new(
                "expanded deck exceeds its transport byte budget",
            ));
        }
        Ok(encoded)
    });
    let mut stdout = io::stdout().lock();
    match response {
        Ok(encoded) => stdout.write_all(&encoded),
        Err(failure) => serde_json::to_writer(stdout, &failure).map_err(io::Error::other),
    }
}

fn run(input: &[u8]) -> Result<Vec<RawNode>, Failure> {
    if input.len() as u64 > MAX_REQUEST_BYTES {
        return Err(Failure::new(
            "script project exceeds its request byte budget",
        ));
    }
    let request: Request = serde_json::from_slice(input).map_err(Failure::new)?;
    if request.files.len() > 512 {
        return Err(Failure::new("script project contains too many files"));
    }
    let entry = normalize_asset_path(&request.entry)
        .ok_or_else(|| Failure::new("expected a project-relative entry path"))?;
    let root = Path::new(&entry).parent().unwrap_or_else(|| Path::new(""));
    let mut project = MemoryAssets::new();
    for (path, content) in request.files {
        project
            .insert(&path, content.into_bytes())
            .map_err(Failure::new)?;
    }
    let source_bytes = project
        .get(&entry)
        .ok_or_else(|| Failure::new("entry file is not in the project"))?;
    let source = std::str::from_utf8(&source_bytes).map_err(Failure::new)?;

    let options = CompileOptions {
        security: SecurityPolicy::script_worker(),
        limits: ResourceLimits::untrusted(),
        virtual_assets: project
            .paths()
            .filter_map(|path| {
                let key = Path::new(path).strip_prefix(root).ok()?;
                Some((PathBuf::from(key), project.get(path)?))
            })
            .collect(),
    };
    options
        .run(|| expand_project_markup(source, &project, &entry))
        .map_err(|error| Failure::parse(error, &entry))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collect_markup(nodes: &[RawNode], text: &mut String, styles: &mut Vec<String>) {
        for node in nodes {
            match node {
                RawNode::Text(value) | RawNode::LocatedText { text: value, .. } => {
                    text.push_str(value);
                }
                RawNode::Element(element) => {
                    if let Some(style) = element.attrs.get("style") {
                        styles.push(style.clone());
                    }
                    collect_markup(&element.children, text, styles);
                }
            }
        }
    }

    #[test]
    fn wasi_worker_uses_the_shared_script_expansion_for_new_bindings() {
        let source = r##"
          <deck>
            <script>
              const items = { b: { label: 'Bee' }, a: { label: 'Aye' } };
              const styleVars = { '--accent': '#123456', '--literal': '"x; y"', '--calc': 'calc(1px + 2px)' };
            </script>
            <component name="card">
              <p p-style-vars="{{ styleVars }}">{{ key }}={{ props.value.label }}|{{ value === props.value }}</p>
            </component>
            <card p-for="(value, key) in items" bind:value="{{ value }}" />
          </deck>
        "##;
        let request = serde_json::json!({
            "entry": "deck.html",
            "files": { "deck.html": source },
        });
        let encoded = serde_json::to_vec(&request).unwrap();
        let roots = run(&encoded).unwrap_or_else(|failure| panic!("{}", failure.error));
        let mut text = String::new();
        let mut styles = Vec::new();
        collect_markup(&roots, &mut text, &mut styles);
        assert!(text.contains("b=Bee|true"), "{text}");
        assert!(text.contains("a=Aye|true"), "{text}");
        assert_eq!(styles.len(), 2, "{styles:?}");
        for style in styles {
            let declarations = presentlib_parse::css::parse_declarations(&style);
            assert_eq!(
                declarations
                    .iter()
                    .map(|declaration| (declaration.name.as_str(), declaration.value.as_str()))
                    .collect::<Vec<_>>(),
                [
                    ("--accent", "#123456"),
                    ("--literal", "\"x; y\""),
                    ("--calc", "calc(1px + 2px)"),
                ]
            );
        }
    }

    #[test]
    fn nested_component_error_keeps_the_definition_as_primary_location() {
        let source = "<deck>\n  <component name=\"card\">\n    <p>{{ missing.value }}</p>\n  </component>\n  <slide><card /></slide>\n</deck>";
        let request = serde_json::json!({
            "entry": "deck.html",
            "files": { "deck.html": source },
        });
        let encoded = serde_json::to_vec(&request).unwrap();
        let failure = run(&encoded).unwrap_err();
        assert_eq!(failure.file.as_deref(), Some("deck.html"));
        assert_eq!(failure.line, Some(3));
        assert_eq!(failure.column, Some(5));
        assert!(
            failure.error.contains("component use at deck.html:5:10"),
            "{}",
            failure.error
        );
    }

    #[test]
    fn conditional_branches_skip_html_comments_and_keep_loop_scope() {
        let source = r#"<deck>
          <script>const items = ['first', 'middle', 'last'];</script>
          <slide><div p-for="item in items">
            <p p-if="item === 'first'">first</p>
            <!-- comments do not break the branch chain -->
            <p p-else-if="item === 'middle'">{{ item }}</p>
            <!-- nor does a comment before else -->
            <p p-else>fallback</p>
          </div></slide>
        </deck>"#;
        let request = serde_json::json!({
            "entry": "deck.html",
            "files": { "deck.html": source },
        });
        let encoded = serde_json::to_vec(&request).unwrap();
        let roots = run(&encoded).unwrap_or_else(|failure| panic!("{}", failure.error));
        let mut text = String::new();
        collect_markup(&roots, &mut text, &mut Vec::new());
        for expected in ["first", "middle", "fallback"] {
            assert!(text.contains(expected), "{text}");
        }
        assert_eq!(text.matches("fallback").count(), 1, "{text}");
    }
}
