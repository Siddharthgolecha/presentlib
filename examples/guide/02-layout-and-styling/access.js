// Figures for deck.html. data/access.csv holds World Bank indicators (World Development
// Indicators, via Our World in Data) for the World and the seven World Bank regions; fetch_data.py
// regenerates it. Every number and bar on the slides is computed here.

const ROWS = loadCSV("data/access.csv");
const WORLD = "World";
const FOCUS = "Sub-Saharan Africa (WB)";
// World Bank regions in the publisher's (alphabetical) order, with the names the slides use.
const REGIONS = {
  "East Asia and Pacific (WB)": "East Asia & Pacific",
  "Europe and Central Asia (WB)": "Europe & Central Asia",
  "Latin America and Caribbean (WB)": "Latin America & Caribbean",
  "Middle East, North Africa, Afghanistan and Pakistan (WB)": "Middle East & N. Africa*",
  "North America (WB)": "North America",
  "South Asia (WB)": "South Asia",
  "Sub-Saharan Africa (WB)": "Sub-Saharan Africa",
};
const ENTITIES = [WORLD].concat(Object.keys(REGIONS));
const BASE_YEAR = 2012;

function check(ok, what) {
  if (!ok) throw new Error("data/access.csv does not reconcile: " + what);
}
const BY_KEY = {};
ROWS.forEach((r) => (BY_KEY[r.entity + "|" + r.year] = r));
const row = (entity, year) => BY_KEY[entity + "|" + year];
const has = (entity, year, col) => typeof (row(entity, year) || {})[col] === "number";
const YEARS = ROWS.filter((r) => r.entity === WORLD).map((r) => r.year);
// The latest year in which every entity has a value.
const latestYear = (col) => Math.max(...YEARS.filter((y) => ENTITIES.every((e) => has(e, y, col))));

const E = latestYear("electricity");
const I = latestYear("internet");
["electricity", "electricity_urban", "electricity_rural", "without_electricity"].forEach((col) => {
  check(latestYear(col) === E, col + " ends in " + E);
  ENTITIES.forEach((e) => check(has(e, BASE_YEAR, col), e + " has " + col + " in " + BASE_YEAR));
});
ENTITIES.forEach((e) => {
  const r = row(e, E);
  check(r.electricity >= Math.min(r.electricity_urban, r.electricity_rural) - 0.01 &&
    r.electricity <= Math.max(r.electricity_urban, r.electricity_rural) + 0.01, e + " total lies between urban and rural");
  check([r.electricity, r.electricity_urban, r.electricity_rural, row(e, I).internet].every((v) => v >= 0 && v <= 100), e + " shares are 0-100");
});
// The seven regions cover every country, so their people without electricity add up to the
// World figure, within the rounding of the regional aggregates.
[BASE_YEAR, E].forEach((y) => {
  const regional = Object.keys(REGIONS).reduce((a, e) => a + row(e, y).without_electricity, 0);
  check(Math.abs(regional / row(WORLD, y).without_electricity - 1) < 0.005, "regions add up to the World in " + y);
});

// ---------------------------------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------------------------------
const pct = (v) => v.toFixed(1) + "%";
const pts = (a, b) => (a - b >= 0 ? "+" : "−") + Math.abs(a - b).toFixed(1) + " pts";
const millions = (n) => Math.round(n / 1e6).toLocaleString("en-US");
const share = (part, whole) => Math.round((part / whole) * 100) + "%";

function entity(e) {
  const now = row(e, E), base = row(e, BASE_YEAR), net = row(e, I), netBase = row(e, BASE_YEAR);
  return {
    entity: e, name: REGIONS[e] || "World", focus: e === FOCUS, fill: e === FOCUS ? "focus" : "others",
    electricity: now.electricity, urban: now.electricity_urban, rural: now.electricity_rural,
    without: now.without_electricity, internet: net.internet,
    electricityBase: base.electricity, ruralBase: base.electricity_rural, withoutBase: base.without_electricity,
    internetBase: netBase.internet,
  };
}
const world = entity(WORLD);
const regions = Object.keys(REGIONS).map(entity);
const focus = regions.find((r) => r.focus);
const ranked = (key) => regions.slice().sort((a, b) => b[key] - a[key]);
const maxWithout = Math.max(...regions.map((r) => r.without));

