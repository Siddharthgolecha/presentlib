# Data and image sources

`deck.html` shows access to electricity and the internet for the World and the seven World Bank regions. `access.js` computes every figure on the slides from `data/access.csv`, so the build stays offline.

## Data

| Column in `data/access.csv` | Indicator | Publisher | Licence | Retrieved |
|---|---|---|---|---|
| `electricity` | Access to electricity (% of population), [EG.ELC.ACCS.ZS](https://data.worldbank.org/indicator/EG.ELC.ACCS.ZS) | World Bank, SDG 7.1.1 Electrification Dataset, in the [World Development Indicators](https://datacatalog.worldbank.org/search/dataset/0037712/World-Development-Indicators); via [Our World in Data](https://ourworldindata.org/grapher/share-of-the-population-with-access-to-electricity) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | 19 December 2026 |
| `electricity_urban`, `electricity_rural` | Access to electricity, urban (% of urban population) and rural (% of rural population) | World Bank, SDG 7.1.1 Electrification Dataset, in the World Development Indicators; via [Our World in Data](https://ourworldindata.org/grapher/access-to-electricity-urban-vs-rural) | CC BY 4.0 | 19 December 2026 |
| `without_electricity` | Number of people without access to electricity | Our World in Data, from the World Bank share without access multiplied by the World Bank population (UN Population Division, national statistical offices and Eurostat, in the World Development Indicators); via [Our World in Data](https://ourworldindata.org/grapher/number-of-people-with-and-without-electricity-access) | CC BY 4.0 | 19 December 2026 |
| `internet` | Individuals using the Internet (% of population), [IT.NET.USER.ZS](https://data.worldbank.org/indicator/IT.NET.USER.ZS) | International Telecommunication Union (ITU), World Telecommunication/ICT Indicators Database, in the World Development Indicators; via [Our World in Data](https://ourworldindata.org/grapher/share-of-individuals-using-the-internet) | CC BY 4.0 | 19 December 2026 |

Our World in Data last updated these series on 27 July 2026, from World Development Indicators published on 15 July 2026. The licence is the one the World Bank gives for the World Development Indicators.

What `fetch_data.py` keeps:

- The rows for `World` and the seven World Bank regions, as Our World in Data names them (`East Asia and Pacific (WB)` and so on). The Middle East and North Africa region includes Afghanistan and Pakistan, which the slides mark with an asterisk.
- The years 2000 onwards. Shares keep two decimals and people are whole numbers.
- Blank cells where the source has no value. Sub-Saharan Africa has no rural estimate for 2002, and the trend chart on slide 8 leaves that year empty.

Regenerate the file from the repository root with `python3 examples/guide/02-layout-and-styling/fetch_data.py`. `access.js` stops the build with a message if the latest year differs between the electricity columns, if a share falls outside 0 to 100, if a total share does not lie between its urban and rural shares, or if the regions' people without electricity do not add up to the World figure within 0.5%.

## Images

Both photographs are public-domain NASA images. NASA does not endorse this deck. The files are copies of the ones in [`10-cookbook/escape-velocity/assets`](../10-cookbook/escape-velocity/assets/CREDITS.md), which were resized and compressed there.

| File | Image | Credit | NASA ID |
|---|---|---|---|
| `assets/earth-blue-marble.png` | The Blue Marble, Apollo 17, 1972 (cut out) | NASA/JSC | AS17-148-22727 |
| `assets/iss-sunrise-limb.jpg` | Sunrise over Earth's limb from the International Space Station, 2011 | NASA/JSC | ISS028-E-007274 |
