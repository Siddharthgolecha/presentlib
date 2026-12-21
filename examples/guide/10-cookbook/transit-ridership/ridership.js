// London ridership report: build-time figures for deck.html.
// Runs once in presentlib's script sandbox while the deck compiles. data/journeys.csv holds TfL's
// journeys by mode for each four-week reporting period, in millions, as published. Every figure,
// chart series, table row and exception on the slides is derived here, so a refreshed CSV rebuilds
// the whole report. The headlines in deck.html are editorial: read them again after a refresh.

const ROWS = loadCSV("data/journeys.csv");

// Modes in a fixed order. Each keeps one colour token (set in styles.css) on every slide.
const MODES = [
  { key: "bus", name: "Bus", color: "bus" },
  { key: "underground", name: "Underground", color: "underground" },
  { key: "elizabeth", name: "Elizabeth line", color: "elizabeth" },
  { key: "overground", name: "Overground", color: "overground" },
  { key: "dlr", name: "DLR", color: "dlr" },
  { key: "tram", name: "Tram", color: "tram" },
  { key: "cable_car", name: "Cable car", color: "cable-car" },
];
const mode = (key) => MODES.find((m) => m.key === key);

// ---------------------------------------------------------------------------------------------
// Reconcile first. The build stops with a message if the file does not add up.
// ---------------------------------------------------------------------------------------------
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
function check(ok, what) {
  if (!ok) throw new Error("data/journeys.csv does not reconcile: " + what);
}
const DAY = 86400000;
const time = (iso) => Date.parse(iso + "T00:00:00Z");
const fy = (y) => y + "/" + String(y + 1).slice(2);                       // 2026 -> "2026/27"
const name = (r) => "period " + r.period + " of " + fy(r.year);           // "period 8 of 2026/27"
const tag = (r) => "P" + r.period + " " + fy(r.year).slice(2);            // "P8 26/27"

ROWS.forEach((r, i) => {
  const at = name(r);
  MODES.forEach((m) => check(typeof r[m.key] === "number" && r[m.key] >= 0, at + " has a number for " + m.name));
  check((time(r.end) - time(r.start)) / DAY + 1 === r.days, at + " has as many days as its dates");
  if (i === 0) {
    check(r.period === 1 && r.start === r.year + "-04-01", "the file starts on 1 April, in period 1");
    return;
  }
  const p = ROWS[i - 1];
  check(time(r.start) - time(p.end) === DAY, at + " starts the day after " + name(p) + " ends");
  check(r.period === p.period % 13 + 1 && r.year === p.year + (p.period === 13 ? 1 : 0), at + " follows " + name(p));
});
// A complete financial year is 13 periods from 1 April to 31 March.
ROWS.filter((r) => r.period === 13).forEach((last) => {
  const year = ROWS.filter((r) => r.year === last.year);
  check(last.end === last.year + 1 + "-03-31", fy(last.year) + " ends on 31 March");
  check(sum(year.map((r) => r.days)) === (time(last.year + 1 + "-04-01") - time(last.year + "-04-01")) / DAY,
    fy(last.year) + " periods cover every day of the year");
});

const BY = {};
ROWS.forEach((r) => { BY[r.year + "-" + r.period] = r; });
const row = (year, period) => BY[year + "-" + period];

// The baseline is the same period of 2019/20, the last full year before the pandemic. Period 13 of
// 2019/20 (March 2020) ran into the first lockdown, so period 13 is compared with 2018/19.
const BASE_YEAR = 2019;
const baseOf = (r) => row(r.period === 13 ? BASE_YEAR - 1 : BASE_YEAR, r.period);
const priorOf = (r) => row(r.year - 1, r.period);

const NOW = ROWS[ROWS.length - 1];
const PRIOR = priorOf(NOW);
const BASE = baseOf(NOW);
const LAST13 = ROWS.slice(-13);
const LAST39 = ROWS.slice(-39);
check(PRIOR && BASE, name(NOW) + " has the same period a year earlier and in " + fy(BASE_YEAR));
LAST39.forEach((r) => check(baseOf(r) && priorOf(r), name(r) + " has a baseline and a year-earlier period"));

