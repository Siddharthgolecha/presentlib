# Stage the Python SDK without publishing

Run `maturin build --locked --release -m crates/presentlib-py/Cargo.toml`
and `maturin sdist -m crates/presentlib-py/Cargo.toml`. The wheel installs both
`presentlib` and `presentlib_rs` with type markers. An installed `presentlib_rs`
is also the compatibility interface used by the new package.

Install the wheel with `pip install --no-index /absolute/path/to/wheel.whl`
in a fresh environment. From a neutral directory, run `wheel_smoke.py`,
`python_compile_smoke.py`, and `python_objects_smoke.py` under `examples/sdk`.
Build a wheel from the unpacked sdist separately. Inspect `METADATA`, wheel
tags, type files, and binary linkage; record `sha256` and test on each target.

On the macOS 27.2.1 host used for development, use
`SDKROOT="$(xcrun --sdk macosx26.5 --show-sdk-path)"` when staging. The
predecessor wheel linked with the default SDK failed during dynamic loading.
Do not infer supported platforms or interpreters from an `abi3` tag alone.
Keep artifacts private until release and publication are authorized.
