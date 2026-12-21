// Climate indicators explorer: the figures, charts and wording for deck.html.
// Runs in presentlib's script sandbox while the deck compiles. tabs.json holds one row per tab, with
// its wording; data/*.csv hold the published values (tools/fetch-data.py rebuilds them). Every number
// on the slides is computed here, and the build stops if the data do not reconcile.

const TABS = loadJSON("tabs.json");
const CO2_MONTHLY = loadCSV("data/co2-monthly.csv");
const CO2_ANNUAL = loadCSV("data/co2-annual.csv");
const TEMPERATURE = loadCSV("data/temperature.csv");
const SEA_LEVEL = loadCSV("data/sea-level.csv");
const SEA_ICE = loadCSV("data/sea-ice.csv");

// ---------------------------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------------------------
function check(ok, what) {
  if (!ok) throw new Error("data/ does not reconcile: " + what);
}
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const mean = (xs) => sum(xs) / xs.length;
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const fixed = (x, d) => x.toFixed(d);
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September",
  "October", "November", "December"];
// Least-squares slope of y on x.
function slope(points) {
  const mx = mean(points.map((p) => p[0])), my = mean(points.map((p) => p[1]));
  return sum(points.map((p) => (p[0] - mx) * (p[1] - my))) / sum(points.map((p) => (p[0] - mx) ** 2));
}
// Consecutive years with no gaps.
function contiguous(years) {
  return years.every((y, i) => i === 0 || y === years[i - 1] + 1);
}
// "twice", "three times", ... for a ratio near a whole number.
function times(ratio) {
  const n = Math.round(ratio);
  check(n >= 2 && n <= 5 && Math.abs(ratio - n) < 0.25, "a rate ratio of " + ratio.toFixed(2) + " has no plain name");
  return ["", "", "twice", "three times", "four times", "five times"][n];
}

// ---------------------------------------------------------------------------------------------
// Carbon dioxide: the annual means must be the means of the monthly means
// ---------------------------------------------------------------------------------------------
const co2Years = CO2_ANNUAL.map((r) => r.year);
check(contiguous(co2Years), "CO2 annual means run year by year");
const co2ByYear = {};
CO2_MONTHLY.forEach((r) => (co2ByYear[r.year] = (co2ByYear[r.year] || []).concat([r.ppm])));
// Both are published to two decimals, so they can differ by up to 0.01 after rounding.
const ROUNDING = 0.0101;
CO2_ANNUAL.forEach((r) => {
  check(co2ByYear[r.year].length === 12, r.year + " has twelve CO2 monthly means");
  check(Math.abs(mean(co2ByYear[r.year]) - r.ppm) <= ROUNDING, r.year + " CO2 annual mean is the mean of its months");
});
const CO2 = (() => {
  const first = CO2_ANNUAL[0], last = CO2_ANNUAL[CO2_ANNUAL.length - 1];
  const at = (y) => CO2_ANNUAL[y - first.year].ppm;
  // Average rise per year across each decade: the change in the annual mean over the decade.
  const decades = range(1960, last.year).filter((y) => y % 10 === 0).map((d) => {
    const end = Math.min(d + 9, last.year);
    return { label: d + "s", value: (at(end) - at(d - 1)) / (end - d + 1) };
  });
  const latest = CO2_MONTHLY[CO2_MONTHLY.length - 1];
  const months = co2ByYear[last.year];
  const peak = months.indexOf(Math.max(...months)), low = months.indexOf(Math.min(...months));
  const recentRate = decades[decades.length - 1].value, earlyRate = decades[0].value;
  return {
    years: co2Years, values: CO2_ANNUAL.map((r) => r.ppm), decades, decimals: 2, label: "0.0",
    figures: {
      firstYear: first.year, lastYear: last.year, firstValue: fixed(first.ppm, 1), lastValue: fixed(last.ppm, 1),
      rise: fixed(last.ppm - first.ppm, 1), pct: fixed((last.ppm / first.ppm - 1) * 100, 0),
      recentRate: fixed(recentRate, 1), multiple: times(recentRate / earlyRate),
      latestMonthValue: fixed(latest.ppm, 1), latestMonthName: MONTHS[latest.month - 1], latestMonthYear: latest.year,
      swing: fixed(months[peak] - months[low], 1), peakMonth: MONTHS[peak], lowMonth: MONTHS[low],
    },
  };
})();
check(CO2.decades[0].label === "1960s", "the CO2 decades start in the 1960s");

