# Data and font sources

The child survival deck reads only [`data/wdi.json`](data/wdi.json), the three locale files and the fonts in [`fonts/`](fonts/), so building it works offline. [`tools/fetch-wdi.py`](tools/fetch-wdi.py) regenerates `data/wdi.json` from the World Bank's API. Run it from the recipe folder, then rebuild and check all three editions:

```bash
cd examples/guide/10-cookbook/multilingual
python3 -I tools/fetch-wdi.py data/wdi.json
./build.sh
```

The script uses only the Python standard library. `--api data360` reads the same values from the World Bank's Data360 API, for when the v2 indicator service is down. `--cache DIR` keeps every response in `DIR`, which should be an empty folder of its own, so a run that breaks can resume. CI runs `build.sh` on the committed file and never fetches. After a refresh, read every title and note again in all three languages: the numbers update, the words do not.

The data was retrieved on 19 December 2026. The World Development Indicators were last updated on 16 December 2026, and the extract runs from 1990 to 2024.

| File | Used by | Publisher | Licence |
|---|---|---|---|
| `data/wdi.json` | `deck.js` | World Bank | Creative Commons Attribution 4.0 (CC BY 4.0) |
| `fonts/NotoSansArabic-Regular.ttf`, `fonts/NotoSansArabic-Bold.ttf` | `arabic.css`, the Arabic edition | The Noto Project Authors | SIL Open Font License 1.1 (`fonts/OFL.txt`) |
| `fonts/NotoSans-Regular.ttf`, `fonts/NotoSans-Bold.ttf` | `styles.css`, every edition | The Noto Project Authors | SIL Open Font License 1.1 (`fonts/OFL-NotoSans.txt`) |

## World Bank: World Development Indicators

