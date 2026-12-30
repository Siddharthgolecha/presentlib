# Corporate decks

This covers results reviews, investor and board updates, business reviews, operating plans and sustainability reports. Their readers read numbers for a living. Every figure must match its source, and a slide earns its place by showing a lot, clearly. The method works for any company. Only the data file, the names and the brand change.

The worked example is the annual results review in the [cookbook](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-1-annual-results-review-from-published-statements). It has fourteen slides: a two-slide opening, ten infographics and a two-slide close. Every figure is derived from published statements, and every slide's motion is scripted.

## Whose deck is it?

Decide this first. It sets the brand, the sources and the wording.

| Situation | Brand | Wording |
|---|---|---|
| **The company's own deck,** made by or for its staff | The company's template (`template="brand.pptx"` or `--template`), plus its fonts and logo from the files it supplies. See [Scenario 8](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-8-board-pack-on-two-brand-templates). | Its own voice ("we", "our"). Mark non-public figures as its disclosure policy requires. |
| **A deck about a company:** analysis, teaching, a peer review, a demo | Your own neutral design: a white background, your palette and an open font. No logos, product photographs, artwork or brand fonts. | Third person. On the opening slide, in the footer and on the sources slide, say that it is not an official presentation and is not affiliated with or endorsed by the company. |

- **Unofficial decks:**
  - In the deck's author and company metadata, put the author, not the subject company. Otherwise the file claims to come from the company.
  - Leave out the company's typeface, even when its licence allows embedding (for example IBM Plex on a deck about IBM). A brand face makes a deck look official. Use a neutral open face such as Inter, Source Sans 3 or Noto Sans.
- **Name the company on the cover.** Without a logo, the title slide must say whose results these are in plain text, such as the legal name under a small "Independent financial review" kicker. A reader should not have to find the name in the disclaimer.
- **Names and pictograms.** Name the company, its segments and its products exactly as the filing does. Do not redraw logos, icons or product outlines. Draw simple pictograms of your own.
- **Brand template.** In the company's own deck, work inside its template and follow [templates.md](templates.md).

## Get the figures from the source that owns them

- **Public companies.** Use the filing, not a news article or a data aggregator:
  - **Annual:** Form 10-K (US), Form 20-F (non-US companies listed in the US), or the annual report (IFRS and other regimes).
  - **Quarterly:** Form 10-Q, or the earnings release and statements on the company's investor relations site.
  - **Non-financial** (emissions, energy, workforce): the sustainability or impact report, with its methodology notes.
- **Internal decks.** Use the report of record: the finance close, the plan file or the CRM export. Keep its name and extract date. Do not send internal figures to outside services.
- **Download first.** Download the filing (deck scripts cannot fetch it; see the documentation on scripts), transcribe the lines into a JSON file, and keep the citation with them.
- **Fiscal years differ.** Microsoft's year ends on 30 June, Apple's on the last Saturday of September, and Alphabet's and IBM's on 31 December. Label periods as the company does (FY2026, Q3 FY2026), and give the period end once, on the cover or the sources slide. To compare companies, use periods that line up and say which.
- **Take prior years from the latest filing.** Companies recast segments and restate figures, and the newest filing has the comparable prior-year numbers. Note any recast in the footer.
- **Reported and adjusted figures.** These are the company's own definitions:
  - adjusted (non-GAAP) margins and earnings;
  - free cash flow;
  - constant-currency growth;
  - recurring revenue and backlog.

  Label each one, quote its definition on the sources slide, and never put one in the same chart as reported figures.
- **Guidance and estimates.** Show company guidance as the range given, with the date it was given. Label analyst estimates with their source and date. Never extend a reported trend into the future as if it were data.
- **Never invent or simulate a figure.** If the company does not disclose it, leave it out or say "not disclosed".

## Store the lines, check them, derive the rest

Keep only reported lines in one JSON file next to the deck. Use the filing's unit, usually millions, and include the sources. The deck script computes everything the slides show: totals, shares, margins, growth rates and positions.

```jsonc
{
  "company": "…",
  "unit": "US dollars in millions, except per-share figures",
  "periods": ["FY2023", "FY2024", "FY2025", "FY2026"],
  "periodEnd": "…",
  "sources": { "annual": "Company, Form 10-K for the fiscal year ended …, filed …" },
  "income": { "revenue": […], "costOfRevenue": […], "grossProfit": […], "netIncome": […] },
  "segments": [{ "name": "…", "revenue": […], "operatingIncome": […] }],
  "reconciling": [{ "name": "…", "revenue": […] }]
}
```

Check the statements before deriving anything. A mistyped figure then stops the build, instead of reaching a slide:

```js
const F = loadJSON("data/financials.json");
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
function check(ok, what) {
  if (!ok) throw new Error("data/financials.json does not reconcile: " + what);
}
F.periods.forEach((p, i) => {
  const parts = sum(F.segments.map((s) => s.revenue[i])) + sum(F.reconciling.map((r) => r.revenue[i]));
  check(parts === F.income.revenue[i], p + " segments sum to revenue");
  check(F.income.revenue[i] - F.income.costOfRevenue[i] === F.income.grossProfit[i], p + " gross profit");
});
```