// ---------------------------------------------------------------------------------------------
// Temperature: each complete year's anomaly must be the mean of its twelve months
// ---------------------------------------------------------------------------------------------
const MONTH_KEYS = range(1, 12).map((m) => "m" + m);
const complete = TEMPERATURE.filter((r) => r.annual !== "");
const partial = TEMPERATURE.filter((r) => r.annual === "");
check(contiguous(TEMPERATURE.map((r) => r.year)), "temperature years run year by year");
check(partial.length <= 1 && (partial.length === 0 || partial[0] === TEMPERATURE[TEMPERATURE.length - 1]),
  "only the latest temperature year can be incomplete");
complete.forEach((r) => {
  check(MONTH_KEYS.every((k) => typeof r[k] === "number"), r.year + " has twelve monthly anomalies");
  check(Math.abs(mean(MONTH_KEYS.map((k) => r[k])) - r.annual) <= ROUNDING, r.year + " annual anomaly is the mean of its months");
});
const TEMP = (() => {
  const first = complete[0], last = complete[complete.length - 1];
  const ranked = complete.slice().sort((a, b) => b.annual - a.annual);
  // The longest run of recent years that are also the warmest years on record: the k warmest years
  // are exactly the last k, and the next warmest year is cooler than all of them.
  const isRun = (k) => ranked.slice(0, k).every((r) => r.year > last.year - k) && ranked[k].annual < ranked[k - 1].annual;
  const streak = Math.max(0, ...range(1, 40).filter(isRun));
  check(streak >= 5, "the last years are the warmest on record");
  // Decades from the 1970s, the first one warmer than the 1951–1980 base period (see DECADE_AXES).
  const decades = range(1970, last.year).filter((y) => y % 10 === 0).map((d) => ({
    label: d + "s",
    value: mean(complete.filter((r) => r.year >= d && r.year <= d + 9).map((r) => r.annual)),
  }));
  const months = partial.length ? MONTH_KEYS.filter((k) => partial[0][k] !== "") : [];
  check(partial.length === 0 || months.every((k, i) => k === MONTH_KEYS[i]), "the incomplete year is published month by month");
  return {
    years: complete.map((r) => r.year), values: complete.map((r) => r.annual), decades, decimals: 2, label: "0.00",
    // The record year is labelled, not the latest: the title is about the warmest years.
    labelIndex: complete.indexOf(ranked[0]),
    figures: {
      firstYear: first.year, lastYear: last.year, lastValue: fixed(last.annual, 2),
      recordValue: fixed(ranked[0].annual, 2), recordYear: ranked[0].year,
      streak, streakFrom: last.year - streak + 1,
      partialYear: partial.length ? partial[0].year : "", partialMonth: MONTHS[months.length - 1] || "",
      partialValue: months.length ? fixed(mean(months.map((k) => partial[0][k])), 2) : "",
    },
  };
})();
check(TEMP.figures.partialYear !== "", "the explorer shows the year in progress");