- **Dataset:** World Development Indicators (WDI), World Bank, source 2 in the World Bank API.
- **Values:** the committed file was fetched with `--api data360` from <https://data360api.worldbank.org/data360/data>, for example `https://data360api.worldbank.org/data360/data?DATABASE_ID=WB_WDI&INDICATOR=WB_WDI_SH_DYN_MORT&REF_AREA=WLD`. On 19 December 2026 the v2 indicator service, `https://api.worldbank.org/v2/country/WLD/indicator/SH.DYN.MORT?format=json`, answered most requests with HTTP 502 or 503. The v2 values that did arrive matched Data360: the world under-5 mortality rate for 2020 to 2024, and all seven regions for 2024.
- **Metadata:** region membership comes from `https://api.worldbank.org/v2/country?format=json`, the update date from `https://api.worldbank.org/v2/sources/2?format=json`, and each indicator's licence from its WDI metadata, `https://api.worldbank.org/v2/sources/2/series/SH.DYN.MORT/metadata?format=json`. The script uses the v2 API for these with either `--api` option.
- **Licence:** [Creative Commons Attribution 4.0](https://datacatalog.worldbank.org/public-licenses#cc-by). The metadata of all seven indicators gives `License_Type` as `CC BY-4.0` and `License_URL` as `https://datacatalog.worldbank.org/public-licenses#cc-by`. `fetch-wdi.py` stops if any indicator gives another licence, and `deck.js` stops if `data/wdi.json` does not record CC BY 4.0.
- **Attribution:** every slide's source line names the World Bank and the World Development Indicators, the update and retrieval dates, and the licence, in the edition's language.
- **Underlying estimates:** according to the WDI metadata, the mortality rates and death counts are estimates of the UN Inter-agency Group for Child Mortality Estimation (UNICEF, WHO, World Bank and UN Population Division). Birth rates, population and life expectancy are based mainly on the UN World Population Prospects, with national statistical offices and other sources.
- **Used for:** every figure, chart series, dot and table value in the deck.

| Key in `wdi.json` | WDI code | Indicator | Decimals kept |
|---|---|---|---|
| `u5` | `SH.DYN.MORT` | Mortality rate, under-5 (per 1,000 live births) | 1 |
| `nmr` | `SH.DYN.NMRT` | Mortality rate, neonatal (per 1,000 live births) | 1 |
| `u5Deaths` | `SH.DTH.MORT` | Number of under-five deaths | 0 |
| `nDeaths` | `SH.DTH.NMRT` | Number of neonatal deaths | 0 |
| `cbr` | `SP.DYN.CBRT.IN` | Birth rate, crude (per 1,000 people) | 3 |
| `pop` | `SP.POP.TOTL` | Population, total | 0 |
| `le` | `SP.DYN.LE00.IN` | Life expectancy at birth, total (years) | 2 |

### What `wdi.json` contains

- `source`: the dataset, the API the values came from, the indicator codes, the licence and its URL, the WDI update date and the retrieval date.
- `years`, `aggregates`: the seven indicators for the world (`WLD`) and the seven World Bank regions, every year from 1990 to the latest year that all seven indicators report for all eight aggregates. The regions are East Asia & Pacific (`EAS`), Europe & Central Asia (`ECS`), Latin America & Caribbean (`LCN`), Middle East, North Africa, Afghanistan & Pakistan (`MEA`), North America (`NAC`), South Asia (`SAS`) and Sub-Saharan Africa (`SSF`). Afghanistan and Pakistan are in `MEA`, not in South Asia.
- `countryYears`, `countries`: the under-5 mortality rate of every economy in 2000, 2015 and the latest year, with its region. `economies` is the number of economies in the seven regions, 217; `countries` keeps the 196 with a rate for all three years.

### Checks in `deck.js`

Before it formats anything, `deck.js` checks the file and stops the build with a message if a check fails:

- the years run without gaps, and every series has a value for every year;
- in every year, the seven regions reproduce the world: population, births (crude birth rate times population) and under-5 and neonatal deaths within 0.1%, the birth-weighted under-5 rate within 2%, and the population-weighted life expectancy within 0.1%;
- neonatal rates and deaths are below the under-5 ones, and the neonatal share of deaths from the counts agrees with the share from the rates;
- each economy has a region and three rates.

It also checks every claim a title makes, such as "rose in every region" and "every other region has a smaller share of deaths than of births". The sources slide shows the latest year of the reconciliation as the build ran it.

## Fonts

- **Noto Sans Arabic 2.013:** from the notofonts/arabic release <https://github.com/notofonts/arabic/releases/download/NotoSansArabic-v2.013/NotoSansArabic-v2.013.zip> (SHA-256 `1301aceaea84c501cf2e6dcfb3182e2328c8eae5725817fcb239672bda7154f1`). `NotoSansArabic-Regular.ttf` and `NotoSansArabic-Bold.ttf` are the files in `NotoSansArabic/unhinted/ttf/`, unchanged. `fonts/OFL.txt` is the licence file from the same archive.
- **Noto Sans 2.015:** from the notofonts/latin-greek-cyrillic release <https://github.com/notofonts/latin-greek-cyrillic/releases/download/NotoSans-v2.015/NotoSans-v2.015.zip> (SHA-256 `0c34df072a3fa7efbb7cbf34950e1f971a4447cffe365d3a359e2d4089b958f5`). The two files are `NotoSans/unhinted/ttf/NotoSans-Regular.ttf` and `NotoSans-Bold.ttf`, subset to Latin with fontTools to keep them small. `fonts/OFL-NotoSans.txt` is the licence file from that archive. The subset command, run in the folder the archive was unpacked into, gave byte-identical files with fontTools 4.69.1; repeat it with `Bold` for the bold weight:

  ```bash
  python3 -m fontTools.subset NotoSans/unhinted/ttf/NotoSans-Regular.ttf --output-file=NotoSans-Regular.ttf \
    --unicodes="U+0000-017F,U+0192,U+02BB-02BC,U+02C6,U+02DA,U+02DC,U+2000-206F,U+2074,U+20AC,U+2122,U+2190-2193,U+2212,U+2215,U+FEFF,U+FFFD" \
    --layout-features='*' --name-IDs='*' --name-legacy --name-languages='*' --notdef-outline
  ```

- **Embedding:** all four files have OS/2 `fsType` 0, so PowerPoint may embed them. Every edition embeds Noto Sans; the Arabic edition also embeds Noto Sans Arabic. `build.sh` checks both.
- **Coverage:** Noto Sans Arabic has Western digits, `, . : « » ٪ ٫ ٬ ، ؛ ؟` and the bidi marks, but no Latin letters and none of `( ) [ ] + / * – — − · × % … •`. `deck.js` stops the Arabic build if a translation or a formatted value uses one of them. Latin text in the Arabic edition, the indicator codes and the licence code, is set in Noto Sans with `class="latin"`.

| File | Bytes | SHA-256 |
|---|---|---|
| `NotoSansArabic-Regular.ttf` | 142,140 | `bd86ca02f087d7f3c3788ba458fb6b73744c7639ed276b8d870dba6def6c40d0` |
| `NotoSansArabic-Bold.ttf` | 141,852 | `f4cb79f842a07d1bcf597879574358fb7010f73761396d1d0f2445dfedb4d2ca` |
| `NotoSans-Regular.ttf` | 54,544 | `a81e5d65fedaea9180c664bdbd57cc99fefc1e8bda2d0e223d41226b6b266c3e` |
| `NotoSans-Bold.ttf` | 54,728 | `1f48cf6578e1bd341e12c5f96893e3c37082a4a345e0bd70a77e1a5c5ce7045a` |

## Translations

The English text is the source. The French and Arabic text in `locales/fr.json` and `locales/ar.json` was translated for this example and has not been reviewed by a professional translator. Check both with a native speaker before you reuse them.

- **French** uses a no-break space (U+00A0) before a colon and a narrow no-break space (U+202F) before `%` and `;`, as groups of thousands, and the decimal comma. `deck.js` rejects a plain space before `: ; ! ? % »` and a straight apostrophe.
- **Arabic** uses Western digits, `.` for decimals and `,` for thousands, so slide text matches the native chart labels. Percentages are `؜47٪`: an Arabic letter mark (U+061C) before the number keeps the sign after it in reading order, with or without Arabic text around it. A negative value starts with the letter mark and a hyphen-minus. Counted nouns follow the six Arabic plural forms of the Unicode CLDR.
