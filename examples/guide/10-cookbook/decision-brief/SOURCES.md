# Sources

The brief is about this repository's own continuous integration. Every figure comes from the GitHub Actions history of [Siddharthgolecha/presentlib](https://github.com/Siddharthgolecha/presentlib/actions), retrieved on 19 December 2026. The deck reads only the files in this folder and needs no network access.

## Data

| Source | What was read | Licence | Used for |
|---|---|---|---|
| [GitHub Actions runs of Siddharthgolecha/presentlib](https://github.com/Siddharthgolecha/presentlib/actions), through the GitHub CLI (`gh run list`, `gh run view --json jobs`, `gh run view --job <id> --log`) | Every run of the CI, Playground and Docs workflows created before 19 December 2026 (48, 18 and 50 runs, 8 to 17 December 2026): job and step start and end times, conclusions, the Playwright list-reporter lines of each browser-test job, and the log of each failed CI job | Facts about the project's own builds, published by GitHub for a public repository. The derived file is part of this repository and shares its licence (Apache-2.0, see the repository's `LICENSE`) | The wait for a crates change, the trace of each push to main, the per-browser test time, the outcome of every CI run, the failing lint and toolchain, and the projection |
| [About billing for GitHub Actions](https://docs.github.com/en/billing/concepts/product-billing/github-actions), GitHub Docs | The statement that standard GitHub-hosted runners in public repositories are free | GitHub Docs content is licensed under [CC BY 4.0](https://github.com/github/docs/blob/main/LICENSE) | The cost line on the decision slide: the pilot costs runner time, not money |

Workflow names, job names and the meaning of each job come from the repository's own `.github/workflows/ci.yml`, `playground.yml` and `docs.yml`.

## What is derived

[`tools/fetch-ci.py`](tools/fetch-ci.py) (Python standard library and the GitHub CLI) writes [`data/ci-history.json`](data/ci-history.json). It only reads: it never re-runs, cancels or comments on a run. For each run it keeps:

- the trigger, branch, short commit SHA, conclusion, the end of its last job and the sum of its job durations, all in whole seconds from the run's start;
- for CI runs, each job's time per group of steps (setup, rustfmt, Clippy, tests, builds, clean-up), the first failed step, a short reason taken from its log (the Clippy lint, the number of files rustfmt would change, or the failing test) and the `rustc` version the job installed;
- for Playground runs, each job's stage and build variant, the wasm-bindgen install time (non-zero after a cache miss), the browser and system-package install times, the start and end of the `npx playwright test` step, and per browser the passed, flaky, failed and skipped tests and their summed durations from Playwright's list reporter;
- for Docs runs, the run totals only.

[`brief.js`](brief.js) computes every figure on the slides from that file and [`decision.json`](decision.json), and stops the build if they do not reconcile:

- each run must end with its last job, and its runner time must equal the sum of its jobs;
- Playground stages must start only after the stage they need has finished (web after wasm, browser tests after web, publish after the browser tests);
- each browser-test step must sit inside its job, its per-browser outcomes must add up to the number of tests Playwright announced and match Playwright's own summary, and a passing run may have no failed test;
- each CI run must have a failed step exactly when it failed, so the outcomes add up to the number of runs;
- every cause in `decision.json` needs a fix, and a placeholder such as `[TBD: …]` stops a build with `"draft": false`.

## How the figures are computed

- **The wait.** A Playground run's duration runs from its start to the end of its last job. The headline compares the median passing run on the last day with data (17 December) with the median passing run before it. Failed runs are left out because they stop early.
- **The trace.** The browser-test job that ends last sets the pace. A run is split into the time to the end of the WebAssembly stage, then of the web stage, then that job's setup up to its test step, the test step itself and everything after it. The test step is divided between Chromium, Firefox and WebKit in proportion to their summed test durations. The phases add up to the run's duration exactly.
- **The projection.** With one job per variant and browser, each of the six shards keeps its variant's observed setup and clean-up and runs its browser's share of the observed test step. The slowest shard sets the pace; the build stages and the publish tail are unchanged. The extra runner time is the setup and clean-up of the four added jobs. This is a projection, not a measurement, and the pilot's pass marks test it.
- **Failures a laptop could stop.** Runs whose first failed step was rustfmt or Clippy.

## Rerun the fetch

From this folder, with the GitHub CLI signed in to github.com (any account can read a public repository):

```sh
python3 tools/fetch-ci.py --raw ~/Library/Caches/ci-history --until 2026-12-19
```

`--raw` keeps every download, so `--offline` rebuilds the JSON from it without the network. `--until` fixes the window: runs created on or after that date are left out. Drop it, or move it forward, to bring in newer runs. GitHub keeps job logs for a limited time (90 days by default), so the per-browser results of older runs can only be rebuilt from a kept `--raw` folder.
