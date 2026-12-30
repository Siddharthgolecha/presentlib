#!/usr/bin/env bash
# Build the presentlib WebAssembly package for the browser playground.
#
#   scripts/build-wasm.sh
#
# Outputs (both git-ignored):
#   playground/src/wasm/pkg/        wasm-bindgen `--target web` package and separate WASI script worker
#   playground/public/build-info.json
#
# Environment knobs:
#   PROFILE                 cargo profile (default: wasm-release)
#   PLAYGROUND_DEBUG_HOOKS  1 (default) builds with `--features debug-hooks` (Compiler.debugTrap(), used by
#                           the e2e crash-recovery tests). Published builds MUST set it to 0.
#   SKIP_OPT                1 skips wasm-opt even when it is installed
#   SOURCE_DATE_EPOCH       fixes builtAt in build-info.json (reproducible output)
#
# Needs: Rust targets wasm32-unknown-unknown and wasm32-wasip1, pinned wasm-bindgen-cli
# (scripts/wasm-bindgen-version.py), Python 3, and WASI SDK 24. Set WASI_SDK for an
# existing installation. Otherwise the QuickJS dependency downloads the pinned SDK.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

PROFILE="${PROFILE:-wasm-release}"
PLAYGROUND_DEBUG_HOOKS="${PLAYGROUND_DEBUG_HOOKS:-1}"
SKIP_OPT="${SKIP_OPT:-0}"
TARGET=wasm32-unknown-unknown
PKG_DIR="$ROOT/playground/src/wasm/pkg"
INFO_FILE="$ROOT/playground/public/build-info.json"

log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

command -v cargo >/dev/null 2>&1 || die "cargo not found on PATH"
command -v python3 >/dev/null 2>&1 || die "python3 not found on PATH"
command -v wasm-bindgen >/dev/null 2>&1 \
  || die "wasm-bindgen not found on PATH; install it with: cargo install wasm-bindgen-cli --version $(python3 scripts/wasm-bindgen-version.py) --locked"

# --- provenance --------------------------------------------------------------------------------
PRESENTLIB_COMMIT="$(git rev-parse --short HEAD 2>/dev/null || echo unknown)"
if [ -n "$(git status --porcelain -- crates playground scripts Cargo.toml Cargo.lock 2>/dev/null)" ]; then
  PRESENTLIB_DIRTY=1
else
  PRESENTLIB_DIRTY=0
fi
export PRESENTLIB_COMMIT PRESENTLIB_DIRTY

# --- toolchain checks --------------------------------------------------------------------------
WANT_BINDGEN="$(python3 scripts/wasm-bindgen-version.py)"
HAVE_BINDGEN="$(wasm-bindgen --version | awk '{print $2}')"
if [ "$HAVE_BINDGEN" != "$WANT_BINDGEN" ]; then
  die "wasm-bindgen CLI is $HAVE_BINDGEN but Cargo.lock pins $WANT_BINDGEN; run: cargo install wasm-bindgen-cli --version $WANT_BINDGEN --locked --force"
fi

# --- compile -----------------------------------------------------------------------------------
CARGO_ARGS=(build -p presentlib-wasm --target "$TARGET" --profile "$PROFILE" --locked)
FEATURES=""
if [ "$PLAYGROUND_DEBUG_HOOKS" = "1" ]; then
  CARGO_ARGS+=(--features debug-hooks)
  FEATURES="debug-hooks"
fi
log "cargo ${CARGO_ARGS[*]} (commit $PRESENTLIB_COMMIT, dirty=$PRESENTLIB_DIRTY)"
cargo "${CARGO_ARGS[@]}"
log "building the standalone QuickJS script worker (wasm32-wasip1)"
cargo build -p presentlib-script-worker --target wasm32-wasip1 --profile wasm-release --locked

# Cargo names the output directory after the profile, except for the built-in `dev` profile.
PROFILE_DIR="$PROFILE"
[ "$PROFILE" = "dev" ] && PROFILE_DIR=debug
WASM_IN="${CARGO_TARGET_DIR:-$ROOT/target}/$TARGET/$PROFILE_DIR/presentlib_wasm.wasm"
[ -f "$WASM_IN" ] || die "expected cargo output not found: $WASM_IN"