// One row of a bar list: a name, a bar as a share of the track and a value.
const bars = (key, format, scale) => ranked(key).map((r) => ({
  name: r.name, fill: r.fill, width: ((r[key] / scale) * 100).toFixed(1) + "%", value: format(r[key]),
}));

// ---------------------------------------------------------------------------------------------
// Slide 1: flex-wrap chips and an order-ranked list
// ---------------------------------------------------------------------------------------------
const regionNames = regions.map((r) => r.name);
// Source order stays alphabetical; CSS `order` places each row by its internet rank.
const internetRank = ranked("internet");
const byName = regions.map((r) => ({
  name: r.name, fill: r.fill, value: pct(r.internet), width: r.internet.toFixed(1) + "%",
  order: internetRank.indexOf(r) + 1,
}));

// ---------------------------------------------------------------------------------------------
// Slide 3: the dashboard
// ---------------------------------------------------------------------------------------------
const dashboardTitle = `${share(focus.without, world.without)} of people without electricity live in Sub-Saharan Africa`;
const worldStats = [
  { value: pct(world.electricity), label: `had electricity in ${E}`,
    change: `${pts(world.electricity, world.electricityBase)} since ${BASE_YEAR}`, focus: pct(focus.electricity) },
  { value: pct(world.rural), label: `of rural people had electricity`,
    change: `${pts(world.rural, world.ruralBase)} since ${BASE_YEAR}`, focus: pct(focus.rural) },
  { value: pct(world.internet), label: `used the internet in ${I}`,
    change: `${pts(world.internet, world.internetBase)} since ${BASE_YEAR}`, focus: pct(focus.internet) },
  { value: millions(world.without) + " million", label: `people had no electricity in ${E}`,
    change: `down from ${millions(world.withoutBase)} million in ${BASE_YEAR}`, focus: millions(focus.without) + " million" },
];
const electricityBars = bars("electricity", pct, 100);
const ruralBars = bars("rural", pct, 100);
const internetBars = bars("internet", pct, 100);
const withoutBars = bars("without", (n) => (n / 1e6).toFixed(1), maxWithout);
const SOURCE = `Source: World Bank, World Development Indicators (SDG 7.1.1 Electrification Dataset; ITU), via Our World in Data, CC BY 4.0. ` +
  `Retrieved 19 December 2026. *Includes Afghanistan and Pakistan.`;

// ---------------------------------------------------------------------------------------------
// Slide 4: pins on the Blue Marble
// ---------------------------------------------------------------------------------------------
const mena = regions.find((r) => r.entity.startsWith("Middle East"));
const pinned = [focus, mena].map((r) => ({
  name: r.name, electricity: pct(r.electricity), rural: pct(r.rural), internet: pct(r.internet),
  without: millions(r.without) + " million",
}));

// ---------------------------------------------------------------------------------------------
// Slide 5: frames that share one width
// ---------------------------------------------------------------------------------------------
const FRAME_W = 150;
const frames = [[16, 9], [4, 3], [1, 1]].map(([w, h]) => ({
  // Layout snaps boxes to whole points, so 150 x 9 / 16 = 84.375 is drawn 84 pt tall.
  cls: `ratio-${w}-${h}`, ratio: `${w} / ${h}`, height: String(Math.round((FRAME_W * h) / w)),
}));

// ---------------------------------------------------------------------------------------------
// Slide 6: styled facts
// ---------------------------------------------------------------------------------------------
const styled = {
  without: millions(world.without) + " million", withoutYear: E, withoutBase: millions(world.withoutBase) + " million",
  internet: pct(world.internet), internetYear: I, internetBase: pct(world.internetBase),
  focusRural: pct(focus.rural), focusUrban: pct(focus.urban), focusRuralBase: pct(focus.ruralBase),
  baseYear: BASE_YEAR,
};
// Two bars per card, as a share of the larger value.
const pair = (a, b, la, lb, fa, fb) => [
  { label: la, value: fa(a), width: ((a / Math.max(a, b)) * 100).toFixed(1) + "%" },
  { label: lb, value: fb(b), width: ((b / Math.max(a, b)) * 100).toFixed(1) + "%" },
];
const styledBars = {
  without: pair(world.withoutBase, world.without, String(BASE_YEAR), String(E), (n) => millions(n) + " M", (n) => millions(n) + " M"),
  internet: pair(world.internetBase, world.internet, String(BASE_YEAR), String(I), pct, pct),
  focus: pair(focus.rural, focus.urban, "Rural", "Urban", pct, pct),
};

