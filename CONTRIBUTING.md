# Contributing

presentlib is open-source infrastructure for programmable presentations. We welcome contributions that strengthen the shared compiler foundation and enable an ecosystem of tools. The project is experimental and interfaces may change; see [VISION.md](VISION.md) for our direction.

Thanks for helping improve presentlib. For substantial changes, open an issue first so we can discuss scope. Small fixes and documentation improvements are welcome as pull requests.

## Set up

Install stable Rust, Python (for the `presentlib-py` PyO3 bindings), Clang and libclang. CI uses Python 3.12. The bindings support Python 3.10 or later. Clone your fork, create a branch, and run the same checks as CI:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
PYO3_PYTHON=python3.12 cargo test --workspace --locked
cargo run --locked -p presentlib-cli -- build examples/hello.html -o /tmp/presentlib-hello.pptx
```

LibreOffice is optional for normal development and is needed for rendered verification. On Linux, QuickJS's bindgen build requires `clang` and `libclang-dev`.

## Build the documentation

The docs site is a [Sphinx](https://www.sphinx-doc.org/) site using the [Shibuya](https://github.com/lepture/shibuya) theme, built from `docs/` with the configuration in `docs-assets/`, plus the `cargo doc` API reference. With Python 3.13 or newer, install the pinned tooling using `python -m pip install -r docs-assets/requirements.txt`, then:

```bash
sphinx-build -q -b html -c docs-assets docs /tmp/site/dev   # quick preview; open /tmp/site/dev/index.html
cargo doc --workspace --no-deps --open    # Rust API reference, written to target/doc
```

A quick preview warns about links that point outside `docs/` (they are not rewritten). The pages link to source files with relative paths such as `../crates/presentlib-style/src/lib.rs`, which work on GitHub and in editors. In the published site `scripts/rewrite-docs-links.sh` turns them into GitHub links pinned to the version's commit or tag. To see that locally, and to include the API reference under `api/` as the site does:

```bash
scripts/rewrite-docs-links.sh Siddharthgolecha/presentlib "$(git rev-parse HEAD)" /tmp/docs-src
sphinx-build -b html -c docs-assets /tmp/docs-src /tmp/site/dev
cargo doc --workspace --no-deps && cp -R target/doc /tmp/site/dev/api
```

`.github/workflows/docs.yml` builds the docs on every pull request that touches `docs/`, `docs-assets/`, `scripts/`, `crates/`, `Cargo.toml` or `Cargo.lock`. It publishes to the `gh-pages` branch only from `main` (version `dev`) and from tags. Pushing a tag such as `v0.1.0` publishes that version and makes it the latest release, and older versions stay online. Each version's source links point at its own tag or commit. Tags must look like `vMAJOR.MINOR.PATCH`, optionally with a pre-release suffix (`v0.2.0-rc.1`).

Three more things happen outside the normal flow:

- **Rebuild an old release with the current theme.** `v0.1.0` and `v0.2.0` were published with mdBook. `scripts/build-legacy-docs.sh <tag> <out-dir>` exports the tag's `docs/`, generates `index.md` and the `toctree` from its `SUMMARY.md`, and builds it with the current `docs-assets/`. The page text stays as it was at the tag. For example, `scripts/build-legacy-docs.sh v0.2.0 /tmp/site/v0.2.0`. To publish, run the **Docs** workflow manually (Actions > Docs > Run workflow) and pick `legacy_tag`. It also rebuilds that tag's `cargo doc` output into `api/`, and only that version directory on `gh-pages` is replaced.
- **Republish a version from another ref.** To add docs-only changes to an already tagged release (for example `v0.4.0`) without moving the tag, run the **Docs** workflow manually with `source_ref` set to the branch, tag or SHA to build (for example `release/v0.4.0`) and `version` set to the name to publish under (`v0.4.0`). Source links then point at the commit that was built.
- **Regenerate slide images.** The slide previews under `docs/images/` are rendered from `examples/guide/*` by `scripts/render-docs-images.sh`. Run it after changing an example or the renderer, and commit the updated images.

When you add or rename a page in `docs/`, add it to a `toctree` in `docs/index.md`, or it will not appear in the book.

## Submit a change

1. Describe the problem or feature and link any related issue.
2. Keep changes focused, add tests where behavior changes, and update relevant documentation. Before adding a dependency between workspace crates, check the [layering rules](docs/rust-architecture.md#layering): dependencies must point downward.
3. Run the checks above, or explain what you could not run in the pull request.
4. Open a pull request against `main`. Maintainers will review it as time permits.

For bugs, include a minimal deck or sample that you are allowed to share, the command used, the expected and actual behavior, and your environment. Avoid including private presentations or sensitive data.

By submitting a contribution, you agree to license it under the [Apache License 2.0](LICENSE). Be respectful and follow the [code of conduct](CODE_OF_CONDUCT.md).

## Release notes

Update the version's section in [CHANGELOG.md](CHANGELOG.md) when preparing a release. The
[Sync release notes](.github/workflows/release-notes.yml) workflow copies that section to the
GitHub release when it is published or edited and checks published releases when the changelog
changes on `main`. If the version has yet to appear on `main`, the workflow reads the changelog
at the release tag.
