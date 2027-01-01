// Charts and tables: build-time figures for charts-tables.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles. data/fetch_data.py writes the
// three data files; every number on the slides is computed here. The build stops with a message if
// the files do not reconcile, or if a claim in a headline is no longer true for the data.

const ELEC = loadCSV("data/electricity.csv");
const ACS = loadCSV("data/acs-income.csv");
const CO2 = loadCSV("data/co2-mauna-loa.csv");

function check(ok, what) {
  if (!ok) throw new Error("charts-tables data: " + what);
}

// ---------------------------------------------------------------------------------------------
// Helpers: lists for chart attributes, and number formats for text.
// ---------------------------------------------------------------------------------------------
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const list = (xs) => xs.join(", ");
const r1 = (v) => Math.round(v * 10) / 10;
const r0 = (v) => Math.round(v);
function grouped(v, digits = 0) {
  const [whole, frac] = Math.abs(v).toFixed(digits).split(".");
  return (v < 0 ? "−" : "") + whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",") + (frac ? "." + frac : "");
}
const signed = (v, digits = 1) => (v < 0 ? "−" : "+") + grouped(Math.abs(v), digits);
const change = (now, then) => (now / then - 1) * 100;            // percent change
const cagr = (now, then, years) => (Math.pow(now / then, 1 / years) - 1) * 100;
const SHORT = { "United States": "US", "United Kingdom": "UK" };
const short = (area) => SHORT[area] || area;

// ---------------------------------------------------------------------------------------------
// Electricity (Ember). Reconcile first: the sources must add up to total generation.
// ---------------------------------------------------------------------------------------------
const SOURCES = ["coal", "gas", "other_fossil", "nuclear", "hydro", "wind", "solar", "bioenergy", "other_renewables"];
ELEC.forEach((r) => {
  const total = sum(SOURCES.map((k) => r[k]));
  check(Math.abs(total - r.total) < 0.05, `${r.area} ${r.year}: sources add up to ${total}, not ${r.total}`);
});
function at(area, year) {
  const rows = ELEC.filter((r) => r.area === area && r.year === year);
  check(rows.length === 1, `${rows.length} rows for ${area} ${year}`);
  return rows[0];
}
export const YEAR = Math.max(...ELEC.map((r) => r.year));  // the latest year in the file
export const BASE = YEAR - 10;                              // ten years earlier
const fossil = (r) => r.coal + r.gas + r.other_fossil;
const windSolar = (r) => r.wind + r.solar;
const share = (part, r) => (100 * part) / r.total;

// A source keeps its colour on every slide.
const MIX = [
  { name: "Fossil fuels", color: "subtle", twh: fossil },
  { name: "Nuclear", color: "purple", twh: (r) => r.nuclear },
  { name: "Hydro", color: "navy", twh: (r) => r.hydro },
  { name: "Wind", color: "teal", twh: (r) => r.wind },
  { name: "Solar", color: "primary", twh: (r) => r.solar },
  { name: "Bioenergy and other", color: "primary_light", twh: (r) => r.bioenergy + r.other_renewables },
];

// Slide 1: wind and solar share by market, then and now, against the world; world wind and solar.
const SHARE_AREAS = ["Germany", "United Kingdom", "EU", "Brazil", "China", "United States", "India", "Japan"];
export const shares = (() => {
  const rows = SHARE_AREAS.map((a) => ({ area: a, then: share(windSolar(at(a, BASE)), at(a, BASE)), now: share(windSolar(at(a, YEAR)), at(a, YEAR)) }))
    .sort((x, y) => y.now - x.now);
  const world = { then: share(windSolar(at("World", BASE)), at("World", BASE)), now: share(windSolar(at("World", YEAR)), at("World", YEAR)) };
  check(rows.every((r) => r.now >= 2 * r.then), "every market shown at least doubled its wind and solar share");
  return {
    rows,
    categories: list(rows.map((r) => short(r.area))),
    then: list(rows.map((r) => r1(r.then))),
    now: list(rows.map((r) => r1(r.now))),
    world: r1(world.now),
    worldThen: r1(world.then),
    leader: rows[0],
  };
})();
export const growth = (() => {
  const years = range(YEAR - 15, YEAR);
  const rows = years.map((y) => at("World", y));
  const passed = years.find((y, i) => rows[i].solar > rows[i].wind && years.slice(i).every((z, j) => rows[i + j].solar > rows[i + j].wind));
  check(passed !== undefined, "solar generation is above wind in the latest year");
  const last = rows[rows.length - 1];
  return {
    years: list(years),
    solar: list(rows.map((r) => r0(r.solar))),
    wind: list(rows.map((r) => r0(r.wind))),
    passed,
    passedAt: years.indexOf(passed),
    lastPoint: years.length - 1,
    solarNow: grouped(last.solar),
    windNow: grouped(last.wind),
    first: years[0],
  };
})();

