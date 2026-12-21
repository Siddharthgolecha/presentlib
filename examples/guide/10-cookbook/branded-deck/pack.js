// Board pack figures for deck.html: the Government Major Projects Portfolio at 31 March 2026.
// Runs in presentlib's script sandbox while the deck compiles. data/ holds the same two files as
// chapter 7: one row per project (data/gmpp-2026.csv) and the annual report's headline figures
// (data/report-2026.json). Every number on the slides is computed here, and nothing here depends on
// the brand: the template supplies the colours and fonts.

const PROJECTS = loadCSV("data/gmpp-2026.csv");
const REPORT = loadJSON("data/report-2026.json");
const RATINGS = ["Red", "Amber", "Green", "Exempt"];
const RATING_COLOR = { Red: "rating-red", Amber: "rating-amber", Green: "rating-green", Exempt: "rating-exempt" };

// ---------------------------------------------------------------------------------------------
// Reconcile first: the build stops if the project rows do not add up to the report's figures.
// These are the checks chapter 7's portfolio.js makes.
// ---------------------------------------------------------------------------------------------
function check(ok, what) {
  if (!ok) throw new Error("data/gmpp-2026.csv does not reconcile with the annual report: " + what);
}
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const count = (rows, test) => rows.filter(test).length;
const ofRating = (rows, r) => count(rows, (p) => p.rating === r);
const DEPARTMENTS = [...new Set(PROJECTS.map((p) => p.department))];

check(PROJECTS.length === REPORT.projects, REPORT.projects + " projects");
check(DEPARTMENTS.length === REPORT.departments, REPORT.departments + " departments");
check(DEPARTMENTS.every((d) => REPORT.departmentNames[d]), "every department has a name");
RATINGS.forEach((r) => check(ofRating(PROJECTS, r) === REPORT.ratings[r], REPORT.ratings[r] + " rated " + r));
REPORT.categories.forEach((c) =>
  check(count(PROJECTS, (p) => p.category === c.name) === c.projects, c.projects + " " + c.short + " projects"));
const PUBLISHED = PROJECTS.filter((p) => p.wlc_m !== "");
check(PUBLISHED.every((p) => typeof p.wlc_m === "number" && p.wlc_m > 0), "costs are positive numbers");
check(PUBLISHED.every((p) => p.rating !== "Exempt"), "exempt projects publish no cost");
const costBn = (rows) => sum(rows.filter((p) => p.wlc_m !== "").map((p) => p.wlc_m)) / 1000;
REPORT.categories.forEach((c) =>
  check(costBn(PROJECTS.filter((p) => p.category === c.name)) <= c.wholeLifeCostBn, c.short + " cost within the reported total"));
check(Math.abs(sum(REPORT.categories.map((c) => c.wholeLifeCostBn)) - REPORT.wholeLifeCostBn) < 0.15, "category costs sum to the total");
const PUBLISHED_BN = costBn(PROJECTS);

// ---------------------------------------------------------------------------------------------
// Formats
// ---------------------------------------------------------------------------------------------
const bn = (x) => "£" + x.toFixed(1) + "bn";
const pct = (a, b) => Math.round((a / b) * 100);
// Whole-number shares that add up to 100 (largest remainder).
function shares(counts) {
  const total = sum(counts);
  const exact = counts.map((c) => (c / total) * 100);
  const out = exact.map(Math.floor);
  const order = exact.map((x, i) => [x - Math.floor(x), i]).sort((a, b) => b[0] - a[0]);
  for (let k = 0; k < 100 - sum(out); k++) out[order[k][1]] += 1;
  return out;
}
function median(xs) {
  const s = xs.slice().sort((a, b) => a - b), m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
}
// The q-th quantile by linear interpolation between the closest ranks.
function quantile(xs, q) {
  const s = xs.slice().sort((a, b) => a - b), at = (s.length - 1) * q, lo = Math.floor(at);
  return s[lo] + (s[Math.min(lo + 1, s.length - 1)] - s[lo]) * (at - lo);
}
// Project names without a bracketed acronym, for chart labels: "Affordable Homes Programme (AHP)".
const shortName = (name) => name.replace(/\s*\([^)]*\)\s*$/, "");
const SOURCE = "Source: NISTA Major Projects Annual Report 2025-26 and project data at 31 March 2026. " +
  "Contains public sector information licensed under the Open Government Licence v3.0. Not an official publication.";

