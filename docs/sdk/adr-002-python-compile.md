# ADR 002: Native Python compilation

Extend `presentlib_rs` without changing the v1 wire contract. The Python API
selects PPTX, SVG, inspection, and validation from one Rust compilation. Only
the wire adapter encodes PowerPoint bytes as base64. Validation without an
export still performs layout so it can report warnings such as overflow.

The result is a read-only snapshot, independent of later authored edits.
`CompileError` remains a `ValueError` with a JSON message. Saving and opening
paths are separate from virtual compilation, which cannot read local files.