// Slide 2: UK generation, carbon intensity and emissions, as small multiples and as an index.
export const uk = (() => {
  const years = range(YEAR - 15, YEAR);
  const rows = years.map((y) => at("United Kingdom", y));
  const intensity = rows.map((r) => (r.emissions / r.total) * 1000);   // MtCO2e / TWh = g per kWh
  const index = (xs) => xs.map((x) => r0((100 * x) / xs[0]));
  const gen = rows.map((r) => r.total), em = rows.map((r) => r.emissions);
  const [a, z] = [rows[0], rows[rows.length - 1]];
  check(z.coal + z.gas < a.coal + a.gas && windSolar(z) + z.bioenergy > windSolar(a) + a.bioenergy, "coal and gas fell while wind, solar and bioenergy rose");
  const emDrop = -change(z.emissions, a.emissions), genDrop = -change(z.total, a.total);
  check(emDrop > 2 * genDrop, "emissions fell more than twice as fast as generation");
  return {
    first: years[0],
    years: list(years),
    generation: list(gen.map(r0)),
    intensity: list(intensity.map(r0)),
    genIndex: list(index(gen)),
    intIndex: list(index(intensity)),
    emIndex: list(index(em)),
    lastPoint: years.length - 1,
    emDrop: r0(emDrop),
    genDrop: r0(genDrop),
    intDrop: r0(-change(intensity[intensity.length - 1], intensity[0])),
    intThen: r0(intensity[0]),
    intNow: r0(intensity[intensity.length - 1]),
  };
})();

// Slide 3: Germany's generation and demand on one axis. Demand minus generation is net imports.
export const de = (() => {
  const years = range(YEAR - 15, YEAR);
  const rows = years.map((y) => at("Germany", y));
  const since = years.find((y, i) => rows.slice(i).every((r) => r.demand > r.total));
  check(since !== undefined && since > years[0], "Germany's demand has exceeded its generation in recent years only");
  const peak = rows.reduce((p, r) => (r.total > p.total ? r : p));
  const last = rows[rows.length - 1];
  return {
    years: list(years),
    generation: list(rows.map((r) => r0(r.total))),
    demand: list(rows.map((r) => r0(r.demand))),
    since,
    peakYear: peak.year,
    genDrop: r0(-change(last.total, peak.total)),
    demandDrop: r0(-change(last.demand, at("Germany", peak.year).demand)),
    imports: r0(last.demand - last.total),
  };
})();

// Slide 4: the world mix as a doughnut; each market's mix as a 100% stacked bar.
const MIX_AREAS = ["France", "Brazil", "Canada", "EU", "United Kingdom", "Germany", "United States", "China", "Japan", "India"];
export const mix = (() => {
  const w = at("World", YEAR);
  check(Math.abs(sum(MIX.map((m) => m.twh(w))) - w.total) < 0.05, "the six groups add up to world generation");
  // A bar chart draws its first category at the bottom, so list the most fossil-heavy first:
  // the cleanest mix then reads at the top.
  const rows = MIX_AREAS.map((a) => at(a, YEAR)).sort((x, y) => share(fossil(y), y) - share(fossil(x), x));
  const cleanest = rows[rows.length - 1];
  return {
    labels: list(MIX.map((m) => m.name)),
    colors: list(MIX.map((m) => m.color)),
    world: list(MIX.map((m) => r0(m.twh(w)))),
    key: MIX.map((m) => ({ name: m.name, color: m.color, share: share(m.twh(w), w).toFixed(1) })),
    total: grouped(w.total),
    worldFossil: share(fossil(w), w).toFixed(1),
    categories: list(rows.map((r) => short(r.area))),
    series: MIX.map((m) => ({ name: m.name, color: m.color, values: list(rows.map((r) => r1(share(m.twh(r), r)))) })),
    cleanest: short(cleanest.area),
    cleanestFossil: share(fossil(cleanest), cleanest).toFixed(1),
    dirtiest: short(rows[0].area),
    dirtiestFossil: share(fossil(rows[0]), rows[0]).toFixed(1),
  };
})();

