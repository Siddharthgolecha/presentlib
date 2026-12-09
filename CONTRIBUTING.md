# Contributing

Thanks for helping improve presentlib. For substantial changes, open an issue first so we can discuss scope. Small fixes and documentation improvements are welcome as pull requests.

## Set up

Install stable Rust, Python 3.12 or later (for the `presentlib-py` PyO3 bindings), Clang and libclang. Clone your fork, create a branch, and run:

```bash
PYO3_PYTHON=python3.12 cargo test --workspace --locked
cargo run --locked -p presentlib-cli -- build examples/hello.html -o /tmp/presentlib-hello.pptx
```

LibreOffice is optional for normal development and is needed for rendered verification. On Linux, QuickJS's bindgen build requires `clang` and `libclang-dev`.

## Build the documentation

The docs site is an [mdBook](https://rust-lang.github.io/mdBook/) built from `docs/`, plus the `cargo doc` API reference. Install mdBook 0.5 with `cargo install mdbook --locked`, then:

```bash
mdbook serve --open                       # preview the book at http://localhost:3000
cargo doc --workspace --no-deps --open    # Rust API reference, written to target/doc
```

The pages link to source files with relative paths such as `../crates/presentlib-style/src/lib.rs:229`, which work on GitHub and in editors. In the published site `scripts/rewrite-docs-links.sh` turns them into GitHub links pinned to the version's commit or tag. To see that locally, and to include the API reference under `api/` as the site does:

```bash
scripts/rewrite-docs-links.sh Siddharthgolecha/presentlib "$(git rev-parse HEAD)" /tmp/docs-src
MDBOOK_BOOK__SRC=/tmp/docs-src mdbook build -d /tmp/site/dev
cargo doc --workspace --no-deps && cp -R target/doc /tmp/site/dev/api
```

`.github/workflows/docs.yml` builds the docs on every pull request that touches `docs/`, `crates/` or the doc tooling. It publishes to the `gh-pages` branch only from `main` (version `dev`) and from tags. Pushing a tag such as `v0.1.0` publishes that version and makes it the latest release, and older versions stay online. Each version's source links point at its own tag or commit. Tags must look like `vMAJOR.MINOR.PATCH`, optionally with a pre-release suffix (`v0.2.0-rc.1`).

When you add or rename a page in `docs/`, add it to `docs/SUMMARY.md`, or it will not appear in the book.

## Submit a change

1. Describe the problem or feature and link any related issue.
2. Keep changes focused, add tests where behavior changes, and update relevant documentation.
3. Run the checks above, or explain what you could not run in the pull request.
4. Open a pull request against `main`. Maintainers will review it as time permits.

For bugs, include a minimal deck or sample that you are allowed to share, the command used, the expected and actual behavior, and your environment. Avoid including private presentations or sensitive data.

By submitting a contribution, you agree to license it under the [Apache License 2.0](LICENSE). Be respectful and follow the [code of conduct](CODE_OF_CONDUCT.md).
