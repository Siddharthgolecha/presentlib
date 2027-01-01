// Child survival in three languages: locale, number formats, checks and figures for deck.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles. deck-fr.html and deck-ar.html
// set LOCALE before they include deck.html; deck.html on its own builds the English edition.
// Every visible string comes from locales/<code>.json and every number from data/wdi.json.

const CODE = typeof LOCALE === "string" ? LOCALE : "en";
const LOCALES = { en: loadJSON("locales/en.json"), fr: loadJSON("locales/fr.json"), ar: loadJSON("locales/ar.json") };
if (!LOCALES[CODE]) throw new Error(`Unknown locale '${CODE}': expected one of ${Object.keys(LOCALES).join(", ")}`);
const L = LOCALES[CODE];
const D = loadJSON("data/wdi.json");

// ---------------------------------------------------------------------------------------------
// The translations must match the English file: the same keys, list lengths and placeholders.
// {Top}, {top} and {inTop} are forms of one region; {x#} is the bare number of a count {x}.
// ---------------------------------------------------------------------------------------------
const holes = (s) => (s.match(/\{[^}]+\}/g) || []).map((h) => h.slice(1, -1).replace(/#$/, "").replace(/^in(?=[A-Z])/, "").toLowerCase()).sort().join(",");
function sameShape(ref, other, path) {
  if (path === "counts" || path === "number" || path === "months") return;  // plural forms differ by language
  if (typeof ref !== typeof other || Array.isArray(ref) !== Array.isArray(other) || other === null && ref !== null) {
    throw new Error(`locales/${CODE}.json: ${path} is missing or has the wrong type`);
  }
  if (typeof ref === "string") {
    if (holes(ref) !== holes(other)) throw new Error(`locales/${CODE}.json: ${path} uses {${holes(other)}}, English uses {${holes(ref)}}`);
  } else if (Array.isArray(ref)) {
    if (ref.length !== other.length) throw new Error(`locales/${CODE}.json: ${path} has ${other.length} items, English has ${ref.length}`);
    ref.forEach((r, i) => sameShape(r, other[i], `${path}[${i}]`));
  } else if (ref && typeof ref === "object") {
    Object.keys(ref).forEach((k) => sameShape(ref[k], other[k], path ? `${path}.${k}` : k));
  }
}
sameShape(LOCALES.en, L, "");
const strings = (v) => typeof v === "string" ? [v] : Array.isArray(v) ? v.flatMap(strings) : v && typeof v === "object" ? Object.values(v).flatMap(strings) : [];
// Noto Sans Arabic has no Latin letters and none of these marks, so the Arabic text must not use them.
// Latin text that every edition shares, like the licence code, is set in the deck with class="latin".
if (CODE === "ar") {
  const { code, lang, dir, ...text } = L;   // the language tags are attributes, not text
  strings(text).forEach((s) => {
    const bad = s.replace(/\{[^}]+\}/g, "").match(/[A-Za-z()[\]+/*–—−·×%…•]/);
    if (bad) throw new Error(`locales/ar.json: '${bad[0]}' is not in Noto Sans Arabic: ${s}`);
  });
}
// French spacing: a no-break space before : and a narrow one before ; ! ? and %, never a plain space.
if (CODE === "fr") {
  strings(L).forEach((s) => {
    if (/ [:;!?%»]|« /.test(s)) throw new Error(`locales/fr.json: a plain space before punctuation: ${s}`);
    if (/'/.test(s)) throw new Error(`locales/fr.json: use ’ for the apostrophe: ${s}`);
  });
}

// ---------------------------------------------------------------------------------------------
// Formatting. QuickJS has no Intl, and toLocaleString knows English, Indian, German and French
// conventions only. So every edition formats numbers here from its locale file, and the English
// and French results are checked against the built-in toLocaleString. Arabic uses Western digits,
// as PowerPoint's chart labels do, and an Arabic letter mark before each percentage so that the
// sign follows the number in reading order wherever it stands.
// ---------------------------------------------------------------------------------------------
const NF = L.number;
function num(x, d = 0) {
  if (!Number.isFinite(x)) throw new Error(`cannot format ${x}`);
  const [int, frac] = Math.abs(x).toFixed(d).split(".");
  const grouped = int.length > 3 ? int.replace(/\B(?=(\d{3})+$)/g, NF.group) : int;
  const negative = x < 0 && /[1-9]/.test(int + (frac || ""));   // no sign on a value that rounds to zero
  return (negative ? NF.minus : "") + grouped + (frac ? NF.decimal + frac : "");
}
if (NF.builtin) {
  [0, 7.25, 37.44, 999.5, 1000, 12345.678, 4812345].forEach((x) => [0, 1, 2].forEach((d) => {
    const ours = num(x, d), theirs = x.toLocaleString(NF.builtin, { minimumFractionDigits: d, maximumFractionDigits: d });
    if (ours !== theirs) throw new Error(`num(${x}, ${d}) is '${ours}' but toLocaleString('${NF.builtin}') gives '${theirs}'`);
  }));
}
const pct = (x, d = 0) => NF.percent.replace("{n}", num(x, d));
const share = (a, b, d = 0) => pct(a / b * 100, d);
const drop = (now, then, d = 0) => pct((1 - now / then) * 100, d);
function date(iso) {
  const [y, m, day] = iso.split("-").map(Number);
  return L.date.replace("{d}", day).replace("{month}", L.months[m - 1]).replace("{y}", y);
}
// CLDR plural categories for the three languages, for counted nouns.
function category(n) {
  const whole = Number.isInteger(n);
  if (CODE === "ar") {
    if (!whole) return "other";
    const r = n % 100;
    return n === 0 ? "zero" : n === 1 ? "one" : n === 2 ? "two" : r >= 3 && r <= 10 ? "few" : r >= 11 ? "many" : "other";
  }
  if (CODE === "fr") return n >= 0 && n < 2 ? "one" : "other";
  return n === 1 && whole ? "one" : "other";
}
function count(noun, n, d = 0) {
  const forms = L.counts[noun], value = Number(n.toFixed(d));
  const form = forms && forms[category(value)];
  if (!form) throw new Error(`locales/${CODE}.json: counts.${noun} has no '${category(value)}' form`);
  return form.replace("{n}", num(value, d));
}
// Fill a template. Every placeholder must have a value, and every value must be used once at least.
function t(template, vars = {}) {
  return template.replace(/\{([^}]+)\}/g, (_, key) => {
    if (!(key in vars)) throw new Error(`no value for {${key}} in: ${template}`);
    return String(vars[key]);
  });
}
const cap = (s) => s.charAt(0).toUpperCase() + s.slice(1);
// Lists in alt text and notes: "2000: 150, 2024: 69" in each language's punctuation.
const pair = (k, v) => t(L.list.pair, { k, v });
const list = (...items) => items.join(L.list.sep);
const groups = (items) => items.join(L.list.group);
// A region in a sentence: {top} and {Top} for its name with any article, {inTop} with "in".
function role(name, code) {
  const r = L.regions[code];
  return { [name]: r.the, [cap(name)]: cap(r.the), ["in" + cap(name)]: r.in };
}

// Serialize one category or value per field. The charts inherit the deck's reading direction.
const csv = (xs) => xs.map((value) => {
  const field = String(value);
  return /[",]/.test(field) ? '"' + field.replaceAll('"', '""') + '"' : field;
}).join(", ");

// ---------------------------------------------------------------------------------------------
// Reconcile first: the regions must add up to the world, and the rates must agree with the counts.
// ---------------------------------------------------------------------------------------------
const Y = D.years, N = Y.length - 1, YN = Y[N];
const yi = (y) => { const i = Y.indexOf(y); if (i < 0) throw new Error(`data/wdi.json has no ${y}`); return i; };
const A = D.aggregates, W = A.WLD;
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
function check(ok, what) { if (!ok) throw new Error("data/wdi.json does not reconcile: " + what); }
const births = (a, i) => a.cbr[i] * a.pop[i] / 1000;
check(D.source.licence === "CC BY 4.0", "the data is licensed CC BY 4.0, as every slide's source line says");
check(Y.every((y, i) => i === 0 || y === Y[i - 1] + 1), "years run without gaps");
check(D.regions.length === 7 && D.regions.every((c) => A[c] && L.regions[c]), "seven regions, each with data and a name");
Object.entries(A).forEach(([c, a]) => Object.entries(a).forEach(([k, xs]) => check(xs.length === Y.length, `${c}.${k} has a value for every year`)));
// Each check compares the seven regions with the world in one year: [regions, world]. Rates are
// averaged over the regions, weighted by births or population. The sources slide shows the latest year.
const RECONCILE = [
  { key: "pop", tol: 0.001, scale: 1e6, d: 0, at: (i) => [sum(D.regions.map((c) => A[c].pop[i])), W.pop[i]] },
  { key: "births", tol: 0.001, scale: 1e6, d: 1, at: (i) => [sum(D.regions.map((c) => births(A[c], i))), births(W, i)] },
  { key: "u5Deaths", tol: 0.001, scale: 1e3, d: 0, at: (i) => [sum(D.regions.map((c) => A[c].u5Deaths[i])), W.u5Deaths[i]] },
  { key: "nDeaths", tol: 0.001, scale: 1e3, d: 0, at: (i) => [sum(D.regions.map((c) => A[c].nDeaths[i])), W.nDeaths[i]] },
  { key: "u5", tol: 0.02, scale: 1, d: 1, at: (i) => [sum(D.regions.map((c) => A[c].u5[i] * births(A[c], i))) / sum(D.regions.map((c) => births(A[c], i))), W.u5[i]] },
  { key: "le", tol: 0.001, scale: 1, d: 1, at: (i) => [sum(D.regions.map((c) => A[c].le[i] * A[c].pop[i])) / sum(D.regions.map((c) => A[c].pop[i])), W.le[i]] },
];
Y.forEach((y, i) => {
  RECONCILE.forEach((r) => {
    const [parts, world] = r.at(i);
    check(Math.abs(parts / world - 1) < r.tol, `${y} ${r.key}: regions ${parts} against world ${world}`);
  });
  [W, ...D.regions.map((c) => A[c])].forEach((a) => {
    check(a.nmr[i] < a.u5[i] && a.nDeaths[i] < a.u5Deaths[i], `${y} neonatal below under-5`);
  });
  // Two routes to the neonatal share of under-5 deaths: the counts and the rates.
  check(Math.abs(W.nDeaths[i] / W.u5Deaths[i] - W.nmr[i] / W.u5[i]) < 0.03, `${y} neonatal share from counts and from rates`);
});
const ECON = D.countries;
check(ECON.every((e) => D.regions.includes(e.region) && e.u5.length === 3), "every economy has a region and three rates");
check(D.countryYears[0] === 2000 && D.countryYears[1] === 2015 && D.countryYears[2] === YN, "economy rates for 2000, 2015 and the latest year");

// ---------------------------------------------------------------------------------------------
// Shared figures
// ---------------------------------------------------------------------------------------------
const TARGET = 25;                 // SDG 3.2: under-5 mortality of 25 per 1,000 live births or less by 2030
// Chart label positions are physical, so end labels that sit right of a point in English sit left of it in Arabic.
const OUTWARD = L.dir === "rtl" ? "left" : "right";
const K = num(1000);
const i0 = yi(1990), i2000 = yi(2000), i2015 = yi(2015);
const COLOR = (code) => code.toLowerCase();
// name labels a region in keys and series; label is the same name with the line breaks the
// translator chose for the narrow small-multiple headings (white-space: pre-line).
const REG = D.regions.map((code) => ({ code, a: A[code], name: L.regions[code].name, label: L.regions[code].label, color: COLOR(code) }));
const reg = (code) => REG.find((r) => r.code === code);
const arr = (from, to, i, j) => (1 - Math.pow(to / from, 1 / (j - i))) * 100;   // average annual rate of reduction, %
const SOURCE = t(L.deck.source, { updated: date(D.source.lastUpdated), retrieved: date(D.source.retrieved) });
const TITLE = t(L.deck.title, { yN: YN });
const SLIDES = 6;
const page = (n) => t(L.deck.page, { n, total: SLIDES });
// The page line with live fields: the words around {n} and {total} come from the locale file.
const PAGE = (() => {
  const m = L.deck.page.match(/^(.*)\{n\}(.*)\{total\}(.*)$/);
  if (!m) throw new Error(`locales/${CODE}.json: deck.page must contain {n} before {total}`);
  return { before: m[1], between: m[2], after: m[3] };
})();

// 1 · World trend ---------------------------------------------------------------------------------
const TREND_YEARS = [1990, 2000, YN];
const trend = (() => {
  const share0 = W.nDeaths[i0] / W.u5Deaths[i0] * 100, shareN = W.nDeaths[N] / W.u5Deaths[N] * 100;
  const recent = arr(W.u5[i2015], W.u5[N], i2015, N), earlier = arr(W.u5[i2000], W.u5[i2015], i2000, i2015);
  check(shareN > share0, "the neonatal share of deaths rose, as the slide says");
  check(W.nmr[N] / W.nmr[i0] > W.u5[N] / W.u5[i0], "the neonatal rate fell more slowly, as the slide says");
  // The latest year's births at the 1990 rate, against the deaths the latest year actually had.
  const at1990 = births(W, N) * W.u5[i0] / 1000, averted = at1990 - W.u5Deaths[N];
  check(averted > 0, "fewer deaths than at the 1990 rate");
  const v = {
    y0: 1990, yN: YN, k: K, target: TARGET, drop: drop(W.u5[N], W.u5[i0]), rate0: num(W.u5[i0]), rateN: num(W.u5[N]),
    deaths0: count("million", W.u5Deaths[i0] / 1e6, 1), deathsN: count("million", W.u5Deaths[N] / 1e6, 1),
    share0: pct(share0), shareN: pct(shareN), nmrDrop: drop(W.nmr[N], W.nmr[i0]),
    recent: pct(recent, 1), earlier: pct(earlier, 1), births: count("million", births(W, N) / 1e6, 1),
    u5List: list(...TREND_YEARS.map((y) => pair(y, num(W.u5[yi(y)])))),
    nmrList: list(...TREND_YEARS.map((y) => pair(y, num(W.nmr[yi(y)])))),
  };
  return {
    v, title: t(L.trend.title, v), subtitle: t(L.trend.subtitle, v), alt: t(L.trend.alt, v), notes: t(L.trend.notes, v),
    categories: csv(Y), u5: csv(W.u5), nmr: csv(W.nmr), max: Math.ceil(W.u5[i0] / 10) * 10 + 10,
    labels: csv(TREND_YEARS.map((y) => yi(y))),
    u5Name: L.trend.u5, nmrName: L.trend.nmr, targetLabel: t(L.trend.target, v),
    stats: [
      { fig: v.deathsN, text: t(L.trend.deaths, v) },
      { fig: v.shareN, text: t(L.trend.share, v) },
      { fig: v.recent, text: t(L.trend.pace, v) + " " + (recent < earlier ? L.trend.slower : L.trend.faster) },
      { fig: count("million", averted / 1e6, 1), text: t(L.trend.averted, v) },
    ],
  };
})();

// 2 · Regions, 2000 and latest --------------------------------------------------------------------
const regions = (() => {
  const ranked = REG.slice().sort((a, b) => b.a.u5[N] - a.a.u5[N]);
  const top = ranked[0], low = ranked[ranked.length - 1];
  const fast = REG.slice().sort((a, b) => b.a.u5[N] / b.a.u5[i2000] < a.a.u5[N] / a.a.u5[i2000] ? 1 : -1)[0];
  const top5 = Math.ceil(Math.max(...REG.map((r) => r.a.u5[i2000])) / 20) * 20;
  const below = REG.filter((r) => r.a.u5[N] <= TARGET).length, below0 = REG.filter((r) => r.a.u5[i2000] <= TARGET).length;
  const gapN = top.a.u5[N] / low.a.u5[N], gap0 = Math.max(...REG.map((r) => r.a.u5[i2000])) / Math.min(...REG.map((r) => r.a.u5[i2000]));
  const v = {
    ...role("top", top.code), ...role("low", low.code), ...role("fast", fast.code), yN: YN, k: K, target: TARGET,
    rate: num(top.a.u5[N]), drop: drop(top.a.u5[N], top.a.u5[i2000]), gap0: count("times", gap0), "below0#": num(below0),
  };
  return {
    v, title: t(L.regionsSlide.title, v), subtitle: t(L.regionsSlide.subtitle, v), notes: t(L.regionsSlide.notes, v),
    max: top5, categories: csv(["2000", String(YN)]),
    minis: ranked.map((r) => ({ name: r.name, label: r.label, color: r.color, values: csv([r.a.u5[i2000], r.a.u5[N]]),
      drop: t(L.regionsSlide.drop, { pct: drop(r.a.u5[N], r.a.u5[i2000]) }),
      alt: t(L.regionsSlide.alt, { k: K, ...role("name", r.code), list: list(pair(2000, num(r.a.u5[i2000])), pair(YN, num(r.a.u5[N]))) }) })),
    facts: [
      { fig: count("times", gapN), text: t(L.regionsSlide.gap, v) },
      { fig: drop(fast.a.u5[N], fast.a.u5[i2000]), text: t(L.regionsSlide.fast, v) },
      { fig: count("regions", below), text: t(L.regionsSlide.below, v) },
    ],
  };
})();

// 3 · Births and deaths ------------------------------------------------------------------------------
const shares = (() => {
  const b = REG.map((r) => births(r.a, N)), bT = sum(b), dT = sum(REG.map((r) => r.a.u5Deaths[N]));
  // Regions stack from the bottom in rising order of their share of deaths, so the largest is on top.
  const rows = REG.map((r, j) => ({ ...r, births: b[j] / bT * 100, deaths: r.a.u5Deaths[N] / dT * 100 })).sort((x, y) => x.deaths - y.deaths);
  const [top, second] = rows.slice().reverse();
  check(rows.filter((r) => r !== top && r !== second).every((r) => r.deaths < r.births), "outside the two largest, every region has a smaller share of deaths than of births");
  check(Math.abs(sum(rows.map((r) => r.births)) - 100) < 1e-6 && Math.abs(sum(rows.map((r) => r.deaths)) - 100) < 1e-6, "shares add up to 100");
  // The top region's share of the world's births in 1990, and its deaths against all other regions.
  const births0 = births(top.a, i0) / sum(REG.map((r) => births(r.a, i0))) * 100, rest = dT - top.a.u5Deaths[N];
  check(top.births > births0, "the top region's share of births rose since 1990");
  check(top.a.u5Deaths[N] > rest, "the top region has more under-5 deaths than all other regions together");
  const v = {
    ...role("top", top.code), ...role("second", second.code), y0: 1990, yN: YN,
    births: pct(top.births), deaths: pct(top.deaths), bothBirths: pct(top.births + second.births), bothDeaths: pct(top.deaths + second.deaths),
    births0: pct(births0), rest: count("million", rest / 1e6, 1),
    list: groups(rows.slice().reverse().map((r) => pair(r.name, list(pct(r.births), pct(r.deaths))))),
  };
  // Labels only where a segment has room, in white on the darker colours.
  const dark = new Set(["ssf", "ecs", "nac"]);
  return {
    v, title: t(L.share.title, v), subtitle: t(L.share.subtitle, v), alt: t(L.share.alt, v), notes: t(L.share.notes, v),
    categories: csv([L.share.births, L.share.deaths]),
    series: rows.map((r) => {
      const vals = [r.births, r.deaths];
      const points = vals.map((x, i) => (x >= 4 ? i : -1)).filter((i) => i >= 0);
      return { name: r.name, color: r.color, values: csv(vals.map((x) => x.toFixed(2))), show: points.length > 0,
        points: csv(points), ink: dark.has(r.color) ? "background" : "text" };
    }),
    // The key lists the regions top to bottom, as they stack.
    key: rows.slice().reverse().map((r) => ({ name: r.name, color: r.color, births: pct(r.births), deaths: pct(r.deaths) })),
    both: t(L.share.both, v), births: L.share.births, deaths: L.share.deaths, region: L.share.region,
    facts: [
      { fig: count("million", top.a.u5Deaths[N] / 1e6, 1), text: t(L.share.deathsFact, v) },
      { fig: v.births0, text: t(L.share.birthsFact, v) },
    ],
  };
})();

// 4 · SDG target ---------------------------------------------------------------------------------
const target = (() => {
  const years = D.countryYears, above = years.map((_, j) => ECON.filter((e) => e.u5[j] > TARGET).length);
  // Each economy's 2015 to latest pace, held to 2030.
  const projected = (e) => e.u5[2] * Math.pow(e.u5[2] / e.u5[1], (2030 - YN) / (YN - 2015));
  const now = ECON.filter((e) => e.u5[2] > TARGET);
  const byRegion = REG.map((r) => {
    const list = now.filter((e) => e.region === r.code).sort((a, b) => b.u5[2] - a.u5[2]);
    return { ...r, list, miss: list.filter((e) => projected(e) > TARGET).length };
  }).filter((r) => r.list.length).sort((a, b) => b.list.length - a.list.length);
  check(sum(byRegion.map((r) => r.list.length)) === above[2], "economies above the target add up across regions");
  const topR = byRegion[0], miss = sum(byRegion.map((r) => r.miss));
  // The median economy above the target: the yearly cut it needs to reach the target by 2030, and its pace since 2015.
  const median = (xs) => { const s = xs.slice().sort((a, b) => a - b), m = s.length >> 1; return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2; };
  const needed = median(now.map((e) => arr(e.u5[2], TARGET, YN, 2030))), achieved = median(now.map((e) => arr(e.u5[1], e.u5[2], 2015, YN)));
  check(needed > achieved, "the economies above the target need a faster pace than they kept");
  const v = {
    ...role("top", topR.code), yN: YN, k: K, target: TARGET, n: count("economies", ECON.length),
    above: count("economies", above[2]), aboveTop: num(topR.list.length), missTop: num(topR.miss),
    list: groups(years.map((y, j) => pair(y, list(num(above[j]), num(ECON.length - above[j]))))),
    achieved: pct(achieved, 1),
  };
  // One row of dots per region, filled when the economy would still be above the target in 2030.
  const strips = byRegion.map((r) => ({ name: r.label, n: num(r.list.length), dots: r.list.map((e) => (projected(e) > TARGET ? "on" : "off")) }));
  return {
    v, title: t(L.target.title, v), subtitle: t(L.target.subtitle, v), alt: t(L.target.alt, v), notes: t(L.target.notes, v),
    categories: csv(years.map(String)), above: csv(above), met: csv(above.map((a) => ECON.length - a)),
    aboveName: t(L.target.aboveSeries, v), metName: t(L.target.metSeries, v), max: Math.ceil(ECON.length / 20) * 20,
    strips, stripsHead: t(L.target.strips, v),
    facts: [
      { fig: count("economies", miss), text: t(L.target.miss, v) },
      { fig: pct(needed, 1), text: t(L.target.needed, v) },
    ],
  };
})();

// 5 · Life expectancy ------------------------------------------------------------------------------
const life = (() => {
  const gain = (a) => a.le[N] - a.le[i2000];
  const ranked = REG.slice().sort((a, b) => gain(b.a) - gain(a.a)), top = ranked[0];
  check(REG.every((r) => gain(r.a) > 0), "life expectancy rose in every region, as the title says");
  const lo = Math.floor(Math.min(...REG.map((r) => Math.min(...r.a.le))) / 5) * 5, hi = Math.ceil(Math.max(...REG.map((r) => Math.max(...r.a.le))) / 5) * 5;
  const i2019 = yi(2019), troughI = [yi(2020), yi(2021)].reduce((m, i) => (W.le[i] < W.le[m] ? i : m));
  const backI = Y.findIndex((y, i) => i > troughI && W.le[i] >= W.le[i2019]);
  const v = {
    ...role("top", top.code), y0: 1990, yN: YN, gain: count("years", gain(top.a), 1), leN: count("years", W.le[N], 1),
    trough: Y[troughI], back: backI >= 0 ? Y[backI] : "",
  };
  const worldGain = { ...v, gain: count("years", gain(W), 1) };
  return {
    v, title: t(L.life.title, v), subtitle: t(L.life.subtitle, v), notes: t(L.life.notes, v),
    lo, hi, categories: csv(Y), labels: csv([0, N]), ends: [Y[0], YN],   // the row of end years mirrors by itself
    minis: ranked.map((r) => ({ name: r.name, label: r.label, color: r.color, values: csv(r.a.le),
      gain: t(L.life.gain, { gain: count("years", gain(r.a), 1) }),
      alt: t(L.life.alt, { ...v, ...role("name", r.code), list: list(...[1990, 2000, YN].map((y) => pair(y, num(r.a.le[yi(y)], 1)))) }) })),
    facts: [
      { fig: v.leN, text: t(L.life.world, worldGain) },
      { fig: count("years", W.le[i2019] - W.le[troughI], 1), text: t(backI >= 0 ? L.life.dipBack : L.life.dipNotBack, v) },
    ],
  };
})();

// 6 · Sources -----------------------------------------------------------------------------------------
const notesSlide = (() => {
  const v = { updated: date(D.source.lastUpdated), retrieved: date(D.source.retrieved), y0: Y[0], yN: YN, k: K };
  const fill = (n) => ({ h: n.h, p: t(n.p, v) });
  const S = L.sources;
  // The latest year of each reconciliation check, as the build ran it.
  const checks = RECONCILE.map((r) => {
    const [parts, world] = r.at(N);
    return { what: S.checks.rows[r.key], regions: num(parts / r.scale, r.d), world: num(world / r.scale, r.d),
      diff: pct((parts / world - 1) * 100, 2), tol: pct(r.tol * 100, 1) };
  });
  const codes = Object.entries(D.source.indicators).map(([key, code]) => ({ code, name: t(S.codes[key], v) }));
  check(codes.length === Object.keys(S.codes).length, "a name for every indicator");
  return {
    // The indicator codes follow the second note, which introduces them.
    title: S.title, subtitle: S.subtitle, notes: t(S.notes, v), left: S.left.slice(0, 2).map(fill), codes, after: S.left.slice(2).map(fill), method: fill(S.method),
    head: S.checks.head, checks, right: S.right.map(fill),
  };
})();

// ---------------------------------------------------------------------------------------------
// The Arabic edition: every string the slides show must be in Noto Sans Arabic, including the
// formatted numbers. Indicator codes are Latin and set with class="latin".
// ---------------------------------------------------------------------------------------------
if (CODE === "ar") {
  const shown = strings([trend, regions, shares, target, life, { ...notesSlide, codes: notesSlide.codes.map((c) => c.name) }, SOURCE, TITLE, page(1)])
    .filter((s) => !/^([a-z]{3}|text|background|on|off)$/.test(s));   // colour tokens and dot states
  shown.forEach((s) => {
    const bad = s.match(/[A-Za-z()[\]+/*–—−·×%…•]/);
    if (bad) throw new Error(`the Arabic edition shows '${bad[0]}', which Noto Sans Arabic lacks: ${s}`);
  });
}
