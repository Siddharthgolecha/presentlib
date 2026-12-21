# Sources

The explorer shows four public climate records. It is an independent example built with presentlib, not an official NOAA, NASA or NSIDC product, and it does not imply endorsement by any of them.

All sources were retrieved on 19 December 2026. The deck reads only the files in `data/` and needs no network access.

## Datasets

| Record | Source file | Publisher | Licence | Used for |
|---|---|---|---|---|
| Carbon dioxide | [`co2_mm_mlo.csv`](https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_mm_mlo.csv) and [`co2_annmean_mlo.csv`](https://gml.noaa.gov/webdata/ccgg/trends/co2/co2_annmean_mlo.csv), from [Trends in Atmospheric Carbon Dioxide](https://gml.noaa.gov/ccgg/trends/data.html) | NOAA Global Monitoring Laboratory (GML), with Scripps Institution of Oceanography data for March 1958 to April 1974 | NOAA data: public domain. GML states that its data are not subject to copyright in the United States and waives any rights worldwide under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/) ([dataset page](https://gml.noaa.gov/data/dataset.php?item=mlo-co2-observatory-monthly)). Scripps data: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), credit to the Scripps Institution of Oceanography at UC San Diego ([Scripps CO2 Program](https://scrippsco2.ucsd.edu/data/atmospheric-co2-data/primary-mauna-loa-co2-record)) | Annual means 1959 to 2025, the latest monthly mean, the seasonal swing and the rise per year in each decade |
| Global temperature | [`GLB.Ts+dSST.csv`](https://data.giss.nasa.gov/gistemp/tabledata_v4/GLB.Ts+dSST.csv), from [GISTEMP v4](https://data.giss.nasa.gov/gistemp/) | NASA Goddard Institute for Space Studies (GISS) | No licence is stated. As a work of NASA, a US federal agency, it is not subject to copyright in the United States ([17 U.S.C. §105](https://www.usa.gov/government-works)). GISS asks for credit to "NASA's Goddard Institute for Space Studies" and for the citation below | Annual anomalies 1880 to 2025 against 1951 to 1980, the warmest years, decade averages and the months of 2026 published so far |
| Sea level | [`slr_sla_gbl_free_ref_90.csv`](https://www.star.nesdis.noaa.gov/socd/lsa/SeaLevelRise/slr/slr_sla_gbl_free_ref_90.csv), from [Global mean sea level](https://www.star.nesdis.noaa.gov/socd/lsa/SeaLevelRise/LSA_SLR_timeseries.php) | NOAA NESDIS Laboratory for Satellite Altimetry (LSA) | A work of NOAA, a US federal agency, so not subject to copyright in the United States. The file's data use policy asks that presentations include: "Altimetry data are provided by NOAA Laboratory for Satellite Altimetry." The sea level slide carries that sentence | Annual means 1993 to 2024, the rise since 1993 and the rate in each decade |
| Arctic sea ice | [`N_03_extent_v4.0.csv`](https://noaadata.apps.nsidc.org/NOAA/G02135/north/monthly/data/N_03_extent_v4.0.csv) and [`N_09_extent_v4.0.csv`](https://noaadata.apps.nsidc.org/NOAA/G02135/north/monthly/data/N_09_extent_v4.0.csv), from the [Sea Ice Index, Version 4](https://nsidc.org/data/g02135/versions/4) | National Snow and Ice Data Center (NSIDC), with NOAA support | Listed as a US Government work in the [federal data catalog](https://catalog.data.gov/dataset/sea-ice-index-version-4). NSIDC makes citing the data set a condition of use; the sea ice slide and this file give the citation | September extent 1979 to 2026, the 1981 to 2010 average, the record low, the trend per decade and the March maximum |

The Sea Ice Index citation, as NSIDC asks for it: Fetterer, F., Knowles, K., Meier, W. N., Savoie, M., Windnagel, A. K. & Stafford, T. (2025). Sea Ice Index. (G02135, Version 4). [Data Set]. Boulder, Colorado USA. National Snow and Ice Data Center. https://doi.org/10.7265/a98x-0f50. Northern Hemisphere monthly extent, March and September, 1979 to 2026. Date accessed 12-19-2026.

The GISTEMP citation: GISTEMP Team, 2026: GISS Surface Temperature Analysis (GISTEMP), version 4. NASA Goddard Institute for Space Studies. Dataset accessed 2026-12-19 at https://data.giss.nasa.gov/gistemp/. Lenssen, N., G. A. Schmidt, M. Hendrickson, P. Jacobs, M. Menne, and R. Ruedy, 2024: A GISTEMPv4 observational uncertainty ensemble. J. Geophys. Res. Atmos., 129, e2023JD040179, doi:10.1029/2023JD040179.

The SHA-256 of each downloaded file:

| File | SHA-256 |
|---|---|
| `co2_mm_mlo.csv` | `6b9fb4b215dfc1b83c5248c37c2b6b2d87728600bbd920aaee7bc67b144a52a6` |
| `co2_annmean_mlo.csv` | `bd0b3939dcc4c523258d1d3d82efd3bde015497c26b733f2113573148706b80e` |
| `GLB.Ts+dSST.csv` | `013cf13e48b738c7a15e702c780d85bcc35bb16903e3ad98e88c74850d739b6a` |
| `slr_sla_gbl_free_ref_90.csv` | `539ecde7a3e90e2a2f07c9a5a0a52e3ff34396fa57436d44375516a677c355a7` |
| `N_03_extent_v4.0.csv` | `01c4fa25d1a4a35aee9558eeecd652564fc91582e35e7b2fcaf8c19ebf56aff7` |
| `N_09_extent_v4.0.csv` | `3968dfdbe73b8361712da9136cfeff6dbc9a6d87ab3e75daa30cc254615eab1f` |

The publishers update these files every month, so a new download gives new hashes and new figures.

## What is derived

- [`tools/fetch-data.py`](tools/fetch-data.py) (Python standard library only) writes the five files in [`data/`](data). It keeps the published values and drops everything else:
  - `co2-monthly.csv` and `co2-annual.csv`: year, month and the monthly mean, and year and the annual mean, in ppm.
  - `temperature.csv`: year, the twelve monthly anomalies and the annual (January to December) anomaly in °C. Cells the file marks `***` are left empty.
  - `sea-level.csv`: one row per 10-day value and mission (TOPEX/Poseidon, Jason-1, Jason-2, Jason-3, Sentinel-6MF), in mm. Where two missions overlap, both values are kept.
  - `sea-ice.csv`: year, March extent, September extent and September area, in million km².
- [`explorer.js`](explorer.js) computes every figure on the slides from those files, and stops the build if they do not reconcile:
  - each CO2 annual mean must equal the mean of its twelve monthly means, and each complete GISTEMP year its twelve months, within the 0.01 that rounding to two decimals allows;
  - the years of every record must run without gaps, and only the latest GISTEMP year may be incomplete;
  - the least-squares rate fitted to every 10-day sea level value must be within 0.1 mm a year of the 3.11 mm a year that the LSA file states;
  - September sea ice area must be smaller than its extent, and March extent larger than September's.
- [`tabs.json`](tabs.json) holds the wording of every tab. A `{name}` in it is replaced by a figure that `explorer.js` computes, and the build stops if a name has no figure.

## How the figures are computed

- **Carbon dioxide.** The rise per year in a decade is the change in the annual mean across it divided by its years: for the 1960s, (1969 − 1959) / 10. The 2020s run from 2020 to the latest complete year. The seasonal swing is the highest minus the lowest monthly mean of the latest complete year.
- **Temperature.** The warmest-years run is the largest number *k* for which the *k* warmest years are exactly the last *k* complete years, and the next warmest year is cooler than all of them. Decade averages are the means of the complete years in each decade, from the 1970s, the first decade above the 1951 to 1980 average. The chart labels the record year rather than the latest.
- **Sea level.** A year counts when it has at least 30 10-day values, which leaves 1993 to 2024. Its value is the mean of every value in it, from every mission, minus the 1993 mean. Rates are least-squares fits to the 10-day values in each period. The LSA series has the annual cycle removed and no glacial isostatic adjustment, which LSA estimates at +0.2 to +0.5 mm a year.
- **Arctic sea ice.** The trend is the least-squares slope of September extent over 1979 to 2026, per decade, as a share of the 1981 to 2010 average, the convention NSIDC uses. Version 4 of the index takes its input from NSIDC-0051 up to 2024 and from NSIDC-0803 from 2025.

## Rerun the fetch

From this folder, with a new, empty download folder:

```sh
python3 -I tools/fetch-data.py --download ~/Downloads/climate-sources
```

or, for files you downloaded yourself into one folder:

```sh
python3 -I tools/fetch-data.py --from ~/Downloads/climate-sources
```

Then rebuild the deck and read every slide again: the headlines are generated, but claims such as "three times as fast" are checked in `explorer.js` and stop the build when the data no longer supports them.
