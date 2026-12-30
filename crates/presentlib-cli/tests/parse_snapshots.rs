//! Snapshot test for the HTML parser: every example deck, the coverage fixture deck and a
//! stress deck for inline formatting, animations, attributes, tables and malformed input.
//!
//! The parsed `Deck` is serialised through `serde_json::Value` so map keys come out sorted
//! (several IR fields are `HashMap`s, whose `Debug` order changes between runs). The example
//! decks are stored as a digest; the stress deck is stored in full so a diff is readable.
//!
//! Lives in the CLI crate because it already depends on both the parser and `serde_json`.
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-cli --test parse_snapshots`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use presentlib_parse::parse_deck_str;

const DECKS: &[&str] = &[
    "examples/hello.html",
    "crates/presentlib-cli/tests/fixtures/features/v02_features.html",
    "crates/presentlib-cli/tests/fixtures/features/v021_features.html",
    "crates/presentlib-cli/tests/fixtures/features/v060_features.html",
    "examples/charts_gallery.html",
    "examples/smartart_gallery.html",
    "examples/data_driven.html",
    "examples/guide/08-integration/multifile/deck.html",
    "crates/presentlib-cli/tests/fixtures/coverage/deck.html",
];

const STRESS: &str = r##"
<deck title="Stress" theme="dark" size="4:3">
  <style>.a { color: red; } h1 { margin: 4pt 8pt; }</style>
  <slide name="Inline" notes="n1" transition="fade" transition-duration="500ms" layout="Title">
    <h1 placeholder=" title " id="t" class="a b" style="color: #123456; margin-top: 3pt" group>Plain <b>bold <i>both</i></b> <u>under</u> <s>strike</s> <del>del</del></h1>
    <p>Text <code>code</code> <mark>default</mark> <mark bg="#ff0">bg</mark> <mark style="background-color: pink">style</mark> <sup>up</sup><sub>down</sub> <a href="https://x.y/?a=1&amp;b=2">link</a> <a>nohref</a></p>
    <p>Line one<br/>Line two<br>Line three <m> E = mc^2 </m> <m>  </m> &lt;escaped&gt; &amp; &#169; &nbsp;x</p>
    <p color="primary">Colour attr <span style="color: #abcdef">styled</span> <em style="color: green; color: blue">em</em></p>
    <p>Slide <slide-number/> of <slide-count/></p>
    <p><b><i><u><s><code>nested</code></s></u></i></b>   spaced     out
      newline</p>
  </slide>
  <slide animate="fade">
    <h2 animate="fly-in" animate-order="3" animate-duration="750ms" animate-trigger="with-previous" animate-dir="left" animate-delay="100ms">A</h2>
    <h2 animate="FLY" animate-trigger="after" animate-direction="Bottom">B</h2>
    <h2 animate="wipe" animate-trigger="with_previous" animate-dir="r" animate-duration="bad">C</h2>
    <h2 animate="zoom" animate-dir="sideways" animate-delay="x">D</h2>
    <h2 animate="float_in" animate-dir="up">E</h2>
    <h2 animate="fade" animate-dir="top" animate-delay="250">E2</h2>
    <h2 animate="fade" animate-dir="D" animate-order="0">E3</h2>
    <h2 animate="fade" animate-dir="l" animate-trigger="WITH">E4</h2>
    <h2 animate="split">F</h2><h2 animate="fade-out">G</h2><h2 animate="disappear">H</h2>
    <h2 animate="pulse">I</h2><h2 animate="grow">J</h2><h2 animate="appear">K</h2>
    <h2 animate="unknown">L</h2><h2 animate="">M</h2>
    <box group="false" id="g1"><p>no group</p></box>
    <box group=""><p>empty group</p></box>
    <box group="true" placeholder="" data-x="1" custom="keep"><p>kept</p></box>
    <box transition="slide" transition-dir="up" animate-order="1"><p>t</p></box>
  </slide>
  <slide>
    <table borders="all" zebra><thead><tr><th>A</th><th colspan="2" align="right">B</th></tr></thead>
      <tbody><tr><td rowspan="2">1</td><td><b>x</b> y</td><td bg="#eee" color="red">3</td></tr><tr><td>4</td><td></td></tr></tbody></table>
    <ul smartart="basic-block-list"><li>One</li><li>Two<ul><li>Sub</li></ul></li></ul>
    <ol start="3"><li>c</li><li>d</li></ol>
    <img src="a.png" alt="x" fit="cover" crop="1%,2%,3%,4%"/>
    <codeblock lang="rust" line-numbers highlight="1,3-4">fn x() {}
let y = 1;</codeblock>
    <row><box flex="1"/><spacer/></row>
  </slide>
  <slide></slide>
</deck>
"##;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace root")
}

fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in text.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Canonical text of the parse result, with the machine-specific root path masked.
fn dump(source: &str, base: Option<&Path>, root: &str) -> String {
    let text = match parse_deck_str(source, base) {
        Ok(deck) => {
            let mut value = serde_json::to_value(&deck).expect("deck serialises");
            omit_compiler_source_metadata(&mut value);
            normalize_source_paths(&mut value, root);
            serde_json::to_string_pretty(&value).expect("json text")
        }
        Err(e) => format!("ERR {e}"),
    };
    text.replace(root, "<root>")
}

fn normalize_source_paths(value: &mut serde_json::Value, root: &str) {
    match value {
        serde_json::Value::String(text) if text.contains(root) => {
            *text = text.replace(root, "<root>").replace('\\', "/");
        }
        serde_json::Value::Object(fields) => {
            for child in fields.values_mut() {
                normalize_source_paths(child, root);
            }
        }
        serde_json::Value::Array(items) => {
            for child in items {
                normalize_source_paths(child, root);
            }
        }
        _ => {}
    }
}

/// Source paths are tested by the CSS integration fixture. Omit them from the readable
/// snapshot of the lowered deck so repeated sibling metadata does not obscure semantic changes.
fn omit_compiler_source_metadata(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(fields) => {
            if fields.contains_key("text") && fields.contains_key("superscript") {
                fields.remove("source_path");
                fields.remove("source_text");
            }
            if fields.contains_key("rowspan") && fields.contains_key("spans") {
                fields.remove("source_path");
            }
            for child in fields.values_mut() {
                omit_compiler_source_metadata(child);
            }
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(omit_compiler_source_metadata),
        _ => {}
    }
}

#[test]
fn parsed_decks_are_stable() {
    let root = root();
    let root_str = root.display().to_string();
    let mut log = String::new();
    for rel in DECKS {
        let path = root.join(rel);
        let source = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{rel}: {e}"));
        let text = dump(&source, path.parent(), &root_str);
        writeln!(log, "{rel}: len={} hash={:016x}", text.len(), fnv1a(&text)).unwrap();
    }
    let stress = dump(STRESS, None, &root_str);
    writeln!(
        log,
        "stress: len={} hash={:016x}",
        stress.len(),
        fnv1a(&stress)
    )
    .unwrap();
    for (label, src) in [
        ("empty", ""),
        ("no deck", "<p>hi</p>"),
        ("unclosed", "<deck><slide><p>x"),
        ("bad nesting", "<deck><slide><b><i>x</b></i></slide></deck>"),
    ] {
        let text = dump(src, None, &root_str);
        writeln!(
            log,
            "{label}: len={} hash={:016x}",
            text.len(),
            fnv1a(&text)
        )
        .unwrap();
    }
    snapshot::assert_snapshot("parse_decks_digest", &log);
    snapshot::assert_snapshot("parse_stress_deck", &stress);
}

#[test]
fn parse_output_is_deterministic() {
    let root = root().display().to_string();
    assert_eq!(dump(STRESS, None, &root), dump(STRESS, None, &root));
}