// ---------------------------------------------------------------------------------------------
// Sea level: complete years only, each the mean of every 10-day value in it. The fitted rate must
// agree with the rate the publisher states in the file header (3.11 mm a year).
// ---------------------------------------------------------------------------------------------
const PUBLISHED_SEA_LEVEL_RATE = 3.11;
const SEA = (() => {
  const byYear = {};
  SEA_LEVEL.forEach((r) => {
    const y = Math.floor(r.time);
    byYear[y] = (byYear[y] || []).concat([r.mm]);
  });
  const years = Object.keys(byYear).map(Number).sort((a, b) => a - b).filter((y) => byYear[y].length >= 30);
  check(contiguous(years) && years[0] === 1993, "sea level has a complete year from 1993 on, without gaps");
  const base = mean(byYear[years[0]]);
  const values = years.map((y) => mean(byYear[y]) - base);
  const fit = (a, b) => slope(SEA_LEVEL.filter((r) => r.time >= a && r.time < b + 1).map((r) => [r.time, r.mm]));
  const first = years[0], last = years[years.length - 1];
  const rate = fit(first, last);
  check(Math.abs(rate - PUBLISHED_SEA_LEVEL_RATE) < 0.1, "the fitted sea level rate matches the published " + PUBLISHED_SEA_LEVEL_RATE + " mm a year");
  const periods = [[first, first + 9], [first + 10, first + 19], [first + 20, last]];
  const decades = periods.map(([a, b]) => ({ label: a + "–" + String(b).slice(2), value: fit(a, b) }));
  return {
    years, values, decades, decimals: 1, label: "0",
    figures: {
      firstYear: first, lastYear: last, rise: fixed(values[values.length - 1], 0), rate: fixed(rate, 1),
      earlyRate: fixed(decades[0].value, 1), earlyTo: periods[0][1],
      recentRate: fixed(decades[2].value, 1), recentFrom: periods[2][0],
    },
  };
})();
check(SEA.decades[2].value > SEA.decades[0].value, "sea level rises faster now than in the first decade");

// ---------------------------------------------------------------------------------------------
// Arctic sea ice: September is the minimum, March the maximum; area never exceeds extent
// ---------------------------------------------------------------------------------------------
check(contiguous(SEA_ICE.map((r) => r.year)), "sea ice years run year by year");
SEA_ICE.forEach((r) => {
  check(r.september_area < r.september, r.year + " September area is less than its extent");
  check(r.march === "" || r.march > r.september, r.year + " March extent is greater than September's");
});
const ICE = (() => {
  const first = SEA_ICE[0], last = SEA_ICE[SEA_ICE.length - 1];
  const baseRows = SEA_ICE.filter((r) => r.year >= 1981 && r.year <= 2010);
  check(baseRows.length === 30, "the 1981–2010 baseline has 30 Septembers");
  const base = mean(baseRows.map((r) => r.september));
  const marchBase = mean(baseRows.map((r) => r.march));
  const low = SEA_ICE.reduce((a, b) => (b.september < a.september ? b : a));
  const trend = slope(SEA_ICE.map((r) => [r.year, r.september])) * 10 / base * 100;
  const decades = range(1980, last.year).filter((y) => y % 10 === 0).map((d) => ({
    label: d + "s",
    value: mean(SEA_ICE.filter((r) => r.year >= d && r.year <= d + 9).map((r) => r.september)),
  }));
  return {
    years: SEA_ICE.map((r) => r.year), values: SEA_ICE.map((r) => r.september), decades, decimals: 2, label: "0.00",
    base,
    figures: {
      firstYear: first.year, lastYear: last.year, lastValue: fixed(last.september, 2),
      pctBelow: fixed((1 - last.september / base) * 100, 0), baseValue: fixed(base, 2),
      lowValue: fixed(low.september, 2), lowYear: low.year, trend: "−" + fixed(-trend, 1),
      marchChange: "−" + fixed((1 - last.march / marchBase) * 100, 0),
    },
  };
})();
check(ICE.figures.trend.startsWith("−") && ICE.figures.marchChange.startsWith("−"), "both seasons are losing ice");

// ---------------------------------------------------------------------------------------------
// Charts. One value axis each, with round steps; one value is labelled directly.
// ---------------------------------------------------------------------------------------------
const DATA = { co2: CO2, temperature: TEMP, "sea-level": SEA, "sea-ice": ICE };
// every: label every nth year on the category axis, counted from the first year, so that the preview
// and PowerPoint label the same years.
const AXES = {
  co2: { min: 300, max: 440, step: 20, title: "ppm", every: 10 },
  temperature: { min: -0.5, max: 1.5, step: 0.5, title: "°C against 1951–1980", every: 20 },
  "sea-level": { min: 0, max: 120, step: 20, title: "mm above 1993", every: 5 },
  "sea-ice": { min: 0, max: 8, step: 2, title: "million km²", every: 10 },
};
const DECADE_AXES = {
  co2: { min: 0, max: 3 },
  temperature: { min: 0, max: 1.2 },
  "sea-level": { min: 0, max: 5 },
  "sea-ice": { min: 0, max: 8 },
};
Object.entries(DATA).forEach(([id, d]) => {
  const a = AXES[id], da = DECADE_AXES[id];
  check(Math.min(...d.values) >= a.min && Math.max(...d.values) <= a.max, id + " fits its chart axis");
  check(d.decades.every((x) => x.value >= da.min && x.value <= da.max), id + " decades fit their axis");
  // A negative bar puts its value label on top of the category labels.
  check(da.min === 0 && d.decades.every((x) => x.value > 0), id + " decade bars are all positive");
});
const csv = (xs) => xs.join(", ");

