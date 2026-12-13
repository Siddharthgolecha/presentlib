#!/usr/bin/env bash
set -euo pipefail

script_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
presentlib_bin="${script_dir}/../../../target/debug/presentlib"

if [[ ! -x "$presentlib_bin" ]]; then
  presentlib_bin="presentlib"
fi

echo "==> 1. Building corporate template PPTX and previews..."
"$presentlib_bin" lint "$script_dir/template-source.html" --strict
"$presentlib_bin" build "$script_dir/template-source.html" --strict \
  -o "$script_dir/corporate-template.pptx" \
  --svg "$script_dir/template-svg"

echo "==> 2. Building deck inheriting corporate template and reusing slide..."
"$presentlib_bin" lint "$script_dir/deck.html" --strict
"$presentlib_bin" build "$script_dir/deck.html" --strict \
  -o "$script_dir/deck.pptx" \
  --svg "$script_dir/deck-svg"

echo "==> 3. Building HTML layout deck..."
"$presentlib_bin" lint "$script_dir/layouts.html" --strict
"$presentlib_bin" build "$script_dir/layouts.html" --strict \
  -o "$script_dir/layouts.pptx" \
  --svg "$script_dir/layouts-svg"

echo "==> 4. Decompiling template and verifying roundtrip fidelity..."
"$presentlib_bin" decompile "$script_dir/corporate-template.pptx" \
  -o "$script_dir/decompiled" \
  --verify-roundtrip \
  --report "$script_dir/decompile-report.json"

echo "==> 5. Verifying decompiled deck builds cleanly..."
"$presentlib_bin" lint "$script_dir/decompiled/deck.html" --strict
"$presentlib_bin" build "$script_dir/decompiled/deck.html" --strict \
  -o "$script_dir/recompiled.pptx"

echo "==> All builds, slide reuse, and decompile roundtrips completed successfully!"
