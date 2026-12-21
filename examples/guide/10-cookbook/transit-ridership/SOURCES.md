# Data sources

The London ridership report reads only [`data/journeys.csv`](data/journeys.csv), so building it works offline. [`data/fetch_data.py`](data/fetch_data.py) regenerates that file from Transport for London's download. Run it from the repository root, then rebuild and check the deck:

```bash
python3 -I examples/guide/10-cookbook/transit-ridership/data/fetch_data.py
examples/guide/10-cookbook/transit-ridership/ci.sh
```

The script uses only the Python standard library and parses the download in memory. It prints the periods it relabelled and the day counts it recomputed. CI runs `ci.sh` on the committed file and never fetches. After a refresh, read every headline and note in `deck.html` again: the numbers update, the words do not.

The data was retrieved on 19 December 2026. It runs to period 8 of 2026/27, which ended on 14 November 2026.

| File | Used by | Publisher | Licence |
|---|---|---|---|
| `data/journeys.csv` | `deck.html` (through `ridership.js`) | Transport for London, on the London Datastore | Open Government Licence v2.0 |

## Transport for London: Public Transport Journeys by Type of Transport

- **Dataset:** Public Transport Journeys by Type of Transport, published by the Greater London Authority on the London Datastore with Transport for London as its author: <https://data.london.gov.uk/dataset/public-transport-journeys-by-type-of-transport-ep8ow>. The CSV download on 19 December 2026 was <https://data.london.gov.uk/download/ep8ow/06a805f6-77c6-481a-8b08-ddef56afffdd/tfl-journeys-type.csv>. `fetch_data.py` finds the current link through the Datastore's API, <https://data.london.gov.uk/api/dataset/ep8ow>.
- **Content:** journeys in millions for each of TfL's four-week reporting periods since April 2010, by bus, Underground, DLR, tram, Overground, London Cable Car and TfL Rail. TfL's financial year runs from 1 April to 31 March in 13 periods. The dataset notes that periods 1 and 13 vary in length, that DLR journeys come from automatic passenger counts at stations, and that Overground and tram journeys come from automatic counts on board.
- **Licence:** [Open Government Licence v2.0](https://www.nationalarchives.gov.uk/doc/open-government-licence/version/2/), as stated in the dataset's metadata. It allows copying, publishing, adapting and commercial use, with attribution. `fetch_data.py` stops if the licence in the metadata no longer names the Open Government Licence.
- **Attribution:** Contains public sector information licensed under the Open Government Licence v2.0. Source: Transport for London. The deck also carries "Powered by TfL Open Data", the statement that TfL's own [transport data service licence](https://tfl.gov.uk/corporate/terms-and-conditions/transport-data-service), also based on OGL v2.0, asks for.
- **Not official:** the deck is an independent example. It is not TfL material and is not affiliated with or endorsed by Transport for London. It uses no TfL logos, roundels or typefaces, and its mode colours are its own.
- **Used for:** every figure, chart, table row and exception in the deck.

### What `journeys.csv` contains

One row per period from period 1 of 2018/19 (April 2018) to the latest period. Period 13 of 2018/19 is kept because it is the baseline for period 13: period 13 of 2019/20 (March 2020) ran into the first lockdown.

| Column | Meaning |
|---|---|
| `year` | The first calendar year of the financial year: `2026` is 2026/27 |
| `period` | Reporting period, 1 to 13 |
| `start`, `end` | First and last day of the period, ISO dates |
| `days` | Days in the period, counted from `start` and `end` |
| `bus`, `underground`, `elizabeth`, `overground`, `dlr`, `tram`, `cable_car` | Journeys in millions, as published |

The journey values are copied unchanged. The `elizabeth` column is TfL's "TfL Rail Journeys (m)" column, which has held the Elizabeth line since TfL Rail became the Elizabeth line in May 2022. Since April 2025 every value is published to one decimal place, that is to the nearest 0.1 million; earlier cable car values have two.

### Corrections made by `fetch_data.py`

The download of 19 December 2026 has two faults. The script corrects both and reports them:

- **Financial year labels.** The 13 periods from April 2020 to March 2021 are labelled `01_19/20` to `13_19/20`, the same labels as the periods of 2019/20. The script takes the financial year from each period's start date instead, so these rows become 2020/21.
- **Day counts.** Six "Days in period" values disagree with the period's own start and end dates. The script counts days from the dates, which run without gaps from April 2010:

  | Period | Published | From the dates |
  |---|---|---|
  | 1 of 2015/16 | 26 | 32 |
  | 13 of 2015/16 | 31 | 26 |
  | 1 of 2019/20 | 28 | 27 |
  | 13 of 2019/20 | 29 | 31 |
  | 1 of 2020/21 | 28 | 32 |
  | 13 of 2020/21 | 29 | 25 |

  The 2015/16 rows are outside the range the file keeps. The others are kept, with day counts from their dates.

`ridership.js` then checks the committed file before it computes anything. Each period must start the day after the one before it ends and follow it in number, each complete financial year must cover every day from 1 April to 31 March, and every mode must have a number. It stops the build with a message if a check fails.

## Datasets considered and not used

- **MTA Daily Ridership Data (data.ny.gov).** The datasets `vxuj-8kew` and `sayj-mze2` set no licence in their metadata. The portal's terms grant a revocable licence and allow agencies to add terms of their own, and the MTA's data feed terms forbid modifying the data. That is not clearly open for reuse, so the report uses UK open data instead.
- **Department for Transport, Daily domestic transport use by mode (Open Government Licence v3.0).** Its figures are indices against a pre-pandemic day, not journey counts, so modes cannot be added up to a total or bridged from one period to another.
