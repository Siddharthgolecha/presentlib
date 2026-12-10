//! Snapshot test for `highlight_code`: realistic samples in every supported language plus
//! edge cases (unterminated strings and comments, empty input, unknown language).
//!
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-ir --test highlight_snapshots`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;

use presentlib_ir::highlight::highlight_code;

const SAMPLES: &[(&str, &str)] = &[
    (
        "rust",
        "#[derive(Debug)]\nstruct P<'a> { x: &'a str }\n// line comment\nfn main() -> Result<(), String> {\n    let c = 'x'; let n = 0xFF + 3.14e2;\n    println!(\"hi {}\", n); /* block */\n    Ok(())\n}\n",
    ),
    (
        "python",
        "@dataclass\ndef f(x: int) -> str:\n    \"\"\"doc\n    string\"\"\"\n    return f\"{x}\" if x else 'none'  # c\n",
    ),
    (
        "typescript",
        "export class A<T> { x: number = 1; }\nconst s = `t ${1}`; // c\n",
    ),
    (
        "html",
        "<div class=\"a\" id='b'>hi &amp; <!-- c --><br/></div>\n",
    ),
    (
        "css",
        "a:hover > .b { color: #fff; margin: 0 auto !important; } /* c */\n@media (x) { p { top: 1px } }\n",
    ),
    (
        "json",
        "{\"a\": [1, 2.5, true, null], \"b\": {\"c\": \"s\"}}\n",
    ),
    (
        "bash",
        "if [ -f x ]; then echo \"hi\" | grep h; fi # c\nexport A=$B\n",
    ),
    (
        "sql",
        "SELECT a, COUNT(*) FROM t WHERE x = 1 -- c\nGROUP BY a;\n",
    ),
    ("yaml", "a: 1\nb: [true, null]\nc: \"d\" # c\n"),
    ("go", "func main() { x := 1; ch := make(chan int) }\n"),
    ("java", "public class A { private int x; void f() {} }\n"),
    ("cpp", "#include <x>\nint main() { return 0; }\n"),
    ("", "plain text\nsecond line\n"),
    ("cobol", "MOVE 1 TO X.\n"),
    ("rust", "let s = \"unterminated\nfn x() {"),
    ("rust", "/* unterminated block"),
    ("python", "\"\"\"unterminated"),
    ("html", "<div class=\"unterminated"),
    ("css", "a { color: red"),
    ("json", "{\"k\":"),
    ("rust", ""),
    ("rust", "\n\n"),
];

#[test]
fn highlight_code_tokens_are_stable() {
    let mut log = String::new();
    for (lang, code) in SAMPLES {
        let tokens = highlight_code(code, if lang.is_empty() { None } else { Some(lang) });
        writeln!(log, "=== {lang:?} {code:?}").unwrap();
        for (i, line) in tokens.iter().enumerate() {
            let cells: Vec<String> = line
                .iter()
                .map(|t| format!("{:?}:{:?}", t.kind, t.text))
                .collect();
            writeln!(log, "{i}: {}", cells.join(" ")).unwrap();
        }
    }
    snapshot::assert_snapshot("highlight_code", &log);
}