// ---------------------------------------------------------------------------------------------
// Cover: the portfolio, and how its projects and its published cost split by rating
// ---------------------------------------------------------------------------------------------
const BY_COST = PUBLISHED.slice().sort((a, b) => b.wlc_m - a.wlc_m);
const TOP = BY_COST.slice(0, 10);
const TOP_BN = costBn(TOP);
const TOP_PCT = pct(TOP_BN, PUBLISHED_BN);
const RATING_COST = RATINGS.map((r) => costBn(PROJECTS.filter((p) => p.rating === r)));
check(Math.abs(sum(RATING_COST) - PUBLISHED_BN) < 1e-9, "the ratings' published costs add up to the total");
const PROJECT_SHARES = shares(RATINGS.map((r) => REPORT.ratings[r]));
const COST_SHARES = shares(RATING_COST);
const mixBar = (values, shareList) => RATINGS.map((r, i) => ({
  rating: r, color: RATING_COLOR[r], weight: values[i], pct: shareList[i],
})).filter((m) => m.weight > 0);
const MIX = {
  projects: mixBar(RATINGS.map((r) => REPORT.ratings[r]), PROJECT_SHARES),
  cost: mixBar(RATING_COST, COST_SHARES),
};
const SUMMARY = [
  { value: String(REPORT.projects), label: "projects in the portfolio" },
  { value: String(REPORT.departments), label: "departments delivering them" },
  { value: bn(REPORT.wholeLifeCostBn), label: "whole-life cost, as reported" },
  { value: bn(PUBLISHED_BN), label: "of it published for " + PUBLISHED.length + " projects" },
];

// ---------------------------------------------------------------------------------------------
// Concentration: the largest projects by published whole-life cost
// ---------------------------------------------------------------------------------------------
const BANDS = [[1, 10], [11, 20], [21, 50], [51, PUBLISHED.length]].map(([a, b]) => {
  const rows = BY_COST.slice(a - 1, b);
  return { label: a === 1 ? "Largest 10" : a + "–" + b, projects: rows.length, bn: costBn(rows), red: ofRating(rows, "Red") };
});
check(sum(BANDS.map((b) => b.projects)) === PUBLISHED.length, "the rank bands cover every costed project");
const BAND_SHARES = shares(BANDS.map((b) => b.bn));
const TOP_ROWS = TOP.map((p, i) => ({
  rank: i + 1, project: shortName(p.project), department: p.department, rating: p.rating,
  cost: (p.wlc_m / 1000).toFixed(1), ends: p.end ? p.end.slice(0, 4) : "–",
}));
const TOP_AMBER = ofRating(TOP, "Amber");
const BAND_ALT = "Columns of each rank band's share of the published whole-life cost: " +
  BANDS.map((b, i) => b.label + " " + BAND_SHARES[i] + "%").join(", ") + ".";

// ---------------------------------------------------------------------------------------------
// Cost by rating
// ---------------------------------------------------------------------------------------------
const BY_RATING = RATINGS.map((r, i) => {
  const rows = PROJECTS.filter((p) => p.rating === r), costed = rows.filter((p) => p.wlc_m !== "");
  return {
    rating: r, projects: rows.length, costed: costed.length, bn: RATING_COST[i],
    median: costed.length ? median(costed.map((p) => p.wlc_m)) / 1000 : 0,
    largest: costed.length ? costed.reduce((a, b) => (b.wlc_m > a.wlc_m ? b : a)) : null,
  };
});
const [RED, AMBER, GREEN, EXEMPT] = BY_RATING;
check(AMBER.bn === Math.max(...RATING_COST), "amber projects carry the most cost");
check(GREEN.median < AMBER.median && AMBER.median < RED.median, "green projects are the smallest and red the largest by median");
const RED_LARGEST_SHARE = RED.largest.wlc_m / 1000 / RED.bn;
check(RED_LARGEST_SHARE > 0.3 && RED_LARGEST_SHARE < 0.37, "a third of the red projects' cost is one project");
const NO_COST = PROJECTS.length - PUBLISHED.length;
const RATING_ALT = "Columns comparing each rating's share of projects and of published whole-life cost: " +
  RATINGS.map((r, i) => r + " " + PROJECT_SHARES[i] + "% of projects and " + COST_SHARES[i] + "% of cost").join("; ") + ".";

