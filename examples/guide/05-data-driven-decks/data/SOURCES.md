# Data sources

The deck reads two files derived from the World Bank's World Development Indicators (WDI), as
republished by Our World in Data. Both were retrieved on 19 December 2026 with
[`fetch_data.py`](fetch_data.py), which uses only the Python standard library:

```sh
python3 -I fetch_data.py
```

## Datasets

| Indicator | WDI code | Our World in Data chart | Original producer |
|---|---|---|---|
| Individuals using the Internet (% of population) | `IT.NET.USER.ZS` | [share-of-individuals-using-the-internet](https://ourworldindata.org/grapher/share-of-individuals-using-the-internet) | International Telecommunication Union, World Telecommunication/ICT Indicators Database, via World Bank |
| Access to electricity (% of population) | `EG.ELC.ACCS.ZS` | [share-of-the-population-with-access-to-electricity](https://ourworldindata.org/grapher/share-of-the-population-with-access-to-electricity) | World Bank, SDG 7.1.1 Electrification Dataset |
| GDP per capita, PPP (constant 2021 international $) | `NY.GDP.PCAP.PP.KD` | [gdp-per-capita-worldbank](https://ourworldindata.org/grapher/gdp-per-capita-worldbank) | Eurostat, OECD, IMF and World Bank |

- Publisher: World Bank, [World Development Indicators](https://datacatalog.worldbank.org/search/dataset/0037712/World-Development-Indicators) (WDI 129, published 15 July 2026), via [Our World in Data](https://ourworldindata.org) (last updated 27 July 2026).
- Downloads: `https://ourworldindata.org/grapher/<chart>.csv?v=1&csvType=full&useColumnShortNames=true` and the matching `.metadata.json`.
- Licence: [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/) (CC BY 4.0), as stated on the World Bank data catalogue page for WDI ([World Bank licences](https://datacatalog.worldbank.org/public-licenses?fragment=cc)). Our World in Data passes third-party data on under the provider's licence ([Our World in Data FAQs](https://ourworldindata.org/faqs)).
- Citation: World Bank, World Development Indicators (2026), via Our World in Data. Internet users: International Telecommunication Union.

## What is derived

The script keeps the seven World Bank regions (Our World in Data names them with a `(WB)` suffix, which
is removed) and the world, and writes:

- `internet-use.csv`: internet users as a share of the population for every year from 2005 to 2024,
  one row per region and year (8 × 20 = 160 rows), rounded to one decimal. 2005 is the first year with
  data for every region; 2024 is the latest year all three indicators share.
- `regions.json`: for each region and the world, the full name, a short name for slide titles, access
  to electricity in 2005 and 2024 (one decimal), and GDP per capita in 2005 and 2024 (whole dollars),
  plus the retrieval date and each indicator's citation.

Values are otherwise unchanged. Every other figure in the deck, such as changes, ranks, gaps to the
world average and the highlights, is computed by the deck's script at build time.
