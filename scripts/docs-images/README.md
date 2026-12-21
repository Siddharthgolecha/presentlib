# Documentation images

`scripts/render-docs-images.sh` renders slide previews for the docs from the manifests in this directory and writes them to `docs/images/`. The PNGs are committed, so the docs build does not need the Rust toolchain.

## Manifests

Each worker or chapter group owns one `*.tsv` file here (`guide-1-5.tsv`, `guide-6-10.tsv`, `reference.tsv`). The script reads every `scripts/docs-images/*.tsv`.

Columns are tab separated. Blank lines and lines starting with `#` are ignored.

| # | Column | Meaning |
|---|--------|---------|
| 1 | `deck` | Repo-relative path of the `.html` deck, for example `examples/guide/02-layout-and-styling/deck.html` |
| 2 | `slide` | 1-based slide number |
| 3 | `output` | Path relative to `docs/images/`, ending in `.png`, for example `guide/01-getting-started/first-deck.png` |
| 4 | `alt` | Alt text for the Markdown image (kept for reviewers; the script does not write it anywhere) |
| 5 | `flag` (optional) | `boxes` renders the slide with dashed layout bounding boxes (`--show-boxes`). `roundtrip` builds the deck, decompiles the PPTX and renders the rebuilt deck, to show what decompile gives back. `template=PATH` builds the deck against a template (`--template PATH`, relative to the repository root); generate the template first, for example with `examples/guide/10-cookbook/branded-deck/make-template.sh`. `diagram-config=PATH` passes a diagram provider configuration (`--diagram-config PATH`); the providers it names must be installed. `css=PATH` adds a stylesheet (`--css PATH`), for example to show one state of an animated slide in a still |

Each output may be listed only once across all manifests.

## Usage

```sh
scripts/render-docs-images.sh           # render all manifest entries
scripts/render-docs-images.sh --check   # verify every manifest output exists
```

Environment variables:

- `PRESENTLIB`: path to the binary. Defaults to `target/debug/presentlib`, then `target/release/presentlib`, then `presentlib` on `PATH`. The script does not run `cargo`; build the CLI first.
- `SCALE`: value for `--png-scale` (default `1`, 96 DPI, so a 960x540 slide gives a 960 px wide PNG).
- `BUDGET_MB`: total size above which the summary prints a warning (default `6`).

The script builds each distinct deck once with `build --strict`, and stops with the build output if a deck fails. It copies `slide-N.png` to `docs/images/<output>`, and runs `oxipng` or `pngquant` if one is installed (otherwise it skips this).

## When to regenerate

After a change to the renderer, to an example deck that appears in the manifests, or to a manifest entry. Commit the changed PNGs together with the change.

Previews come from the Rust SVG/PNG renderer. They approximate PowerPoint and are not screenshots of it, so captions should say "preview".