// ---------------------------------------------------------------------------------------------
// Series. A mode, all modes, or all modes without the Elizabeth line, which TfL Rail became in
// May 2022 when its central section opened, so it has no like-for-like 2019 level.
// Journeys are in millions per period; a day is journeys over the days in the period, because
// periods 1 and 13 vary in length.
// ---------------------------------------------------------------------------------------------
MODES.forEach((m) => { m.value = (r) => r[m.key]; });
const ALL = { key: "all", name: "All modes", color: "network", value: (r) => sum(MODES.map((m) => r[m.key])) };
const LIKE = { key: "like", name: "Without the Elizabeth line", color: "like", value: (r) => ALL.value(r) - r.elizabeth };
const daily = (s, r) => s.value(r) / r.days * 1000;                      // thousand journeys a day
const ofBase = (s, r) => daily(s, r) / daily(s, baseOf(r)) * 100;        // % of the 2019/20 level
const vsPrior = (s, r) => (daily(s, r) / daily(s, priorOf(r)) - 1) * 100; // % change on a year earlier

// Number formats. Text uses a real minus sign.
const minus = (x) => (x < 0 ? "−" : "");
const comma = (x) => minus(x) + String(Math.round(Math.abs(x))).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
const signed = (x, d = 1) => (x < 0 ? "−" : "+") + Math.abs(x).toFixed(d) + "%";
const m1 = (x) => x.toFixed(1);
// Journeys a day in prose: millions from a million up, otherwise to the nearest thousand.
const perDay = (k) => (Math.abs(k) >= 1000 ? (Math.abs(k) / 1000).toFixed(2) + "m" : comma(Math.round(Math.abs(k)) * 1000));
const shareText = (x) => (x < 0.1 ? "under 0.1%" : x.toFixed(1) + "%");
const WORDS = ["no", "one", "two", "three", "four", "five", "six", "seven"];
const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September",
  "October", "November", "December"];
const longDate = (iso, year = true) => {
  const d = new Date(time(iso));
  return d.getUTCDate() + " " + MONTHS[d.getUTCMonth()] + (year ? " " + d.getUTCFullYear() : "");
};
const PERIOD = {
  name: name(NOW), Name: cap(name(NOW)), tag: tag(NOW), number: NOW.period, year: fy(NOW.year), days: NOW.days,
  dates: longDate(NOW.start, NOW.start.slice(0, 4) !== NOW.end.slice(0, 4)) + " to " + longDate(NOW.end),
  // The baseline year names the comparison; base is the period actually used (2018/19 for period 13).
  prior: name(PRIOR), base: name(BASE), baseYear: fy(BASE_YEAR), baseUsed: fy(BASE.year),
};
const SOURCE = "Source: Transport for London, Public Transport Journeys by Type of Transport (London Datastore), " +
  "data to " + longDate(NOW.end) + ". Contains public sector information licensed under the Open Government Licence v2.0.";
const DISCLAIMER = "Independent example built with presentlib from TfL open data. Not official TfL material; not affiliated with or endorsed by Transport for London.";

// ---------------------------------------------------------------------------------------------
// Exceptions. A mode is flagged when its journeys a day move by more than LIMIT% from the same
// period a year earlier. Over the previous 26 periods, all modes together moved by at most BAND%,
// so a move beyond LIMIT in one mode is outside the network's own range and needs a reason before
// the report goes out. A mode with fewer than MIN_JOURNEYS million journeys is not flagged: TfL
// now publishes to the nearest 0.1 million, so rounding alone can move it by 10%.
// ---------------------------------------------------------------------------------------------
const LIMIT = 10;
const WATCH_FROM = 5;
const MIN_JOURNEYS = 0.5;
const bandRows = ROWS.slice(-27, -1);
const bandRow = bandRows.reduce((a, b) => (Math.abs(vsPrior(ALL, b)) > Math.abs(vsPrior(ALL, a)) ? b : a));
const BAND = { value: Math.abs(vsPrior(ALL, bandRow)), at: name(bandRow), count: bandRows.length };
BAND.pct = BAND.value.toFixed(1);
// The reason holds only while the network's own range stays inside the limit.
BAND.reason = BAND.value < LIMIT
  ? "A move past " + LIMIT + "% in one mode is outside that range."
  : "That is past the limit too, so check the limit before relying on it.";

