"""Command-line interface for presentlib."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from .render import lint_deck, pptx_to_images, render_deck
from .spec import Deck


def _cmd_build(args: argparse.Namespace) -> int:
    src = Path(args.spec)
    deck = Deck.load(src)
    out = Path(args.output) if args.output else src.with_suffix(".pptx")
    warnings = render_deck(deck, out, base_dir=src.parent, strict=args.strict, css_files=args.css or None)
    for w in warnings:
        print(f"warning: {w}", file=sys.stderr)
    print(f"wrote {out}")
    if args.png:
        pngs = pptx_to_images(out, out_dir=out.parent, dpi=args.dpi)
        for p in pngs:
            print(f"wrote {p}")
    return 0


def _cmd_lint(args: argparse.Namespace) -> int:
    src = Path(args.spec)
    deck = Deck.load(src)
    warnings = lint_deck(deck, base_dir=src.parent, css_files=args.css or None)
    for w in warnings:
        print(f"warning: {w}", file=sys.stderr)
    if not warnings:
        print("ok: no layout warnings")
    return 1 if (warnings and args.strict) else 0


def _cmd_preview(args: argparse.Namespace) -> int:
    src = Path(args.pptx)
    out_dir = Path(args.output) if args.output else src.parent
    pngs = pptx_to_images(src, out_dir=out_dir, dpi=args.dpi)
    for p in pngs:
        print(f"wrote {p}")
    return 0


def _cmd_schema(args: argparse.Namespace) -> int:
    schema = json.dumps(Deck.model_json_schema(), indent=2)
    if args.output:
        Path(args.output).write_text(schema + "\n", encoding="utf-8")
    else:
        print(schema)
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(prog="presentlib", description="Build native .pptx slides from declarative specs.")
    sub = p.add_subparsers(dest="command", required=True)

    b = sub.add_parser("build", help="Render a YAML/JSON spec to .pptx")
    b.add_argument("spec", help="Path to .yaml/.yml/.json slide spec")
    b.add_argument("-o", "--output", help="Output .pptx path (default: <spec>.pptx)")
    b.add_argument("--css", action="append", help="Path to a .pcss stylesheet file (repeatable)")
    b.add_argument("--png", action="store_true", help="Also render PNG previews (requires LibreOffice)")
    b.add_argument("--dpi", type=int, default=150, help="DPI for --png previews (default: 150)")
    b.add_argument("--strict", action="store_true", help="Fail if any layout overflow/bounds warning is emitted")
    b.set_defaults(func=_cmd_build)

    l = sub.add_parser("lint", help="Check a spec for text overflow or out-of-bounds elements")
    l.add_argument("spec", help="Path to .yaml/.yml/.json slide spec")
    l.add_argument("--css", action="append", help="Path to a .pcss stylesheet file (repeatable)")
    l.add_argument("--strict", action="store_true", help="Exit non-zero if warnings are found")
    l.set_defaults(func=_cmd_lint)

    pv = sub.add_parser("preview", help="Convert an existing .pptx to PNGs (requires LibreOffice)")
    pv.add_argument("pptx", help="Path to .pptx file")
    pv.add_argument("-o", "--output", help="Output directory (default: same directory as pptx)")
    pv.add_argument("--dpi", type=int, default=150, help="Preview DPI (default: 150)")
    pv.set_defaults(func=_cmd_preview)

    s = sub.add_parser("schema", help="Print the JSON Schema for Deck specs")
    s.add_argument("-o", "--output", help="Write schema to file instead of stdout")
    s.set_defaults(func=_cmd_schema)

    return p


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    return args.func(args)


if __name__ == "__main__":
    raise SystemExit(main())
