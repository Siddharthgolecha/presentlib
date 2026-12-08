# Contributing

Thanks for helping improve presentlib. For substantial changes, open an issue first so we can discuss scope. Small fixes and documentation improvements are welcome as pull requests.

## Set up

Install stable Rust, Clang and libclang. For the legacy Python tests, install Python 3.12 or later and [uv](https://docs.astral.sh/uv/). Clone your fork, create a branch, and run:

```bash
PYO3_PYTHON=python3.12 cargo test --workspace --locked
uv run --locked pytest -q
cargo run --locked -p presentlib-cli -- build examples/hello.html -o /tmp/presentlib-hello.pptx
```

The Python render tests may skip checks when optional software or reference images are unavailable. LibreOffice is optional for normal development and is needed for rendered verification. On Linux, QuickJS's bindgen build requires `clang` and `libclang-dev`.

## Submit a change

1. Describe the problem or feature and link any related issue.
2. Keep changes focused, add tests where behavior changes, and update relevant documentation.
3. Run the checks above, or explain what you could not run in the pull request.
4. Open a pull request against `main`. Maintainers will review it as time permits.

For bugs, include a minimal deck or sample that you are allowed to share, the command used, the expected and actual behavior, and your environment. Avoid including private presentations or sensitive data.

By submitting a contribution, you agree to license it under the [Apache License 2.0](LICENSE). Be respectful and follow the [code of conduct](CODE_OF_CONDUCT.md).