const STATUS = {
  fell: { label: "Fell", fill: "red", ink: "white" },
  rose: { label: "Rose", fill: "green", ink: "white" },
  within: { label: "Within ±" + LIMIT + "%", fill: "background", ink: "muted" },
  small: { label: "Under " + MIN_JOURNEYS + "m", fill: "background", ink: "muted" },
};
function statusOf(m) {
  if (m.value(NOW) < MIN_JOURNEYS) return STATUS.small;
  const change = vsPrior(m, NOW);
  if (change < -LIMIT) return STATUS.fell;
  if (change > LIMIT) return STATUS.rose;
  return STATUS.within;
}
// "The lowest since ...": the last earlier period with as few (or as many) journeys a day. It is
// only news when that period is more than a year back, so a nearer one gives an empty string.
function since(m, fell) {
  const now = daily(m, NOW), word = fell ? "lowest" : "highest";
  for (let i = ROWS.length - 2; i >= 0; i--) {
    const v = daily(m, ROWS[i]);
    if (fell ? v <= now : v >= now) return ROWS.length - 1 - i > 13 ? "the " + word + " since " + name(ROWS[i]) : "";
  }
  return "the " + word + " in this file, which starts in " + fy(ROWS[0].year);
}
// A move can be a rebound: the period a year earlier may itself have been past the limit the other way.
function rebound(m, change) {
  const before = vsPrior(m, PRIOR);
  return Math.sign(before) !== Math.sign(change) && Math.abs(before) > LIMIT
    ? cap(PERIOD.prior) + " was itself " + Math.abs(before).toFixed(1) + "% " + (before < 0 ? "below" : "above") + " the year before it."
    : "";
}

// ---------------------------------------------------------------------------------------------
// One record per mode for the latest period, used by every slide.
// ---------------------------------------------------------------------------------------------
const total = ALL.value(NOW);
function record(s) {
  const status = s === ALL || s === LIKE ? STATUS.within : statusOf(s);
  const change = vsPrior(s, NOW);
  return {
    key: s.key, name: s.name, color: s.color, status,
    journeys: m1(s.value(NOW)), daily: comma(daily(s, NOW)), prior: comma(daily(s, PRIOR)), base: comma(daily(s, BASE)),
    day: perDay(daily(s, NOW)), dayPrior: perDay(daily(s, PRIOR)),
    share: shareText(s.value(NOW) / total * 100), shareValue: s.value(NOW) / total * 100,
    change: signed(change), changeValue: change, index: Math.round(ofBase(s, NOW)),
    times: (daily(s, NOW) / daily(s, BASE)).toFixed(1),
    flagged: status === STATUS.fell || status === STATUS.rose,
    chip: status.label + " " + Math.abs(change).toFixed(0) + "%",
    spark: LAST13.map((r) => Math.round(daily(s, r))).join(", "),
  };
}
const R = {};
[...MODES, ALL, LIKE].forEach((s) => { R[s.key] = record(s); });
const MODE_ROWS = MODES.map((m) => R[m.key]);
const EXCEPTIONS = MODE_ROWS.filter((r) => r.flagged).map((r) => {
  const m = mode(r.key), fell = r.changeValue < 0;
  return Object.assign({}, r, {
    since: since(m, fell), rebound: rebound(m, r.changeValue),
    recent: ROWS.slice(-26).map((x) => Math.round(daily(m, x))).join(", "),
    recentTags: ROWS.slice(-26).map(tag).join(", "),
  });
});
const WATCH = MODE_ROWS.filter((r) => !r.flagged && r.status !== STATUS.small && Math.abs(r.changeValue) > WATCH_FROM);
check(Math.abs(sum(MODE_ROWS.map((r) => r.shareValue)) - 100) < 1e-9, "mode shares add up to 100%");
// The modes large enough to flag, and how often each passed the limit in the last 13 periods.
const MAIN = MODE_ROWS.filter((r) => r.status !== STATUS.small);
const HISTORY = MAIN.map((r) => {
  const m = mode(r.key), past = LAST13.filter((x) => Math.abs(vsPrior(m, x)) > LIMIT);
  return { name: r.name, count: past.length };
});
const mostFlagged = HISTORY.reduce((a, b) => (b.count > a.count ? b : a));