// Slide 5: the UK mix over twenty years as a stacked area.
export const ukMix = (() => {
  const years = range(YEAR - 20, YEAR);
  const rows = years.map((y) => at("United Kingdom", y));
  const groups = [
    { name: "Coal", color: "muted", twh: (r) => r.coal },
    { name: "Gas and other fossil", color: "subtle", twh: (r) => r.gas + r.other_fossil },
    MIX[1], MIX[2], MIX[5], MIX[3], MIX[4],
  ];
  const [a, z] = [rows[0], rows[rows.length - 1]];
  const renewables = (r) => r.hydro + r.wind + r.solar + r.bioenergy + r.other_renewables;
  check(z.coal < 1, "UK coal generation is below 1 TWh in the latest year");
  return {
    first: years[0],
    years: list(years),
    series: groups.map((g) => ({ name: g.name, color: g.color, values: list(rows.map((r) => r1(g.twh(r)))) })),
    coalThen: r0(a.coal),
    coalNow: z.coal.toFixed(1),
    wsThen: windSolar(a).toFixed(1),
    wsNow: r0(windSolar(z)),
    wsShare: r0(share(windSolar(z), z)),
    totalThen: r0(a.total),
    totalNow: r0(z.total),
    totalDrop: r0(-change(z.total, a.total)),
    renewThen: share(renewables(a), a).toFixed(1),
    renewNow: share(renewables(z), z).toFixed(1),
  };
})();

// Slide 6: solar generation in four markets, on a linear and on a log axis.
const SOLAR_AREAS = [
  { area: "China", color: "primary", position: "right" },
  { area: "United States", color: "teal", position: "above" },
  { area: "EU", color: "purple", position: "right" },
  { area: "India", color: "navy", position: "right" },
];
export const solar = (() => {
  const years = range(BASE, YEAR);
  const series = SOLAR_AREAS.map((s) => {
    const rows = years.map((y) => at(s.area, y));
    return { name: short(s.area), color: s.color, values: list(rows.map((r) => r1(r.solar))), rate: cagr(rows[rows.length - 1].solar, rows[0].solar, years.length - 1), position: s.position };
  });
  const [china, , , india] = series;
  check(Math.abs(china.rate - india.rate) < 2, "China and India grew solar at about the same rate");
  check(series.every((s) => s.rate < china.rate + 2), "no other market grew faster than China and India");
  return {
    years: list(years), series, lastPoint: years.length - 1, rate: r0((china.rate + india.rate) / 2),
    rates: series.map((s) => `${s.name} ${s.rate.toFixed(1)}%`).join(", "),
  };
})();

// Slide 7: the UK bridge from the earlier year's generation to the latest, by source.
export const bridge = (() => {
  const a = at("United Kingdom", YEAR - 15), z = at("United Kingdom", YEAR);
  const delta = (k) => z[k] - a[k];
  const items = [
    { label: "Coal", value: delta("coal") },
    { label: "Gas", value: delta("gas") },
    { label: "Nuclear", value: delta("nuclear") },
    { label: "Wind", value: delta("wind") },
    { label: "Bioenergy", value: delta("bioenergy") },
    { label: "Solar", value: delta("solar") },
    { label: "Other sources", value: delta("other_fossil") + delta("hydro") + delta("other_renewables") },
  ].map((i) => ({ label: i.label, value: r1(i.value) }));
  // The rounded movements must still bridge the rounded totals, or the chart would not close.
  check(Math.abs(r1(a.total) + sum(items.map((i) => i.value)) - r1(z.total)) < 0.25, "the movements bridge the two totals");
  const fossilFall = fossil(z) - fossil(a), nuclearFall = z.nuclear - a.nuclear;
  const renewRise = z.total - a.total - fossilFall - nuclearFall;
  return {
    from: a.year, to: z.year,
    start: r1(a.total), end: r1(z.total),
    items,
    drop: grouped(a.total - z.total, 1),
    fossil: signed(fossilFall), nuclear: signed(nuclearFall), renewables: signed(renewRise),
    fall: r0(-(fossilFall + nuclearFall)), rise: r0(renewRise),
  };
})();

