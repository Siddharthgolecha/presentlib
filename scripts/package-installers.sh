#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
target=$(rustc -vV | sed -n 's/^host: //p')
version=$(python3 -c 'import tomllib;print(tomllib.load(open("Cargo.toml","rb"))["workspace"]["package"]["version"])')
mkdir -p target/dist
case "$target" in
  *-apple-darwin)
    stage=$(mktemp -d)
    trap 'rm -rf "$stage"' EXIT
    mkdir -p "$stage/usr/local/bin"
    cp "target/$target/release/presentlib" "$stage/usr/local/bin/"
    pkgbuild --root "$stage" --identifier org.presentlib.cli --version "$version" --install-location / "target/dist/presentlib-$target.pkg"
    ;;
  x86_64-unknown-linux-gnu|aarch64-unknown-linux-gnu)
    arch=${target%%-*}
    cargo build --locked --release -p presentlib-cli
    stage=$(mktemp -d)
    trap 'rm -rf "$stage"' EXIT
    install -D target/release/presentlib "$stage/usr/bin/presentlib"
    for format in deb rpm; do
      package_arch=$arch
      if [ "$format" = deb ]; then
        deps=(-d 'libc6 >= 2.39' -d libgcc-s1)
        if [ "$arch" = x86_64 ]; then package_arch=amd64; else package_arch=arm64; fi
      else deps=(-d 'glibc >= 2.39' -d libgcc); fi
      fpm -s dir -t "$format" -n presentlib -v "$version" --architecture "$package_arch" "${deps[@]}" --license Apache-2.0 --description 'Compile HTML and CSS into editable PowerPoint' --url https://github.com/Siddharthgolecha/presentlib -p "target/dist/presentlib-$arch-linux-gnu.$format" -C "$stage" usr/bin/presentlib
    done
    ;;
  *) echo "Unsupported host $target" >&2; exit 1 ;;
esac
