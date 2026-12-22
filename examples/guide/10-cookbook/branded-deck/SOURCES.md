# Sources

The board pack in this folder shows real figures from the UK Government Major Projects Portfolio (GMPP) at 31 March 2026. It is an independent example, not an official publication, and does not imply endorsement by NISTA or any department.

Contains public sector information licensed under the [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/).

All sources were retrieved on 19 December 2026. The builds read only the files in this folder and need no network access.

## Datasets

The data is the same as chapter 7's ([`07-templates-and-reuse/SOURCES.md`](../../07-templates-and-reuse/SOURCES.md)):

| Dataset | Publisher | Used for |
|---|---|---|
| [NISTA Major Projects Annual Report 2025-26 data](https://www.gov.uk/government/publications/nista-major-projects-annual-report-2025-26), CSV file `NISTA_Major_Projects_Annual_Report_2025-2026_Data.csv` ([direct link](https://assets.publishing.service.gov.uk/media/6a4fb28da6586e258d371bfd/NISTA_Major_Projects_Annual_Report_2025-2026_Data.csv)), published 13 July 2026 | National Infrastructure and Service Transformation Authority (NISTA), on GOV.UK | One row per project: name, department, category, delivery confidence assessment, whole-life cost, start and end dates |
| [NISTA Major Projects Annual Report 2025-26](https://www.gov.uk/government/publications/nista-major-projects-annual-report-2025-26/nista-major-projects-annual-report-2025-26), HTML report | NISTA, on GOV.UK | Headline counts and cost totals, and who gives each rating |
| [NISTA Annual Report 2024-25](https://www.gov.uk/government/publications/nista-annual-report-2024-2025/nista-annual-report-2024-25), HTML report | NISTA, on GOV.UK | Rating definitions (Annex A) and department names (Annex B) |

Each page states: "This publication is licensed under the terms of the Open Government Licence v3.0 except where otherwise stated." No exception applies to the material used here. The downloaded CSV had SHA-256 `434e3667308157be0539f4ce85f208e7b69af373a2638df457f40c1197d8524e`.

## Files shared with chapter 7

These six files are byte-for-byte copies of chapter 7's. A deck can only read files inside its own folder (a path with `..` is refused), and the cookbook folders build on their own when copied out of the repository, so this folder keeps its own copies. [`ci.sh`](ci.sh) stops if one of them differs from chapter 7's.

| File | What it is |
|---|---|
| [`data/gmpp-2026.csv`](data/gmpp-2026.csv) | One row per project, written by `tools/derive-gmpp.py` from the published CSV |
| [`data/report-2026.json`](data/report-2026.json) | The report's headline figures and department names, transcribed by hand |
| [`tools/derive-gmpp.py`](tools/derive-gmpp.py) | Rebuilds `data/gmpp-2026.csv`: `python3 -I tools/derive-gmpp.py SOURCE.csv data/gmpp-2026.csv` from this folder |
| [`template-source.html`](template-source.html), [`portfolio.css`](portfolio.css) | The template's theme, layouts with their placeholders, and approved slide, and the rating and hairline colours. `make-template.sh` writes them as `.pptx` and `.potx` templates with `presentlib template build` |

Chapter 7's `SOURCES.md` describes how `tools/derive-gmpp.py` reads the published file: which rating it keeps, how it treats exempt projects, costs and date ranges.

## What is derived

- [`pack.js`](pack.js) computes every figure in the pack from the two data files. It stops the build if the project rows do not reconcile with the report: 189 projects, 20 departments, 29 green, 109 amber, 34 red and 17 exempt, the project count of each category, published costs within each category's reported total, and department, rating and rank-band rows that add back to the portfolio. It also checks the claims the headlines make, such as "nearly three times as long" and "a third of it".
- The sources slide shortens the Annex A definitions of the four ratings.
- [`brands/heritage.css`](brands/heritage.css) is this recipe's own second brand: a palette and two typefaces, Georgia and Trebuchet MS, that ship with Windows and macOS. No colour, font or artwork in either brand comes from a real organisation.

## What the figures mean

- Whole-life cost is published for 132 of the 189 projects, £437.7bn in all. The report's £924.2bn includes the cost of the other 57, so every share of cost in the pack is a share of the published £437.7bn.
- Planned duration runs from a project's start date to its planned end date, for the 151 projects that publish both. An end date given as a range uses its mid estimate.
- Shares are whole percentages rounded to add up to 100 by the largest remainder, so a share can differ by one point from the same value rounded on its own.