- **Reconciling items.** Segments rarely add up to the total on their own. Store the items the filing lists between them as data: corporate costs, hedging, eliminations, other. Never use an unexplained balancing figure.
- **Follow the statement's own lines.** Go from revenue down to net income in the filing's order. Every subtotal it prints must equal its parts. Statements differ: some print no operating-income line, and some have discontinued operations or non-controlling interests. Model what this company prints.
- **Other identities to check:**
  - assets equal liabilities plus equity;
  - operating, investing and financing cash flow, plus the effect of exchange rates, equal the change in cash;
  - net income divided by diluted shares is close to diluted EPS.
- **Rounding.** If the filing rounds lines so that they do not add up exactly, allow its rounding (one unit per line) and say so in a comment.
- **Format once.** Write one helper per figure type (billions to one decimal place, signed growth, shares) and use the minus sign (−) for negatives.
- **Wording versus numbers.** Keep the headline wording in the HTML and only the numbers in expressions. Words such as "record", "fastest" and "doubled" are claims, so reread them whenever the data changes.

## Plan the slides

A results deck runs to ten or fifteen slides. Choose from these, in this order, and drop what the company does not report:

| Slide | It answers | Form |
|---|---|---|
| Cover | What happened this period? | Three to five headline figures and a proportional bar of revenue by segment |
| Income | How did revenue become profit? | A flow from the revenue lines to net income |
| Segments or products | How big is each, how fast is it growing, and what margin does it earn? | One column per segment: a pictogram, a small chart and the latest quarter |
| Trend | What do four or five years show? | A native stacked column or line chart, with small multiples on their own scales |
| Geography | Where does revenue come from? | A map, only if the regions are made of countries (see below), with a to-scale bar for size |
| Growth bridge | What drove the change? | Bars in parts, each part starting where the last one ends |
| Margins | How much of each dollar is kept? | 100-cell waffles, or one dollar split to scale |
| Cash | Where did operating cash go? | A flow from operating cash flow to its uses |
| Balance sheet | What does it own, and what does it owe? | Two stacks drawn to one scale |
| Capital returns | How much went to buybacks, dividends and debt? | Stacked columns across years |
| Outlook | What does the company expect? | The guidance range as given and dated, set apart from reported figures |
| Key figures | What data is behind every chart? | A native table with small inline trends and bars in its cells |
| Sources and definitions | Where is each figure from? | The documents and dates, adjusted-measure definitions, a rounding note, and map and font credits |

Other corporate decks reuse the same forms:
- **Quarterly update:** the cover, income, segments and key figures.
- **Board or strategy review:** add a slide that states the decision needed, with its options and their cost. When the whole deck exists for that decision, structure it as in [decision.md](decision.md).
- **Sustainability report:** trend emissions by scope against the stated targets, and put the methodology on the sources slide.

Keep slides about the same entities together. The trend follows the segment slide because both show the same segments, so Morph can carry each segment's block from one slide to the next. Geography comes after, because it shows a different split.

Each headline is a claim with its number in it, for example "Cloud passed a third of revenue", not "Segment overview". Read the headlines alone, in order. They should tell the period's story.

## Decks that ask for a decision

