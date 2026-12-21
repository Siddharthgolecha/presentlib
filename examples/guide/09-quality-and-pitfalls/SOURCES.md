# Data sources for the chapter 9 examples

Every figure in these examples comes from the public data below, retrieved on 19 December 2026.
[`make-data.py`](make-data.py) regenerates the derived file with the Python standard library and
checks every figure the decks type in. The decks never download anything.

## Global temperature

- **Dataset:** "Temperature change relative to the pre-industrial period",
  [Our World in Data](https://ourworldindata.org/grapher/temperature-anomaly), World series.
- **Publisher:** Met Office Hadley Centre, [HadCRUT5](https://www.metoffice.gov.uk/hadobs/hadcrut5/) (2026),
  processed by Our World in Data, which expresses each year as the difference from the 1861 to 1890
  average.
- **URL:** `https://ourworldindata.org/grapher/temperature-anomaly.csv?v=1&csvType=full&useColumnShortNames=true`
- **Licence:** HadCRUT5 is released under the
  [Open Government Licence v3.0](https://www.metoffice.gov.uk/hadobs/hadcrut5/terms_and_conditions.html).
  Our World in Data's processing is [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- **Derived:** [`temperature.csv`](temperature.csv) holds the World value for every year from 1850 to
  2025, in °C rounded to 0.001. The 2026 value covers part of the year and is left out. The decks show
  decade averages (calendar decades, and 2020 to 2025 as six years), single years and rankings, rounded
  to 0.01 °C. `make-data.py` recomputes each one and checks the claims made in words: the 11 warmest
  years are 2015 to 2025, each decade from the 1970s was warmer than the one before, 2010 was the first
  year above 1 °C, 2023 the first above 1.4 °C, and 2024 the only year above 1.5 °C.

## Earth photograph

- **File:** [`assets/earth-apollo-17.png`](assets/earth-apollo-17.png), The Blue Marble, taken from
  Apollo 17 on 7 December 1972, NASA/JSC, AS17-148-22727, cut out. Copied from the
  [Escape Velocity assets](../10-cookbook/escape-velocity/assets/CREDITS.md).
- **Licence:** NASA material is generally not subject to copyright in the United States. Credit NASA,
  and do not imply endorsement. See [NASA images and media guidelines](https://www.nasa.gov/nasa-brand-center/images-and-media/).
