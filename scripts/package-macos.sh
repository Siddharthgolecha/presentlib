#!/usr/bin/env bash
# Run on each native Mac from the same clean release commit, before tagging.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $(uname -s) != Darwin ]]; then
  echo 'Run on macOS to build and smoke-test a native release archive.' >&2
  exit 1
fi
if [[ -n $(git status --porcelain) ]]; then
  echo 'Start with a clean checkout.' >&2
  exit 1
fi
target=$(rustc -vV | sed -n 's/^host: //p')
case "$target" in
  aarch64-apple-darwin|x86_64-apple-darwin) ;;
  *) echo "Unsupported Rust host: $target" >&2; exit 1 ;;
esac
version=$(cargo metadata --locked --no-deps --format-version 1 |
  python3 -c 'import json,sys; print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"] == "presentlib-cli"))')
python3 scripts/extract-release-notes.py "v$version" >/dev/null
out="target/dist/v$version"
mkdir -p "$out"
cargo build --locked --release --target "$target" --target-dir target -p presentlib-cli
archive="presentlib-$target.tar.gz"
COPYFILE_DISABLE=1 tar -czf "$out/$archive" -C "target/$target/release" presentlib
tmp=$(mktemp -d)
trap 'rm -r -- "$tmp"' EXIT
tar -xzf "$out/$archive" -C "$tmp"
"$tmp/presentlib" --version | grep -F " $version"
"$tmp/presentlib" build examples/hello.html --strict -o "$tmp/hello.pptx"
test -s "$tmp/hello.pptx"
git rev-parse HEAD
(cd "$out" && shasum -a 256 "$archive")