// ---------------------------------------------------------------------------------------------
// Wording: tabs.json holds the sentences, with {names} for the computed figures.
// ---------------------------------------------------------------------------------------------
function fill(text, figures, where) {
  return text.replace(/\{(\w+)\}/g, (_, key) => {
    check(key in figures && figures[key] !== "", where + " uses {" + key + "}, which the data does not provide");
    return String(figures[key]);
  });
}
function fillAll(value, figures, where) {
  if (typeof value === "string") return fill(value, figures, where);
  if (Array.isArray(value)) return value.map((v) => fillAll(v, figures, where));
  if (value && typeof value === "object") {
    const out = {};
    Object.keys(value).forEach((k) => (out[k] = fillAll(value[k], figures, where + "." + k)));
    return out;
  }
  return value;
}

const INDICATORS = TABS.filter((t) => t.id !== "overview");
check(TABS[0].id === "overview" && INDICATORS.every((t) => DATA[t.id]), "tabs.json has the overview first, then one tab per dataset");
check(new Set(TABS.map((t) => t.slug)).size === TABS.length, "every tab has its own slug");

const VIEWS = TABS.map((t) => {
  if (t.id === "overview") return t;
  const d = DATA[t.id], a = AXES[t.id], da = DECADE_AXES[t.id];
  const v = fillAll(t, d.figures, t.id);
  const lastIndex = d.values.length - 1;
  v.chart = {
    categories: csv(d.years), values: csv(d.values.map((x) => fixed(x, d.decimals))),
    labelPoint: "labelIndex" in d ? d.labelIndex : lastIndex, format: d.label,
    min: a.min, max: a.max, step: a.step, title: a.title, every: a.every,
    ref: t.id === "sea-ice" ? { value: fixed(ICE.base, 2), label: "1981–2010 average" } : null,
    alt: v.name + ", " + d.figures.firstYear + " to " + d.figures.lastYear + ": " + fixed(d.values[0], d.decimals) +
      " in " + d.figures.firstYear + ", " + fixed(d.values[lastIndex], d.decimals) + " in " + d.figures.lastYear + " (" + a.title + ").",
  };
  // A bar chart draws its first category at the bottom, so the decades are listed latest first.
  const decades = d.decades.slice().reverse();
  v.decades = {
    categories: csv(decades.map((x) => x.label)), values: csv(decades.map((x) => fixed(x.value, 2))),
    min: da.min, max: da.max, format: t.id === "co2" || t.id === "sea-level" ? "0.0" : "0.00",
    alt: v.decadeTitle + ": " + d.decades.map((x) => x.label + " " + fixed(x.value, 2)).join(", ") + ".",
  };
  v.spark = {
    categories: csv(d.years), values: v.chart.values, min: a.min, max: a.max,
    alt: v.name + " sparkline, " + d.figures.firstYear + " to " + d.figures.lastYear + ".",
  };
  return v;
});
const PANELS = VIEWS.slice(1);
const OVERVIEW_SOURCE = "Sources: NOAA Global Monitoring Laboratory, with Scripps Institution of Oceanography data before May 1974 (carbon dioxide); NASA GISS GISTEMP v4 (temperature); " +
  "NOAA Laboratory for Satellite Altimetry (sea level); NSIDC Sea Ice Index v4, doi:10.7265/a98x-0f50 (sea ice).";
const DISCLAIMER = "Independent example built with presentlib from public data. Not an official NOAA, NASA or NSIDC product.";
