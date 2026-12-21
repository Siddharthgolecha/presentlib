# Data sources for the chapter 8 examples

Every figure in these examples comes from the public data below, retrieved on 19 December 2026.
[`make-data.py`](make-data.py) regenerates the derived files with the Python standard library and
checks the figures typed into `wasm-status.html`. The decks themselves read only the derived files and
never download anything.

## Electricity from solar and wind

- **Datasets:** "Electricity generation from solar", "Electricity generation from wind", "Share of
  electricity generation from solar" and "Share of electricity generation from wind", from the
  [Our World in Data electricity mix explorer](https://ourworldindata.org/grapher/electricity-mix).
- **Publisher:** Ember, Yearly Electricity Data (2026), processed by Our World in Data.
- **URLs:** `https://ourworldindata.org/grapher/electricity-mix.csv?frequency=annual&metric=generation&source=solar&v=1&csvType=full&useColumnShortNames=true`,
  the same with `source=wind`, and both again with `metric=share_of_generation`.
- **Licence:** Ember data is [CC BY 4.0](https://ember-energy.org/creative-commons/). Our World in
  Data's processing is [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). Before 2000 the
  series use Energy Institute data, which has its own terms, so the examples use 2015 to 2025 only.
- **Derived:** [`multifile/data/electricity.csv`](multifile/data/electricity.csv) holds the World rows
  for 2015 to 2025: generation in TWh rounded to 0.1, shares in percent rounded to 0.001.
  [`multifile/scripts/data.js`](multifile/scripts/data.js) computes the growth rates, multiples,
  combined share and milestones from it, and stops the build if the two shares imply different total
  generation or the milestones are out of order.
  [`solar-leaders.csv`](solar-leaders.csv) holds the ten countries with the most solar generation in
  2025 and their solar share, for [`python-api.py`](python-api.py).

## Electric car sales

- **Dataset:** "Number of new electric cars sold", [Our World in Data](https://ourworldindata.org/grapher/electric-car-sales).
- **Publisher:** International Energy Agency, [Global EV Outlook 2026](https://www.iea.org/reports/global-ev-outlook-2026),
  processed by Our World in Data. Electric cars are battery-electric and plug-in hybrid cars.
- **URL:** `https://ourworldindata.org/grapher/electric-car-sales.csv?v=1&csvType=full&useColumnShortNames=true`
- **Licence:** [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), as stated in the IEA citation
  "IEA (2026), Global EV Outlook 2026, IEA, Paris, Licence: CC BY 4.0".
- **Derived:** [`extensions/metrics.json`](extensions/metrics.json) holds sales for the World, China,
  Europe and the United States, 2020 to 2025. The extension deck computes growth with the
  `review.growth` extension and derives "rest of the world" as the World total minus the three
  markets; its script stops if the markets add up to more than the World total.
  [`wasm-status.html`](wasm-status.html) types in the 2025 sales and shares, because the WebAssembly
  build runs no scripts. `make-data.py` checks them.

## Artemis II

- **Facts in [`providers/deck.html`](providers/deck.html):** launch at 22:35 UTC on 1 April 2026,
  translunar injection on 2 April, the flyby on 6 April at about 6,545 km (4,067 miles) above the far
  side, the farthest distance of about 406,771 km (252,756 miles), splashdown off San Diego at 00:07
  UTC on 11 April, the crew and their roles, and the dates and targets of Artemis I, III and IV.
- **Publisher:** NASA. Sources:
  [record distance](https://www.nasa.gov/news-release/nasas-artemis-ii-crew-eclipses-record-for-farthest-human-spaceflight),
  [translunar injection](https://www.nasa.gov/blogs/missions/2026/04/02/artemis-ii-flight-day-2-orion-completes-tli-burn-crew-begins-journey-to-the-moon),
  [mission milestones](https://www.nasa.gov/centers-and-facilities/johnson/artemis-ii-mission-milestones-an-image-and-video-recap),
  [splashdown](https://www.nasa.gov/gallery/artemis-ii-splashdown-and-recovery),
  [crew](https://www.nasa.gov/centers-and-facilities/marshall/nasa-names-astronauts-to-next-moon-mission-first-crew-under-artemis),
  [Artemis III](https://www.nasa.gov/news-release/nasa-marches-toward-artemis-iii-mission-in-2027-names-crew-members)
  and [Artemis IV](https://www.nasa.gov/missions/artemis/nasa-shares-plans-to-accelerate-artemis-return-to-moon).
- **Photograph:** [`providers/assets/artemis-ii-earthset.jpg`](providers/assets/artemis-ii-earthset.jpg),
  Earthset from Orion during the lunar flyby, 6 April 2026, NASA, art002e021278. Copied from the
  [Escape Velocity assets](../10-cookbook/escape-velocity/assets/CREDITS.md).
- **Licence:** NASA material is generally not subject to copyright in the United States. Credit NASA,
  and do not imply endorsement. See [NASA images and media guidelines](https://www.nasa.gov/nasa-brand-center/images-and-media/).