// ---------------------------------------------------------------------------------------------
// 1 Summary: headline figures, the year to date and a to-scale bar of journeys by mode.
// ---------------------------------------------------------------------------------------------
const ytdRows = (year) => ROWS.filter((r) => r.year === year && r.period <= NOW.period);
const ytd = (rows, s) => sum(rows.map((r) => s.value(r)));
const ytdDaily = (rows, s) => ytd(rows, s) / sum(rows.map((r) => r.days)) * 1000;
const YTD_NOW = ytdRows(NOW.year), YTD_PRIOR = ytdRows(NOW.year - 1), YTD_BASE = YTD_NOW.map(baseOf);
check(YTD_NOW.length === NOW.period && YTD_PRIOR.length === NOW.period && YTD_BASE.every(Boolean), "the year to date has every period");
check(Math.abs(sum(MODES.map((m) => ytd(YTD_NOW, m))) - ytd(YTD_NOW, ALL)) < 1e-9, "modes add up to the year-to-date total");
const YTD = {
  journeys: comma(ytd(YTD_NOW, ALL)),
  change: signed((ytdDaily(YTD_NOW, ALL) / ytdDaily(YTD_PRIOR, ALL) - 1) * 100),
  index: Math.round(ytdDaily(YTD_NOW, ALL) / ytdDaily(YTD_BASE, ALL) * 100),
};
// The bar is to scale: each segment's flex grow is its share. Segments too narrow for a label are
// named in a key below the bar instead.
const SHARE_BAR = {
  segs: MODE_ROWS.map((r) => ({ r, inside: r.shareValue >= 7 })),
  outside: MODE_ROWS.filter((r) => r.shareValue < 7).map((r) => ({ r })),
};

// ---------------------------------------------------------------------------------------------
// 2 Against the baseline: the last 39 periods as a share of the same period in 2019/20.
// ---------------------------------------------------------------------------------------------
const idx = (s, rows = LAST39) => rows.map((r) => ofBase(s, r));
const mean = (xs) => sum(xs) / xs.length;
const TREND = {
  tags: LAST39.map(tag).join(", "),
  all: idx(ALL).map((v) => v.toFixed(1)).join(", "),
  like: idx(LIKE).map((v) => v.toFixed(1)).join(", "),
  lo: Math.floor(Math.min(...idx(ALL))), hi: Math.ceil(Math.max(...idx(ALL))),
  likeLo: Math.floor(Math.min(...idx(LIKE))), likeHi: Math.ceil(Math.max(...idx(LIKE))),
  from: name(LAST39[0]),
  above90: idx(ALL).filter((v) => v >= 90).length,
  best: name(LAST39[idx(ALL).indexOf(Math.max(...idx(ALL)))]),
  bestPct: Math.max(...idx(ALL)).toFixed(1),
  last: LAST39.length - 1,
  // The mean of the last 13 periods against the 13 before them.
  recent: Math.round(mean(idx(ALL, LAST13))), before: Math.round(mean(idx(ALL, ROWS.slice(-26, -13)))),
  idx13: idx(ALL, LAST13).map((v) => v.toFixed(1)).join(", "),
  // Journeys a day over the last 13 periods, against the same periods of the baseline year.
  daily13: LAST13.map((r) => Math.round(daily(ALL, r))).join(", "),
  base13: LAST13.map((r) => Math.round(daily(ALL, baseOf(r)))).join(", "),
  max13: Math.ceil(Math.max(...LAST13.map((r) => daily(ALL, baseOf(r))), ...LAST13.map((r) => daily(ALL, r))) / 2000) * 2000,
};