A results review informs. A board paper, a strategy review or a business review asks for a decision. [decision.md](decision.md) sets out the order of the whole deck: the problem, its causes, the fixes and the options. Each data slide inside it follows the [data-slide steps](../SKILL.md#data-slides-make-the-chart-prove-the-headline) in the skill, ending on one specific recommendation: who does what by when. On the decision slide, that recommendation becomes the recommended option, beside the cost of not acting.

If the cause or the stakes are not in the data, ask the owner. Otherwise mark them as assumptions to confirm, and never invent them.

## Choose the form by what the numbers do

- **A headline figure.** Large type with its comparison ("$41.2B, up 12%"). Three to five per slide, not a wall of tiles.
- **Parts of a whole.** A proportional bar with widths computed from the shares, or a 100 % stacked bar. Avoid pies with more than four slices.
- **Money moving.** A flow from the statement lines to where the money went: revenue to net income, operating cash to its uses. A flow shows magnitudes, so show a loss, a negative working-capital change or a tax benefit as its own labelled part, or in the table.
- **Change over time.** Native column, stacked column or line charts. Fix the axis range so the years compare, use one number format per deck, and label the values the headline mentions, or all of them when there are only a few.
- **Geography.**
  - **When to draw a map:** only when the company's regions are made of countries (Americas, EMEA, Asia Pacific). If the filing splits revenue only into the United States and other countries, as Microsoft's 10-K does, a map says nothing, so use a two-part bar.
  - **Shading:** follow the filing's segment definitions, and show size on a bar beside the map, not as map area.
  - **Map source:** build the map from Natural Earth outlines (public domain) and credit them.
- **Bridges, stacks and waffles.** Compute the geometry in the script from the data. In a bridge or a stack, each part starts where the previous one ends.
- **The data table.** A native table with small inline trends and bars in its cells. It stays editable, and readers check the charts against it.
- **Native first.** Anything that reads as a chart is a native chart, so the recipient can edit it. Draw custom geometry when a chart would lose what the visual means, as with flows, maps and waffles. Give every informative visual alt text with its values.

[Cookbook Scenario 1](https://github.com/Siddharthgolecha/presentlib/blob/main/docs/guide/10-cookbook.md#scenario-1-annual-results-review-from-published-statements) builds each of these forms, and the documentation describes the elements and helpers it uses.

## Layout and colour on a dense slide

- **The page:**
  - a white or very light background;
  - a fixed margin grid (32 pt on a 960 × 540 pt slide);
  - the title and footer in the same place on every slide.
- **One focal point.** One infographic per slide carries it. Annotations sit next to what they explain, not in a distant legend.
- **Type.** Use the skill's type scale. A dense read-alone slide may set labels a step smaller, down to about 9 pt on a 960 pt slide, and only the source footer goes below that. Headline figures may be larger than the title on a slide about one number.
- **A source line on every slide:** the company, the document, the period and the unit. In an unofficial deck, it also carries the disclaimer. Cite only the filings that slide uses: a slide with two years from the latest filing does not need the older one.
- **Colour follows the entity.**
  - Each segment or product keeps one hue on every slide.
  - Derive colours and Morph names from the entity's name, never its rank, so next year's reordering repaints nothing.
  - Use five or six hues at most, and fold the rest into "Other".
  - Show magnitude, such as growth, as shades of one hue. Show kept against spent as dark ink against warm grey.
  - In the company's own deck, take the hues from its template or data-visualisation palette, in its order.
- **Speaker notes** carry the narrative and the caveats. The slide carries the evidence.

## Motion that explains the numbers

Results decks are presented, then forwarded and printed. Use the motion mode from the brief: auto-build when presented live, static when the deck is mainly read. In any mode, build in reading order and end each slide on a complete frame that reads the same printed.

- **Order.** The hero visual first, then its labels, then the notes.
- **No hidden state.** Leave out clickable tabs, buttons and hidden panels, because a forwarded or printed deck must show everything.
- **Continuity.** Morph between slides. Give the title, the footer and each entity's block the same Morph name on every slide, so a segment's block travels from the cover bar to its own slide.
- **Motion that carries meaning:**
  - flows pour from source to target;
  - bars in parts sweep as one stroke;
  - a map builds its largest region first and hands each region to its part of the bar;
  - charts build by category, or by series for a stacked trend.
- **Entities that travel.** A segment's block can Morph onto its place in a chart, and the chart then builds by series so each segment spreads back across the years.

Cookbook Scenario 1 scripts this motion, and the animation documentation describes the timing helpers and effects.

## Fonts

- **The company's own deck.** Use the fonts its template names. Embed them only if their licence allows it, and otherwise rely on the fonts installed on the company's machines.
- **An unofficial deck.** Embed an open font (SIL Open Font License), so PowerPoint shows it without installing anything, and keep the licence file next to the fonts. The documentation describes embedding, including how many faces PowerPoint keeps per family.

## Edge cases

- **Rounding.** Reconcile on the unrounded figures. Labels in billions to one decimal place can be 0.1 off their total, so say so on the sources slide.
- **Shares that do not total 100.** Costs, tax and net income as shares of sales add up to more than 100% when there is other income, and to less when there is other expense. Compute the total and say why on the slide, rather than blaming rounding.
- **Currency.** Report in the filing's currency. When you convert for a peer comparison, state the rate, its source and its date.
- **Segment definitions.** A region can include more than its name suggests, for example a "Europe" segment that includes the Middle East and Africa. Quote the filing's definition on the slide.
- **Negative values.** Losses go below a zero line in bars, and become separate labelled parts in flows.
- **Label collisions.** Narrow segments need shorter labels or labels moved outside the bar. Check the typography report and the previews after every data change.
- **The next period.** Replace the data file and rebuild. Then reread every headline and note, because the numbers update themselves and the claims do not.

## Before handing over

In addition to the skill's checklist:

- [ ] Every reconciliation check passes, and a mistyped figure stops the build.
- [ ] Every slide has a source line. The sources slide lists the documents with their dates, the definitions of adjusted measures, the rounding note, and the map and font credits.
- [ ] Every chart matches the key-figures table, and you checked a sample of figures against the filing itself.
- [ ] Each entity has the same name and colour on every slide.
- [ ] Each slide that asks for a decision gives the claim, the cause, the context and one specific recommendation.
- [ ] An unofficial deck says so on the opening slide, in every footer and on the sources slide, and uses no logos, artwork or brand fonts.
- [ ] Every slide's build ends on a complete, readable frame, with no clickable navigation.
