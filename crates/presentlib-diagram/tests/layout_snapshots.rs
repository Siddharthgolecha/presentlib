//! Snapshot test for `compile_diagram`: flowcharts in every direction and size (cycles,
//! subgraphs, self-loops, styles) and sequence diagrams.
//!
//! Update with `UPDATE_SNAPSHOTS=1 cargo test -p presentlib-diagram`.

#[path = "../../../test-support/snapshot.rs"]
mod snapshot;

use std::fmt::Write as _;

use presentlib_diagram::compile_diagram;
use presentlib_ir::Theme;

const FLOWCHARTS: &[&str] = &[
    "A[Start] --> B{Choice}\nB -->|yes| C(Done)\nB -->|no| D[(Store)]\nD --> A",
    "A --> B --> C\nA --> C\nC --> A",
    "A --> A\nA --> B\nB -.-> C\nC ==> D",
    "subgraph one [Group One]\n  A --> B\nend\nsubgraph two\n  C --> D\nend\nB --> C",
    "A([Rounded]) --> B[[Sub]]\nB --> C((Circle))\nC --> D>Flag]\nstyle A fill:#f9f,stroke:#333\nclassDef hot fill:#f00\nclass B hot",
    "A[Only]",
    "A --> B\nA --> C\nA --> D\nB --> E\nC --> E\nD --> E\nE --> F\nF --> G\nF --> H",
];
const DIRECTIONS: &[&str] = &["TD", "TB", "BT", "LR", "RL"];
const SEQUENCES: &[&str] = &[
    "participant A as Alice\nparticipant B as Bob\nA->>B: Hello\nB-->>A: Hi\nA-)B: async\nNote over A,B: shared\nNote right of B: aside",
    "A->>A: self\nloop Every minute\n  A->>B: ping\nend\nalt ok\n  B->>A: pong\nelse fail\n  B-xA: err\nend",
    "actor U\nU->>S: request\nactivate S\nS->>D: query\nD-->>S: rows\ndeactivate S\nS-->>U: response",
];
const SIZES: &[(f32, f32)] = &[(400.0, 300.0), (800.0, 400.0), (120.0, 90.0)];

fn dump(log: &mut String, label: &str, source: &str, w: f32, h: f32) {
    let theme = Theme::default_theme();
    writeln!(log, "=== {label} {w}x{h}\n{source}").unwrap();
    match compile_diagram(source, w, h, &theme) {
        Ok(elements) => {
            for e in elements {
                writeln!(log, "{e:?}").unwrap();
            }
        }
        Err(e) => writeln!(log, "ERR {e:?}").unwrap(),
    }
}

#[test]
fn diagrams_lay_out_the_same_elements() {
    let mut log = String::new();
    for (i, body) in FLOWCHARTS.iter().enumerate() {
        for dir in DIRECTIONS {
            for &(w, h) in SIZES {
                let source = format!("flowchart {dir}\n{body}");
                dump(&mut log, &format!("flowchart#{i}/{dir}"), &source, w, h);
            }
        }
    }
    for (i, body) in SEQUENCES.iter().enumerate() {
        for &(w, h) in SIZES {
            let source = format!("sequenceDiagram\n{body}");
            dump(&mut log, &format!("sequence#{i}"), &source, w, h);
        }
    }
    for bad in [
        "",
        "%% only comment",
        "pie\n\"a\": 1",
        "flowchart TD\nA -->",
    ] {
        dump(&mut log, "edge", bad, 200.0, 100.0);
    }
    snapshot::assert_snapshot("diagram_layout", &log);
}
