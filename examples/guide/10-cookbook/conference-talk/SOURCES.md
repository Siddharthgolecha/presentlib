# Sources

The talk is about this repository. Every figure comes from presentlib's own source tree, git history, changelog, example decks and GitHub Actions runs, read on 1 January 2027 from the `release/v0.12.0` branch, before the v0.12.0 tag. The deck reads only the files in this folder and needs no network access.

## Data

| Source | What was read | Licence | Used for |
|---|---|---|---|
| This repository, [Siddharthgolecha/presentlib](https://github.com/Siddharthgolecha/presentlib): `cargo metadata --no-deps --format-version 1` and the `.rs` files under `crates/*/src` and `crates/*/tests` | The 22 workspace crates and their normal, optional and dev-dependencies; non-blank lines per crate; `#[test]` and `#[tokio::test]` attributes; test and snapshot files. The counts are of commit `c5d32223` on the `release/v0.12.0` branch, and `data/crates.json` records how many files under `crates/` differ from that commit (none) | Apache-2.0 (the repository's `LICENSE`) | The cover, the pipeline table, the crate-layer drawing, the code-walk crate lines and the tests chart |
| `docs/rust-architecture.md` | The crate table and the layer table | Apache-2.0 | The stages and the eight layers that `talk.js` checks every dependency against. The table does not yet list `presentlib-sdk`, `presentlib-node` or `presentlib-script-worker`; `talk.js` places them by their dependencies |
| `CHANGELOG.md`, `git for-each-ref refs/tags`, `git rev-list` and `git log` | Each release's date and its top-level bullets per section (SDK preview, Added, Changed, Fixed, Security, Breaking Changes); commits between tags; commits per day. v0.12.0 is dated 1 January 2027 and has no tag yet, so the talk shows it as "next", with the commits since v0.11.0 | Apache-2.0 | The releases chart, the commits strip and the roadmap |
| The example decks in `examples/`, built with `target/release/presentlib` (it reports itself as presentlib 0.12.0) on an Apple M1 Pro, 10 cores, 32 GB, macOS 27.2.1 | One warm-up build and 5 timed builds of 12 decks; every `p:sp`, `p:cxnSp`, `p:graphicFrame` and `p:pic` in the slide XML of the last build; `presentlib verify --native --json` on each deck | Apache-2.0 (decks); this run sampled a one-minute load of 8.73–12.49 during collection. The build times are observations under that load | The native-objects chart, the build-time chart and the round-trip table |
| [GitHub Actions runs of ci.yml](https://github.com/Siddharthgolecha/presentlib/actions/workflows/ci.yml), through the GitHub CLI (`gh run list --json`, `gh run view --json jobs`) | The conclusion, branch, trigger and times of all 94 runs, and the step times of the latest successful run on `main` (31 December 2026). The slide counts the steps of its `Rust workspace and CLI` job; the Windows smoke-test job runs beside it | Facts about the project's own builds, published by GitHub for a public repository; the derived file shares the repository's licence | The CI step bar and the strip of runs |
| `snippet/card.html`, built with `presentlib build --strict` and `presentlib inspect --layout` | The slide XML the CLI writes for the snippet, and the layout boxes | Apache-2.0 | The XML excerpt and the facts on the four code-walk slides |

## Assets

| File | Source | Licence |
|---|---|---|
| `fonts/Inter-Regular.ttf`, `fonts/Inter-Bold.ttf`, `fonts/InterDisplay-Bold.ttf` | [Inter](https://github.com/rsms/inter) 4.001, the subset copied from `examples/guide/10-cookbook/annual-review/fonts/` | SIL Open Font License 1.1, `fonts/OFL-Inter.txt` |
| `fonts/LiberationMono-Regular.ttf`, `fonts/LiberationMono-Bold.ttf` | [Liberation Mono](https://github.com/liberationfonts/liberation-fonts) 2.1.5, copied unmodified from `crates/presentlib-fonts/fonts/` | SIL Open Font License 1.1 with the Reserved Font Name "Liberation", `fonts/LICENSE-Liberation.txt` |
| `wordmark.svg` | A copy of `assets/branding/wordmark-light.svg`. Its lettering is outlined from Arimo Bold (SIL Open Font License 1.1), as `BRANDING.md` states | Apache-2.0 |
| `media/rebuild-demo.mp4`, `media/rebuild-demo-poster.png` | Made by `tools/make_demo_video.py` with presentlib 0.12.0 from presentlib previews (no screen recording): 11.4 s, 960 × 540, H.264, no audio track. The demo slide quotes the four latest tagged releases | Apache-2.0 |

## What is derived

[`tools/fetch_repo_data.py`](tools/fetch_repo_data.py) (Python standard library; it calls `cargo metadata`, `git`, `gh` and `target/release/presentlib`, all read-only) writes:

- `data/crates.json`: each crate's dependencies, source and test files, lines and tests, with the commit and the number of changed files;
- `data/examples.json`: the machine, the wall-clock and CLI-reported time of every timed build, the one-minute host load sampled once per second during collection, the object census of each deck, and its `verify --native` signatures, transitions and animated slides;
- `data/releases.json`: each release's date, entries per changelog section and commits, and commits per day;
- `data/ci.json`: every run of `ci.yml` and the steps of the latest successful run on `main`;
- `data/drawingml.json`: `snippet/card.html`, the excerpt of its slide XML, the values the walk-through quotes and the layout boxes.

After writing, it checks that the two `<codeblock>` elements of the walk-through in `deck.html` are exact copies of `snippet/card.html` and of the excerpt, and exits with status 1 if either has drifted.

[`tools/make_demo_video.py`](tools/make_demo_video.py) builds five versions of one slide with `presentlib build --png`, builds a frames deck that shows each version's source, preview and terminal output, and joins the frames with ffmpeg (2.2 s per frame, 0.4 s cross-fades, 25 fps, `libx264 -crf 28`, `-an`). It writes the video, its poster and `data/demo.json`, which holds each rebuild's time as the CLI reported it and its object count.

[`talk.js`](talk.js) computes every figure on the slides from these files and stops the build when they do not reconcile:

- every crate is in exactly one stage and one layer, and the stage lines and tests add up to the workspace;
- every normal dependency points to a lower layer, except the one listed sideways edge (`presentlib-charts -> presentlib-fonts`), which must still exist;
- every deck has the stated number of timed runs, each wall-clock time covers the CLI's own timer, and every deck built and decompiled;
- the object census adds up per deck, and kept counts stay within their totals;
- the snippet's position, size, padding, radius, colours and font size match the EMU, preset adjustment, `srgbClr` and `sz` values in the excerpt;
- the demo video has no audio track and is under 1 MB;
- the workspace job's CI steps fit inside their run, `main` has been green since its last failure, commits per day add up to the total, and every changelog section is a known kind;
- the changelog has a release in preparation, most of its entries are new features, as the Releases title says, and the Next slide has words for the last release and the next one.

## Rerun the fetch

From anywhere in the repository, with a release build of the CLI and, for the CI data, the GitHub CLI signed in to github.com (any account can read a public repository). If `gh` defaults to another host, set `GH_HOST=github.com`:

```sh
python3 examples/guide/10-cookbook/conference-talk/tools/fetch_repo_data.py
python3 examples/guide/10-cookbook/conference-talk/tools/make_demo_video.py
```

`--skip-ci` keeps `data/ci.json` and makes no network request. `--runs N` changes the number of timed builds per deck (5 by default). `--only crates` (or `examples`, `releases`, `ci`, `drawingml`; repeatable) rewrites one file. Timings depend on the machine and on what else it is running, so the build-time slide will change. The numbers in the headlines come from the data but their wording does not, so read the headlines again after a rerun. `make_demo_video.py` needs ffmpeg on `PATH`.