// ---------------------------------------------------------------------------------------------
// Median household income (ACS 1-year) with the published 90% margins of error.
// ---------------------------------------------------------------------------------------------
check(ACS.length === 56 && ACS.every((r) => r.income > 0 && r.moe90 > 0), "acs-income.csv has 51 states and 5 boroughs with margins");
const thousands = (v) => r1(v / 1000);
export const ACS_YEAR = 2025;
export const income = (() => {
  // The ten least-populous states, listed lowest income first so the highest draws at the top.
  const small = ACS.filter((r) => r.kind === "state").sort((x, y) => x.population - y.population).slice(0, 10)
    .sort((x, y) => x.income - y.income);
  // Two ACS estimates differ significantly at the 90% level when the gap is larger than the root of
  // the sum of their squared margins of error. Find the longest run of neighbours in the ranking in
  // which no pair differs significantly, preferring the tighter run when two are as long.
  const tied = (run) => run.every((a) => run.every((b) => Math.abs(a.income - b.income) <= Math.hypot(a.moe90, b.moe90)));
  const spreadOf = (run) => Math.max(...run.map((r) => r.income)) - Math.min(...run.map((r) => r.income));
  let tie = [];
  for (let i = 0; i < small.length; i++) {
    for (let j = i + 1; j <= small.length; j++) {
      const run = small.slice(i, j);
      if (tied(run) && (run.length > tie.length || (run.length === tie.length && spreadOf(run) < spreadOf(tie)))) tie = run;
    }
  }
  check(tie.length >= 3, "at least three of the smallest states are statistical ties");
  const spread = spreadOf(tie);
  const boroughs = ACS.filter((r) => r.kind === "nyc-borough").sort((x, y) => x.income - y.income);
  const widest = boroughs.reduce((p, r) => (r.moe90 > p.moe90 ? r : p));
  const largest = boroughs.reduce((p, r) => (r.population > p.population ? r : p));
  check(widest === boroughs.reduce((p, r) => (r.population < p.population ? r : p)), "the least populous borough has the widest margin");
  const names = tie.map((r) => r.name).reverse();
  return {
    states: list(small.map((r) => r.name)),
    stateValues: list(small.map((r) => thousands(r.income))),
    stateMoe: list(small.map((r) => thousands(r.moe90))),
    tie: names.slice(0, -1).join(", ") + " and " + names[names.length - 1],
    tieCount: ["", "", "", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"][tie.length],
    spread: grouped(spread),
    tieMoe: grouped(Math.min(...tie.map((r) => r.moe90))),
    boroughs: list(boroughs.map((r) => r.name)),
    boroughValues: list(boroughs.map((r) => thousands(r.income))),
    boroughMoe: list(boroughs.map((r) => thousands(r.moe90))),
    widest: widest.name, widestMoe: grouped(widest.moe90),
    largest: largest.name, largestMoe: grouped(largest.moe90),
    ratio: r1(widest.moe90 / largest.moe90),
  };
})();

// ---------------------------------------------------------------------------------------------
// CO2 at Mauna Loa (NOAA GML): every fifth year for the fitted curve; decade-average growth.
// ---------------------------------------------------------------------------------------------
export const co2 = (() => {
  const first = CO2[0].year, last = CO2[CO2.length - 1].year;
  check(CO2.length === last - first + 1, "co2-mauna-loa.csv has one row per year");
  const ppm = (y) => CO2[y - first].ppm;
  const fifth = range(0, Math.floor((last - first) / 5)).map((i) => first + 5 * i);
  // Average annual rise over each full decade, first to last annual mean.
  const decades = range(0, Math.floor((last - first) / 10) - 1).map((i) => first + 10 * i);
  const rates = decades.map((d) => (ppm(d + 10) - ppm(d)) / 10);
  check(rates.every((r) => r <= rates[rates.length - 1]), "the latest decade has the fastest rise");
  return {
    years: list(fifth), values: list(fifth.map((y) => r1(ppm(y)))),
    decades: list(decades.map((d) => `${d}–${String(d + 10).slice(2)}`)),
    rates: list(rates.map((r) => r.toFixed(2))),
    firstRate: rates[0].toFixed(1), lastRate: rates[rates.length - 1].toFixed(1),
    firstDecade: `${decades[0]}–${String(decades[0] + 10).slice(2)}`,
    lastDecade: `${decades[decades.length - 1]}–${String(decades[decades.length - 1] + 10).slice(2)}`,
    speedup: r1(rates[rates.length - 1] / rates[0]),
    first, last, start: ppm(first).toFixed(0), end: ppm(last).toFixed(0),
  };
})();

// ---------------------------------------------------------------------------------------------
// Tables: the ten largest producers, the UK by source group, and wind and solar by market.
// ---------------------------------------------------------------------------------------------
const PRODUCERS = ["China", "United States", "India", "Russia", "Japan", "Brazil", "Canada", "South Korea", "France", "Germany"];
export const producers = (() => {
  const w = at("World", YEAR), wBase = at("World", BASE);
  const rows = PRODUCERS.map((a) => at(a, YEAR)).sort((x, y) => y.total - x.total);
  const row = (name, r, base) => ({
    name, twh: grouped(r.total), share: share(r.total, w).toFixed(1), growth: signed(change(r.total, base.total)),
    fossil: share(fossil(r), r).toFixed(1), ws: share(windSolar(r), r).toFixed(1),
  });
  const top = SOURCES.concat(["total"]).reduce((o, k) => ({ ...o, [k]: sum(rows.map((r) => r[k])) }), {});
  const topBase = { total: sum(PRODUCERS.map((a) => at(a, BASE).total)) };
  return {
    rows: rows.map((r) => row(short(r.area), r, at(r.area, BASE))),
    top: row("Ten largest", top, topBase),
    world: row("World", w, wBase),
    first: short(rows[0].area), second: short(rows[1].area), third: short(rows[2].area),
    ratio12: r1(rows[0].total / rows[1].total), ratio23: r1(rows[1].total / rows[2].total),
    topShare: r0(share(top.total, w)),
    // The six largest for the table-against-chart slide: the table lists the largest first, the bar
    // chart lists it last so that it draws at the top.
    six: rows.slice(0, 6).map((r) => ({ name: short(r.area), twh: grouped(r.total), value: r0(r.total) })),
  };
})();
export const sixUp = { categories: list(producers.six.slice().reverse().map((r) => r.name)), values: list(producers.six.slice().reverse().map((r) => r.value)) };

export const ukGroups = (() => {
  const a = at("United Kingdom", YEAR - 15), z = at("United Kingdom", YEAR);
  const line = (label, k) => ({ label, then: a[k].toFixed(1), now: z[k].toFixed(1) });
  return {
    from: a.year, to: z.year,
    fossil: [line("Coal", "coal"), line("Gas", "gas"), line("Other fossil", "other_fossil")],
    clean: [line("Nuclear", "nuclear"), line("Wind", "wind"), line("Bioenergy", "bioenergy"), line("Solar", "solar"), line("Hydro", "hydro")],
    total: { then: a.total.toFixed(1), now: z.total.toFixed(1) },
  };
})();
check(Math.abs(sum(ukGroups.fossil.concat(ukGroups.clean).map((l) => +l.now)) - +ukGroups.total.now) < 0.3, "the UK source lines add up to the total");

const TREND_AREAS = ["Germany", "United Kingdom", "EU", "Brazil", "China", "World", "United States", "India", "France", "Japan", "Canada", "South Korea"];
export const trend = (() => {
  const years = range(BASE, YEAR);
  const rows = TREND_AREAS.map((a) => {
    const values = years.map((y) => share(windSolar(at(a, y)), at(a, y)));
    return { area: a, name: short(a), share: values[values.length - 1], now: values[values.length - 1].toFixed(1),
             points: values.map(r1).join(","), rise: signed(values[values.length - 1] - values[0]) };
  }).sort((x, y) => y.share - x.share);
  const world = rows.find((r) => r.area === "World");
  return { rows, leader: rows[0], ratio: r1(rows[0].share / world.share), count: rows.length - 1 };
})();
