# Data sources

The release decks (`deck.html`, `deck-dark.html` and `absolute-positions.html`) show presentlib's own release history. Nothing is downloaded.

| File | Source | Licence | Retrieved |
|---|---|---|---|
| `data/releases.json` | [`CHANGELOG.md`](../../../CHANGELOG.md) and the `v*` git tags of this repository | Apache-2.0, like the rest of the repository | 19 December 2026 |

What `fetch_data.py` derives:

- For each `## [x.y.z] - date` heading in `CHANGELOG.md`, the number of top-level entries (lines that start with `- `) under each of `Added`, `Changed`, `Fixed`, `Security` and `Breaking Changes`. Nested entries belong to their parent and are not counted. `[Unreleased]` is not a release and is skipped.
- The paragraph under a version heading, if there is one. The 0.2.1 heading says it shipped in v0.3.0, and `releases.js` checks that note before it counts 0.2.1 under v0.3.0.
- The time of each `vX.Y.Z` tag (the tagger date), and the release-candidate tags (`-rc`).

Regenerate the file from the repository root with `python3 examples/guide/01-getting-started/fetch_data.py`. `releases.js` computes every figure on the slides from it, and stops the build with a message if the changelog dates and tag dates disagree or the entry counts do not add up.