// ---------------------------------------------------------------------------------------------
// Departments, largest portfolios first; the smallest fold into one row
// ---------------------------------------------------------------------------------------------
const DEPT_ROWS_SHOWN = 11;
const byDepartment = DEPARTMENTS.map((d) => {
  const rows = PROJECTS.filter((p) => p.department === d);
  return {
    code: d, name: REPORT.departmentNames[d], projects: rows.length, counts: RATINGS.map((r) => ofRating(rows, r)),
    bn: costBn(rows), costed: count(rows, (p) => p.wlc_m !== ""),
  };
}).sort((a, b) => b.projects - a.projects || a.code.localeCompare(b.code));
const others = byDepartment.slice(DEPT_ROWS_SHOWN);
const DEPT_TABLE = byDepartment.slice(0, DEPT_ROWS_SHOWN).concat([{
  code: "", name: "The other " + others.length + " departments", projects: sum(others.map((d) => d.projects)),
  counts: RATINGS.map((_, i) => sum(others.map((d) => d.counts[i]))), bn: sum(others.map((d) => d.bn)),
}]).map((d) => ({ ...d, cost: d.bn.toFixed(1) }));
check(sum(DEPT_TABLE.map((d) => d.projects)) === REPORT.projects, "the department rows cover every project");
RATINGS.forEach((r, i) => check(sum(DEPT_TABLE.map((d) => d.counts[i])) === REPORT.ratings[r], "the department rows hold every " + r + " rating"));
check(Math.abs(sum(DEPT_TABLE.map((d) => d.bn)) - PUBLISHED_BN) < 1e-9, "the department rows hold every published cost");
const DEPT_BAR_MAX = Math.ceil(Math.max(...DEPT_TABLE.map((d) => d.bn)) / 20) * 20;
const MOD = byDepartment[0];
check(MOD.code === "MOD", "Defence runs the most projects");
const TOP5_PCT = pct(sum(byDepartment.slice(0, 5).map((d) => d.projects)), REPORT.projects);
const MOD_RED = MOD.counts[0];
check(MOD_RED === Math.max(...byDepartment.map((d) => d.counts[0])), "Defence holds the most red ratings");

// ---------------------------------------------------------------------------------------------
// Planned duration: from the start date to the planned end date, for projects that publish both
// ---------------------------------------------------------------------------------------------
const YEAR_MS = 365.25 * 24 * 3600 * 1000;
const years = (p) => (Date.parse(p.end) - Date.parse(p.start)) / YEAR_MS;
const DATED = PROJECTS.filter((p) => p.start && p.end);
check(DATED.every((p) => years(p) > 0), "every project ends after it starts");
const DURATION = REPORT.categories.map((c) => {
  const v = DATED.filter((p) => p.category === c.name).map(years);
  return { name: c.short, projects: v.length, median: median(v), q1: quantile(v, 0.25), q3: quantile(v, 0.75) };
}).sort((a, b) => b.median - a.median);
const LONGEST = DATED.reduce((a, b) => (years(b) > years(a) ? b : a));
const LATE_FROM = 2036;
const LATE = PROJECTS.filter((p) => p.end && Number(p.end.slice(0, 4)) >= LATE_FROM);
const LATE_MILITARY = count(LATE, (p) => p.category === "Military Capability");
const MILITARY = DURATION.find((d) => d.name === "Military");
const TRANSFORMATION = DURATION.find((d) => d.name === "Transformation");
check(DURATION.map((d) => d.name).join() === "Military,Infrastructure,ICT,Transformation",
  "military runs longest, then infrastructure, ICT and transformation");
const DURATION_RATIO = MILITARY.median / TRANSFORMATION.median;
check(DURATION_RATIO > 2.5 && DURATION_RATIO < 3, "military runs nearly three times as long as transformation");
// A bar chart draws its first category at the bottom, so the bars are listed shortest first.
const DURATION_BARS = DURATION.slice().reverse();
const DURATION_CHART = {
  categories: DURATION_BARS.map((d) => d.name).join(", "),
  values: DURATION_BARS.map((d) => d.median.toFixed(1)).join(", "),
  plus: DURATION_BARS.map((d) => (d.q3 - d.median).toFixed(2)).join(", "),
  minus: DURATION_BARS.map((d) => (d.median - d.q1).toFixed(2)).join(", "),
};
const DURATION_ALT = "Bars of the median planned duration of each category, with lines from the 25th to the 75th percentile: " +
  DURATION.map((d) => d.name + " " + d.median.toFixed(1) + " years (" + d.q1.toFixed(1) + " to " + d.q3.toFixed(1) + ")").join(", ") + ".";
const fmtYears = (x) => x.toFixed(1);

// Short forms of the NISTA Annex A rating definitions, for the sources slide.
const RATING_NOTES = [
  ["Green", "delivery on time, on budget and to quality appears highly likely."],
  ["Amber", "delivery appears feasible, but significant issues need management attention."],
  ["Red", "delivery appears unachievable without action on major issues."],
  ["Exempt", "the rating is withheld under Freedom of Information exemptions."],
];

// The categories against the report's own totals, for the sources slide.
const CATEGORY_ROWS = REPORT.categories.map((c) => {
  const rows = PROJECTS.filter((p) => p.category === c.name);
  return {
    name: c.name, projects: rows.length, counts: RATINGS.map((r) => ofRating(rows, r)),
    reported: c.wholeLifeCostBn.toFixed(1), published: costBn(rows).toFixed(1), share: pct(costBn(rows), c.wholeLifeCostBn),
  };
});
check(sum(CATEGORY_ROWS.map((c) => c.projects)) === REPORT.projects, "the category rows cover every project");