// ---------------------------------------------------------------------------------------------
// 3 Small multiples: journeys a day by mode, last 13 periods, against the baseline year. The cable
// car is in every total but has no panel: at 0.1m a period its changes are rounding.
// ---------------------------------------------------------------------------------------------
const PANELS = MAIN.map((r) => {
  const m = mode(r.key);
  return Object.assign({}, r, {
    now13: LAST13.map((x) => Math.round(daily(m, x))).join(", "),
    base13: LAST13.map((x) => Math.round(daily(m, baseOf(x)))).join(", "),
    vsBase: m.key === "elizabeth" ? r.times + "× TfL Rail" : r.index + "% of " + PERIOD.baseYear,
  });
});
const PERIODS13 = LAST13.map((r) => r.period).join(", ");
const SPAN13 = name(LAST13[0]) + " to " + PERIOD.name;

// ---------------------------------------------------------------------------------------------
// 4 Bridge: the change in journeys a day from the baseline period to now, by mode. The tram and
// the cable car share a step. Every mode is in exactly one step, so the steps add up to the change.
// ---------------------------------------------------------------------------------------------
const STEPS = [
  { label: "Bus", keys: ["bus"] }, { label: "Underground", keys: ["underground"] },
  { label: "Elizabeth line", keys: ["elizabeth"] }, { label: "Overground", keys: ["overground"] },
  { label: "DLR", keys: ["dlr"] }, { label: "Tram and cable car", prose: "tram and cable car", keys: ["tram", "cable_car"] },
];
const stepKeys = STEPS.flatMap((s) => s.keys);
check(stepKeys.length === MODES.length && MODES.every((m) => stepKeys.includes(m.key)), "every mode is in one bridge step");
const BRIDGE = (() => {
  const items = STEPS.map((s) => ({ label: s.label, prose: s.prose || s.label,
    value: sum(s.keys.map((k) => daily(mode(k), NOW) - daily(mode(k), BASE))) }));
  const start = daily(ALL, BASE), end = daily(ALL, NOW), net = end - start;
  check(Math.abs(start + sum(items.map((i) => i.value)) - end) < 1e-6, "the bridge steps add up to the change in journeys a day");
  const [bus, underground, elizabeth] = items;
  return {
    start: start.toFixed(1), end: end.toFixed(1), items: items.map((i) => ({ label: i.label, value: i.value.toFixed(1) })),
    net: perDay(net), busLoss: perDay(bus.value), busShare: Math.round(bus.value / net * 100),
    // A bus loss larger than the net fall would be more than 100% "of the fall": say it differently.
    busHeadline: bus.value / net <= 1
      ? "Buses account for " + Math.round(bus.value / net * 100) + "% of the " + perDay(net) + " fewer journeys a day than in " + PERIOD.baseYear
      : "Buses carry " + perDay(bus.value) + " fewer journeys a day than in " + PERIOD.baseYear + ", more than the net fall of " + perDay(net) + " on all modes",
    busFinding: bus.value / net <= 1 ? "Buses: " + Math.round(bus.value / net * 100) + "% of the fall" : "Buses: more than the fall",
    elizabethGain: perDay(elizabeth.value), undergroundLoss: perDay(underground.value),
    // The lead sentence: the two rail steps, then every other step with its sign.
    rail: elizabeth.value > 0 && underground.value < 0
      ? "The Elizabeth line's " + perDay(elizabeth.value) + " extra journeys a day " +
        (elizabeth.value >= -underground.value ? "more than make up" : "make up part of") +
        " the Underground's fall of " + perDay(underground.value) + "."
      : "The Elizabeth line " + (elizabeth.value < 0 ? "loses " : "gains ") + perDay(elizabeth.value) +
        " journeys a day and the Underground " + (underground.value < 0 ? "loses " : "gains ") + perDay(underground.value) + ".",
    rest: items.slice(3).map((i) => i.prose + " " + minus(i.value) + (i.value < 0 ? "" : "+") + perDay(i.value)).join(", "),
  };
})();
// Shares of journeys, then and now, for the 100% stacked bar. A label shows on a share of 4% or more.
const SHARES = MODES.map((m) => {
  const v = [m.value(BASE) / ALL.value(BASE) * 100, m.value(NOW) / ALL.value(NOW) * 100];
  return { name: m.name, color: m.color, values: v.map((x) => x.toFixed(1)).join(", "),
    points: v.map((x, i) => (x >= 4 ? i : -1)).filter((i) => i >= 0).join(", ") };
});

