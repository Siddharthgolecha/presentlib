# ADR 001 · Shared compiler session

At 7ce4e2e local main and origin/main agree. The CLI owns filesystem and script policy, Python has native layout helpers and the playground supplies virtual files and isolated script expansion. Native WASM library tests passed 31/31 with cargo test --locked --offline -p presentlib-wasm --lib.

Extract the host-independent playground session into presentlib-sdk. Keep the browser adapter and existing exports. Use a versioned JSON document lowered to escaped declarative markup in Rust so parser normalization and security checks apply equally. Keep internal Deck out of the wire contract. Bindings can pass JSON and receive bytes without depending on each other. Preserve legacy hosts for filesystem and script workflows. Native addon packaging and direct IR construction remain open.

The maintainer approved deny for generated Node registration only after napi 3.18 failed with E0453 under forbid. Keep the crate free of handwritten unsafe code. Use the local platform binary for development and defer registry publication. V1 rejects unknown document fields. Future incompatible document shapes require an explicit new version.
