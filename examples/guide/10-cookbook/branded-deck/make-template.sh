#!/usr/bin/env bash
# Regenerate brand-template.pptx. Run from the repository root with `presentlib` on PATH.
set -euo pipefail

dir=examples/guide/10-cookbook/branded-deck
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

presentlib build "$dir/template-source.html" --strict -o "$work/base.pptx"
python3 "$dir/make-template.py" "$work/base.pptx" "$dir/brand-template.pptx"