// ---------------------------------------------------------------------------------------------
// 5 Table and 6 exceptions: headlines, and the change chart in two series, so a mode past the
// limit is drawn in the exception colour and every other mode in grey.
// ---------------------------------------------------------------------------------------------
const below = MAIN.filter((r) => r.index < 100);
const fallen = MAIN.reduce((a, b) => (b.changeValue < a.changeValue ? b : a));
const TABLE = {
  below: cap(WORDS[below.length] || String(below.length)), main: WORDS[MAIN.length] || String(MAIN.length),
  fallen: fallen.name, fall: Math.abs(fallen.changeValue).toFixed(0),
};
// Two series with a zero where the other has the value, so each column takes one colour.
const changes = MAIN.map((r) => r.changeValue);
const CHANGE = {
  names: MAIN.map((r) => r.name).join(", "),
  within: MAIN.map((r) => (r.flagged ? 0 : r.changeValue).toFixed(1)).join(", "),
  past: MAIN.map((r) => (r.flagged ? r.changeValue : 0).toFixed(1)).join(", "),
  pastPoints: MAIN.map((r, i) => (r.flagged ? i : -1)).filter((i) => i >= 0).join(", "),
  min: Math.floor((Math.min(...changes, -LIMIT) - 5) / 10) * 10,
  max: Math.ceil((Math.max(...changes, LIMIT) + 5) / 10) * 10,
};
const exceptionList = EXCEPTIONS.map((e) => e.name + " " + e.change).join(", ");
const EXCEPTION_TITLE = EXCEPTIONS.length === 1
  ? EXCEPTIONS[0].name + " journeys " + (EXCEPTIONS[0].changeValue < 0 ? "fell" : "rose") + " " +
    Math.abs(EXCEPTIONS[0].changeValue).toFixed(0) + "% on a year earlier, the only mode past the ±" + LIMIT + "% limit"
  : cap(WORDS[EXCEPTIONS.length] || String(EXCEPTIONS.length)) + " modes moved past the ±" + LIMIT + "% limit on a year earlier: " + exceptionList;

const NOTES = {
  summary: "All modes carried " + m1(total) + " million journeys in " + PERIOD.name + ", " + R.all.index +
    "% of the same period in " + PERIOD.baseYear + " and " + R.all.change + " a day on a year earlier. " +
    (EXCEPTIONS.length ? "Exceptions: " + exceptionList + "." : "No mode moved by more than " + LIMIT + "% on a year earlier."),
  exceptions: EXCEPTIONS.length
    ? EXCEPTIONS.map((e) => e.name + ": " + e.day + " journeys a day against " + e.dayPrior + " a year earlier" + (e.since ? ", " + e.since : "") + ". " + e.rebound).join(" ").trim()
    : "No exceptions this period.",
};