# --- wasm-bindgen ------------------------------------------------------------------------------
log "wasm-bindgen $HAVE_BINDGEN --target web -> playground/src/wasm/pkg"
rm -rf "$PKG_DIR"
mkdir -p "$PKG_DIR" "$(dirname "$INFO_FILE")"
wasm-bindgen --target web --typescript --out-dir "$PKG_DIR" --out-name presentlib_wasm "$WASM_IN"
WASM_OUT="$PKG_DIR/presentlib_wasm_bg.wasm"
[ -f "$WASM_OUT" ] || die "wasm-bindgen did not produce $WASM_OUT"
RAW_BYTES="$(wc -c < "$WASM_OUT" | tr -d ' ')"
SCRIPT_WASM_IN="${CARGO_TARGET_DIR:-$ROOT/target}/wasm32-wasip1/wasm-release/presentlib-script-worker.wasm"
SCRIPT_WASM_OUT="$PKG_DIR/presentlib-script-worker.wasm"
cp "$SCRIPT_WASM_IN" "$SCRIPT_WASM_OUT"

# --- wasm-opt ----------------------------------------------------------------------------------
OPTIMIZED=false
if [ "$SKIP_OPT" = "1" ]; then
  log "SKIP_OPT=1: not running wasm-opt"
elif ! command -v wasm-opt >/dev/null 2>&1; then
  printf 'warning: wasm-opt not found on PATH (install binaryen); shipping the unoptimised module\n' >&2
else
  log "wasm-opt -Oz ($(wasm-opt --version))"
  OPT_TMP="$WASM_OUT.opt"
  if wasm-opt -Oz \
      --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int \
      --enable-mutable-globals --enable-reference-types --enable-multivalue \
      --strip-debug --strip-producers \
      "$WASM_OUT" -o "$OPT_TMP"; then
    mv "$OPT_TMP" "$WASM_OUT"
    OPTIMIZED=true
  else
    rm -f "$OPT_TMP"
    printf 'warning: wasm-opt failed; continuing with the unoptimised module\n' >&2
  fi
fi

# --- sizes + build-info.json -------------------------------------------------------------------
export WASM_OUT INFO_FILE RAW_BYTES OPTIMIZED FEATURES PROFILE ROOT
export RUSTC_VERSION="$(rustc --version)"
export WASM_BINDGEN_VERSION="$HAVE_BINDGEN"
python3 - <<'PY'
import datetime
import gzip
import json
import os
import re
from pathlib import Path

wasm = Path(os.environ["WASM_OUT"]).read_bytes()
gz = gzip.compress(wasm, compresslevel=9, mtime=0)
try:
    import brotli
    br = len(brotli.compress(wasm, quality=11))
except ImportError:
    br = None

workspace = Path(os.environ["ROOT"], "Cargo.toml").read_text(encoding="utf-8")
section = re.search(r"\[workspace\.package\](.*?)(?:\n\[|\Z)", workspace, re.S)
version_match = section and re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.M)
version = version_match.group(1) if version_match else "unknown"

epoch = os.environ.get("SOURCE_DATE_EPOCH")
now = datetime.datetime.fromtimestamp(int(epoch), datetime.timezone.utc) if epoch else datetime.datetime.now(datetime.timezone.utc)

features = [f for f in os.environ["FEATURES"].split(",") if f]
info = {
    "version": version,
    "commit": os.environ["PRESENTLIB_COMMIT"],
    "dirty": os.environ["PRESENTLIB_DIRTY"] == "1",
    "builtAt": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
    "wasmBytes": len(wasm),
    "wasmRawBytes": int(os.environ["RAW_BYTES"]),
    "wasmGzipBytes": len(gz),
    "wasmBrotliBytes": br,
    "optimized": os.environ["OPTIMIZED"] == "true",
    "features": features,
    "profile": os.environ["PROFILE"],
    "rustc": os.environ["RUSTC_VERSION"],
    "wasmBindgen": os.environ["WASM_BINDGEN_VERSION"],
}
Path(os.environ["INFO_FILE"]).write_text(json.dumps(info, indent=2) + "\n", encoding="utf-8")

def kib(n):
    return "n/a" if n is None else f"{n / 1024:,.1f} KiB"

print()
print("WebAssembly size")
print("  stage                 bytes        size")
print(f"  wasm-bindgen output {int(os.environ['RAW_BYTES']):>10,}  {kib(int(os.environ['RAW_BYTES'])):>12}")
print(f"  shipped ({'wasm-opt' if info['optimized'] else 'unoptimised'}) {len(wasm):>7,}  {kib(len(wasm)):>12}")
print(f"  gzip -9             {len(gz):>10,}  {kib(len(gz)):>12}")
print(f"  brotli -11          {'' if br is None else format(br, ',') :>10}  {kib(br):>12}")
print()
PY
log "wrote playground/public/build-info.json"
