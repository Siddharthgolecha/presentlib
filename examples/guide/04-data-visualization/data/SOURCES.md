# Data sources

The chapter 4 example decks read only the files in this folder, so building them works offline. [`fetch_data.py`](fetch_data.py) regenerates every file from the publishers' downloads:

```bash
python3 -I fetch_data.py
```

The script uses only the Python standard library and parses each download in memory. All files were retrieved on 19 December 2026. The decks compute every figure on their slides from these files, and their scripts stop the build if the files do not reconcile.

| File | Used by | Publisher | Licence |
|---|---|---|---|
| `electricity.csv` | `charts-tables.html` | Ember | CC BY 4.0 |
| `acs-income.csv` | `charts-tables.html` | US Census Bureau | Public domain (US Government work) |
| `co2-mauna-loa.csv` | `charts-tables.html` | NOAA Global Monitoring Laboratory | Public domain |
| `ae-scotland.csv` | `operations-review.html`, `smartart.html` | Public Health Scotland | Open Government Licence v3.0 |
| `ae-boards.csv` | `operations-review.html` | Public Health Scotland | Open Government Licence v3.0 |

## Ember: Yearly Electricity Data

- **Dataset:** Yearly Electricity Data, global release, generation by source. Download: <https://files.ember-energy.org/public-downloads/generation/outputs/release_generation_yearly_global.csv>. Dataset page: <https://ember-energy.org/data/yearly-electricity-data/>.
- **Licence:** Creative Commons Attribution 4.0 ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). Ember states that its content "is released under a Creative Commons Attribution Licence (CC-BY-4.0)" on <https://ember-energy.org/creative-commons/>.
- **Attribution:** Ember, Yearly Electricity Data.
- **Derived (`electricity.csv`):** one row per area and year for 13 areas (World, EU, China, United States, India, Russia, Japan, Brazil, Canada, South Korea, France, Germany, United Kingdom) from 2000 to 2025. Columns are generation in TWh for coal, gas, other fossil, nuclear, hydro, wind, solar, bioenergy and other renewables, then total generation, demand (TWh) and power-sector emissions (Mt CO₂e). Values are copied unchanged. Ember reports no "Other renewables" row for some countries; those cells are 0, and `charts-tables.js` checks that the sources still add up to total generation.

## US Census Bureau: American Community Survey

- **Dataset:** 2025 American Community Survey 1-year estimates, table-based summary file. Table B19013, median household income in the past 12 months (in 2025 inflation-adjusted dollars): <https://www2.census.gov/programs-surveys/acs/summary_file/2025/table-based-SF/data/1YRData/acsdt1y2025-b19013.dat>. Table B01003, total population: <https://www2.census.gov/programs-surveys/acs/summary_file/2025/table-based-SF/data/1YRData/acsdt1y2025-b01003.dat>.
- **Licence:** a work of the US Government, not subject to copyright in the United States (17 U.S.C. § 105). The Census Bureau states: "Our data tables, visualizations, reports and other products are freely available for public use. You do not need permission to use American Community Survey data." (<https://www.census.gov/help/topics/faq.how-do-i-cite-or-source-acs-data.html>).
- **Attribution:** US Census Bureau, 2025 American Community Survey 1-year estimates.
- **Derived (`acs-income.csv`):** the 50 states, the District of Columbia and the five counties of New York City, named by borough. Each row holds the median household income estimate, its published 90% margin of error and the total population estimate, unchanged.

## NOAA Global Monitoring Laboratory: Mauna Loa CO₂

- **Dataset:** Trends in Atmospheric Carbon Dioxide, Mauna Loa annual mean: <https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_annmean_mlo.csv>. Overview: <https://gml.noaa.gov/ccgg/trends/>.
- **Licence:** public domain. NOAA GML: "The information on government servers are in the public domain, unless specifically annotated otherwise" (<https://gml.noaa.gov/about/disclaimer.html>).
- **Attribution:** Dr. Xin Lan, NOAA/GML (gml.noaa.gov/ccgg/trends/).
- **Derived (`co2-mauna-loa.csv`):** the annual mean in ppm and its uncertainty for 1975 to 2025, unchanged. The years 1959 to 1974 are left out because the file notes that measurements from March 1958 to April 1974 were obtained by C. David Keeling of the Scripps Institution of Oceanography.

## Public Health Scotland: Monthly A&E Activity and Waiting Times

- **Dataset:** Monthly A&E Activity and Waiting Times, resource "Monthly Accident and Emergency Activity", data to October 2026: <https://www.opendata.nhs.scot/dataset/monthly-accident-and-emergency-activity-and-waiting-times>. Board names come from the Geography Codes and Labels dataset, resource "Health Board 2014 - Health Board 2019": <https://www.opendata.nhs.scot/dataset/geography-codes-and-labels>. `fetch_data.py` finds the current download links through the portal's API.
- **Licence:** [Open Government Licence v3.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/3/), as stated on both dataset pages.
- **Attribution:** Contains public sector information licensed under the Open Government Licence v3.0. Source: Public Health Scotland.
- **Standard:** Public Health Scotland's publication page states: "Since 2007, the national standard for A&E is that 95 percent of patients to wait no longer than 4 hours from arrival to admission, discharge or transfer for A&E treatment. This standard is seen as a milestone towards returning to the 98% standard." (release for the month ending 31 March 2023, <https://publichealthscotland.scot/publications/ae-activity-and-waiting-times/ae-activity-and-waiting-times-month-ending-31-march-2023/>).
- **Derived:** rows with the attendance category "All". Department type 1 becomes `ED` (emergency department) and type 3 becomes `MIU` (minor injuries unit or other). Counts are summed:
  - `ae-scotland.csv`: by month and department type for Scotland, from July 2007 to October 2026.
  - `ae-boards.csv`: by month, NHS board and department type, for the latest 13 months (October 2025 to October 2026).

  Each row holds attendances and the numbers seen within and beyond four hours. The 8- and 12-hour counts come from episode records. They are given for emergency departments only, and are blank before April 2012, when some departments still sent aggregate returns.
