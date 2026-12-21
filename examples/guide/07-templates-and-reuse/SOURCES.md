# Sources

The decks in this folder show real figures from the UK Government Major Projects Portfolio (GMPP) at 31 March 2026. They are independent examples, not official publications, and do not imply endorsement by NISTA or any department.

Contains public sector information licensed under the [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/).

All sources were retrieved on 19 December 2026. The builds read only the files in this folder and need no network access.

## Datasets

| Dataset | Publisher | Used for |
|---|---|---|
| [NISTA Major Projects Annual Report 2025-26 data](https://www.gov.uk/government/publications/nista-major-projects-annual-report-2025-26), CSV file `NISTA_Major_Projects_Annual_Report_2025-2026_Data.csv` ([direct link](https://assets.publishing.service.gov.uk/media/6a4fb28da6586e258d371bfd/NISTA_Major_Projects_Annual_Report_2025-2026_Data.csv)), published 13 July 2026 | National Infrastructure and Service Transformation Authority (NISTA), on GOV.UK | One row per project: name, department, category, delivery confidence assessment, whole-life cost, start and end dates |
| [NISTA Major Projects Annual Report 2025-26](https://www.gov.uk/government/publications/nista-major-projects-annual-report-2025-26/nista-major-projects-annual-report-2025-26), HTML report | NISTA, on GOV.UK | Headline figures (sections 5, 6 and 8) and who gives each rating (section 9) |
| [NISTA Annual Report 2024-25](https://www.gov.uk/government/publications/nista-annual-report-2024-2025/nista-annual-report-2024-25), HTML report | NISTA, on GOV.UK | Rating definitions (Annex A) and department names (Annex B) |

Each page states: "This publication is licensed under the terms of the Open Government Licence v3.0 except where otherwise stated." No exception applies to the material used here. NISTA was formed on 1 April 2025 from the Infrastructure and Projects Authority (IPA) and the National Infrastructure Commission. The data file still names its independent rating column "IPA Delivery Confidence Assessment".

The downloaded CSV had SHA-256 `434e3667308157be0539f4ce85f208e7b69af373a2638df457f40c1197d8524e`.

## What is derived

- [`data/gmpp-2026.csv`](data/gmpp-2026.csv): written by [`tools/derive-gmpp.py`](tools/derive-gmpp.py) (Python standard library only) from the CSV above. Run `python3 -I tools/derive-gmpp.py SOURCE.csv data/gmpp-2026.csv` from this folder. It keeps one row per project and:
  - takes the rating from NISTA's column when it holds Red, Amber or Green, otherwise from the senior responsible owner's (SRO) column, and records which (`assessed_by`). Every project has at most one of the two.
  - writes `Exempt` when neither column holds a rating. That covers 16 projects exempt from publication and one that reports that it is still at the planning stage, which the report also counts among its 17 exempt projects.
  - keeps whole-life cost in £ million at 2024-25 prices, without thousands separators, and leaves it empty when the file gives an exemption or another reason instead of a number.
  - writes start and end dates as ISO dates. For an end date given as a Low, Mid and High range it keeps the Mid date, otherwise High, otherwise Low.
  - sets project names published in capitals in title case, keeping acronyms and words in brackets as published. The `id` column is the published Major Projects ID, so each row can be found in the source.
- [`data/report-2026.json`](data/report-2026.json): transcribed by hand. The project, department and rating counts, the £924.2bn whole-life cost and the four category totals come from the 2025-26 report. The department names come from Annex B of the 2024-25 report.
- [`portfolio.js`](portfolio.js) computes every figure on the slides from these two files. It stops the build if the project rows do not reconcile with the report: 189 projects, 20 departments, 29 green, 109 amber, 34 red and 17 exempt, the project count of each category, and published costs that stay within each category's reported total.
- The definitions slide in [`template-source.html`](template-source.html) shortens the Annex A definitions of Green, Amber, Red and Exempt, and summarises sections 8 and 9 of the 2025-26 report.

## What the figures mean

- Whole-life cost is published for 132 of the 189 projects, £437.7bn in total. The report's £924.2bn includes the cost of projects whose figures are exempt from publication.
- A rating is NISTA's for projects it has actively supported, or reviewed independently, in the six months before the data was submitted. For the other projects it is the SRO's own. The two groups are not a like-for-like comparison.