// ---------------------------------------------------------------------------------------------
// Slide 7: five findings, the second one long
// ---------------------------------------------------------------------------------------------
const southAsia = regions.find((r) => r.entity === "South Asia (WB)");
const lowestInternet = ranked("internet").pop();
check(lowestInternet === focus, "Sub-Saharan Africa has the lowest internet use");
const findings = [
  `${millions(world.without)} million people had no electricity in ${E}, down from ${millions(world.withoutBase)} million in ${BASE_YEAR}.`,
  `${millions(focus.without)} million of them, ${share(focus.without, world.without)}, lived in Sub-Saharan Africa, where ` +
    `${pct(focus.rural)} of rural residents and ${pct(focus.urban)} of urban residents had access.`,
  `South Asia went from ${pct(southAsia.electricityBase)} access in ${BASE_YEAR} to ${pct(southAsia.electricity)} in ${E}.`,
  `${pct(world.internet)} of people used the internet in ${I}, up from ${pct(world.internetBase)} in ${BASE_YEAR}.`,
  `Sub-Saharan Africa had the lowest internet use of the seven regions, at ${pct(focus.internet)}.`,
];

// ---------------------------------------------------------------------------------------------
// Slide 8: urban and rural access, and rural access in Sub-Saharan Africa over time
// ---------------------------------------------------------------------------------------------
const ratio = focus.rural / focus.urban;
check(ratio < 0.5, "rural access in Sub-Saharan Africa is under half the urban rate");
const togetherTitle = `Rural Sub-Saharan Africa has less than half the urban access to electricity`;
const gaps = ranked("rural").map((r) => ({
  name: r.name, rural: r.rural.toFixed(1) + "%", urban: r.urban.toFixed(1) + "%",
  span: (r.urban - r.rural).toFixed(1) + "%", ruralText: pct(r.rural), urbanText: pct(r.urban),
}));
const RURAL_FIRST = 2000;
// A year without an estimate keeps its slot on the axis and draws no bar.
const ruralSeries = ROWS.filter((r) => r.entity === FOCUS && r.year >= RURAL_FIRST && r.year <= E).map((r) => ({
  year: r.year, value: has(FOCUS, r.year, "electricity_rural") ? r.electricity_rural : null,
  tick: r.year % 4 === 0 ? String(r.year) : "",
}));
ruralSeries.forEach((c) => (c.height = c.value === null ? "" : c.value.toFixed(1) + "%"));
// Tick labels sit under the centre of their year's column.
const ruralTicks = ruralSeries.map((c, i) => ({ label: c.tick, left: (((i + 0.5) / ruralSeries.length) * 100).toFixed(2) + "%" }))
  .filter((t) => t.label);
check(ruralSeries.length === E - RURAL_FIRST + 1, "a row for every year " + RURAL_FIRST + "-" + E);
const ruralFirst = ruralSeries[0], ruralLast = ruralSeries[ruralSeries.length - 1];
check(ruralFirst.value !== null && ruralLast.value !== null, "rural values for " + RURAL_FIRST + " and " + E);
const ruralMissing = ruralSeries.filter((c) => c.value === null).map((c) => c.year).join(", ");
const heroFigure = millions(focus.without) + " million";
const heroText = `people in Sub-Saharan Africa had no electricity in ${E}: ${share(focus.without, world.without)} of everyone without it`;
const ruralGain = `Rural access rose from ${pct(ruralFirst.value)} in ${RURAL_FIRST} to ${pct(ruralLast.value)} in ${E}`;
