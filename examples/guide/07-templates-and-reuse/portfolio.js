// Government Major Projects Portfolio figures for the chapter 7 decks.
// Runs in presentlib's script sandbox while a deck compiles. data/gmpp-2026.csv has one row per
// project (derived by tools/derive-gmpp.py from the published data); data/report-2026.json holds the
// annual report's own headline figures. Every number on the slides is computed here.

const PROJECTS = loadCSV("data/gmpp-2026.csv");
const REPORT = loadJSON("data/report-2026.json");
const RATINGS = ["Red", "Amber", "Green", "Exempt"];
const RATING_COLOR = { Red: "rating-red", Amber: "rating-amber", Green: "rating-green", Exempt: "rating-exempt" };
const RATING_LABEL = { Red: "white", Amber: "text", Green: "text", Exempt: "text" }; // label text on each fill

// ---------------------------------------------------------------------------------------------
// Reconcile first: the build stops if the project rows do not add up to the report's figures.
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
check(PROJECTS.every((p) => (p.rating === "Exempt") === (p.assessed_by === "")), "every rating names its assessor");

// Whole-life cost is published for some projects only; the report's totals include the rest.
const PUBLISHED = PROJECTS.filter((p) => p.wlc_m !== "");
const publishedBn = (rows) => sum(rows.filter((p) => p.wlc_m !== "").map((p) => p.wlc_m)) / 1000;
check(PUBLISHED.every((p) => typeof p.wlc_m === "number" && p.wlc_m > 0), "costs are positive numbers");
REPORT.categories.forEach((c) =>
  check(publishedBn(PROJECTS.filter((p) => p.category === c.name)) <= c.wholeLifeCostBn, c.short + " cost within the reported total"));
check(Math.abs(sum(REPORT.categories.map((c) => c.wholeLifeCostBn)) - REPORT.wholeLifeCostBn) < 0.15, "category costs sum to the total");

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
  const missing = 100 - sum(out);
  for (let k = 0; k < missing; k++) out[order[k][1]] += 1;
  return out;
}
const SOURCE = "Source: NISTA Major Projects Annual Report 2025-26 and project data at 31 March 2026. " +
  "Contains public sector information licensed under the Open Government Licence v3.0.";

// ---------------------------------------------------------------------------------------------
// Portfolio summary (cover)
// ---------------------------------------------------------------------------------------------
const MIX_SHARES = shares(RATINGS.map((r) => REPORT.ratings[r]));
const MIX = RATINGS.map((r, i) => ({ rating: r, count: REPORT.ratings[r], pct: MIX_SHARES[i], color: RATING_COLOR[r] }));
const AMBER_OR_RED = REPORT.ratings.Amber + REPORT.ratings.Red;
check(AMBER_OR_RED / REPORT.projects > 0.72 && AMBER_OR_RED / REPORT.projects < 0.78, "three in four are amber or red");
const SUMMARY = [
  { value: String(REPORT.projects), label: "projects in the portfolio" },
  { value: String(REPORT.departments), label: "departments delivering them" },
  { value: bn(REPORT.wholeLifeCostBn), label: "whole-life cost, as reported" },
  { value: bn(publishedBn(PROJECTS)), label: "of it published for " + PUBLISHED.length + " projects" },
];

// ---------------------------------------------------------------------------------------------
// Ratings by department, largest portfolios first; the rest fold into one bar
// ---------------------------------------------------------------------------------------------
const DEPT_SHOWN = 9;
const byDepartment = DEPARTMENTS.map((d) => {
  const rows = PROJECTS.filter((p) => p.department === d);
  return { name: d, projects: rows.length, counts: RATINGS.map((r) => ofRating(rows, r)) };
}).sort((a, b) => b.projects - a.projects || a.name.localeCompare(b.name));
const shownDepts = byDepartment.slice(0, DEPT_SHOWN);
const otherDepts = byDepartment.slice(DEPT_SHOWN);
const deptBars = shownDepts.concat([{
  name: otherDepts.length + " others",
  counts: RATINGS.map((_, i) => sum(otherDepts.map((d) => d.counts[i]))),
}]).reverse(); // a bar chart draws its first category at the bottom
const DEPT_CHART = {
  categories: deptBars.map((d) => d.name).join(", "),
  values: RATINGS.map((_, i) => deptBars.map((d) => d.counts[i]).join(", ")),
};
check(sum(deptBars.map((d) => sum(d.counts))) === REPORT.projects, "department bars cover every project");
const MOD = byDepartment.find((d) => d.name === "MOD");
check(MOD === byDepartment[0], "Defence has the most projects");
const MOD_RED = MOD.counts[0];

// Red-rated projects with the largest published whole-life cost
const RED = PROJECTS.filter((p) => p.rating === "Red");
const RED_PUBLISHED = RED.filter((p) => p.wlc_m !== "").sort((a, b) => b.wlc_m - a.wlc_m);
const RED_TOP = RED_PUBLISHED.slice(0, 10).map((p) => ({
  project: p.project,
  department: p.department,
  cost: (p.wlc_m / 1000).toFixed(1),
  ends: p.end ? p.end.slice(0, 4) : "Not published",
}));
const RED_PUBLISHED_COST = publishedBn(RED).toFixed(1);
check(RED_PUBLISHED[0].department === "DEFRA", "Defra's farming programme is the costliest red project");

// ---------------------------------------------------------------------------------------------
// Who gives the rating: NISTA (projects it supports or has reviewed) or the project's own SRO
// ---------------------------------------------------------------------------------------------
const RAG = ["Red", "Amber", "Green"];
function assessedBy(who) {
  const rows = PROJECTS.filter((p) => p.assessed_by === who);
  return { projects: rows.length, pct: shares(RAG.map((r) => ofRating(rows, r))) };
}
const NISTA = assessedBy("NISTA");
const SRO = assessedBy("SRO");
check(NISTA.projects + SRO.projects + REPORT.ratings.Exempt === REPORT.projects, "every rated project has one assessor");
const RED_RATIO = (NISTA.pct[0] / SRO.pct[0]);
check(RED_RATIO > 2.5 && RED_RATIO < 3, "independent reviews give red almost three times as often");
check(Math.abs(NISTA.pct[1] - SRO.pct[1]) <= 1, "both put the same share at amber");

// ---------------------------------------------------------------------------------------------
// Schedule: projects by planned end year
// ---------------------------------------------------------------------------------------------
const FINISH_BUCKETS = [
  ["2026 or earlier", (y) => y !== null && y <= 2026], ["2027", (y) => y === 2027], ["2028", (y) => y === 2028],
  ["2029", (y) => y === 2029], ["2030", (y) => y === 2030], ["2031", (y) => y === 2031],
  ["2032", (y) => y === 2032], ["2033 to 2035", (y) => y >= 2033 && y <= 2035],
  ["2036 or later", (y) => y >= 2036], ["Not published", (y) => y === null],
];
const endYear = (p) => (p.end ? Number(p.end.slice(0, 4)) : null);
const finishRows = FINISH_BUCKETS.map(([, test]) => PROJECTS.filter((p) => test(endYear(p))));
check(sum(finishRows.map((rows) => rows.length)) === REPORT.projects, "every project has one finish bucket");
const FINISH = {
  categories: FINISH_BUCKETS.map(([name]) => name).join(", "),
  values: RATINGS.map((r) => finishRows.map((rows) => ofRating(rows, r)).join(", ")),
};
const GREEN_BY_2026 = ofRating(finishRows[0], "Green");
check(GREEN_BY_2026 / REPORT.ratings.Green > 0.38 && GREEN_BY_2026 / REPORT.ratings.Green < 0.45, "two in five green ratings finish by 2026");
const FINISHING_BY_2026 = finishRows[0].length;

// ---------------------------------------------------------------------------------------------
// Categories (layouts.html)
// ---------------------------------------------------------------------------------------------
const CATEGORIES = REPORT.categories.map((c) => {
  const rows = PROJECTS.filter((p) => p.category === c.name);
  return {
    name: c.short,
    projects: c.projects,
    reported: c.wholeLifeCostBn.toFixed(1),
    published: publishedBn(rows).toFixed(1),
    publishedShare: pct(publishedBn(rows), c.wholeLifeCostBn),
    counts: RATINGS.map((r) => ofRating(rows, r)),
  };
});
const CATEGORY_CHART = {
  categories: CATEGORIES.map((c) => c.name).join(", "),
  reported: CATEGORIES.map((c) => c.reported).join(", "),
  published: CATEGORIES.map((c) => c.published).join(", "),
};
const MILITARY = CATEGORIES.find((c) => c.name === "Military");
check(MILITARY.publishedShare === Math.min(...CATEGORIES.map((c) => c.publishedShare)), "military publishes the smallest share");

// ---------------------------------------------------------------------------------------------
// Chart descriptions
// ---------------------------------------------------------------------------------------------
const listCounts = (counts) => RATINGS.map((r, i) => counts[i] + " " + r.toLowerCase()).join(", ");
const DEPT_ALT = "Stacked bars of delivery confidence ratings for the " + DEPT_SHOWN + " departments with the most " +
  "projects and the other " + otherDepts.length + " combined. Defence has " + MOD.projects + " projects: " +
  listCounts(MOD.counts) + ".";
const WHO_ALT = "Columns comparing the share of projects rated red, amber and green by NISTA (" + NISTA.projects +
  " projects: " + NISTA.pct.join("%, ") + "%) and by senior responsible owners (" + SRO.projects + " projects: " +
  SRO.pct.join("%, ") + "%).";
const FINISH_ALT = "Stacked columns of projects by planned end year and rating. " + FINISHING_BY_2026 +
  " projects are due to finish by the end of 2026, " + GREEN_BY_2026 + " of them rated green.";
const CATEGORY_ALT = "Bars comparing the reported and the published whole-life cost of each category: " +
  CATEGORIES.map((c) => c.name + " £" + c.reported + "bn reported, £" + c.published + "bn published").join("; ") + ".";
check(PROJECTS.every((p) => p.category !== "Military Capability" || p.department === "MOD"), "military projects are all Defence");
check(MILITARY.publishedShare < 100 / 3, "military publishes less than a third of its cost");
const redShare = (c) => c.counts[0] / c.projects;
const MILITARY_RED_PCT = pct(MILITARY.counts[0], MILITARY.projects);
const OTHER_RED_MAX = Math.max(...CATEGORIES.filter((c) => c !== MILITARY).map(redShare));
check(redShare(MILITARY) > 0.3 && redShare(MILITARY) < 0.34, "one in three military projects is red");
check(redShare(MILITARY) / OTHER_RED_MAX >= 2, "twice the red rate of any other category");
const CATEGORY_SHARES = CATEGORIES.map((c) => shares(c.counts));
const CATEGORY_MIX = {
  categories: CATEGORIES.map((c) => c.name).reverse().join(", "),
  values: RATINGS.map((_, i) => CATEGORY_SHARES.map((s) => s[i]).reverse().join(", ")),
};
const CATEGORY_MIX_ALT = "100% stacked bars of ratings by category: " + CATEGORIES.map((c, k) =>
  c.name + " " + RATINGS.map((r, i) => CATEGORY_SHARES[k][i] + "% " + r.toLowerCase()).join(", ")).join("; ") + ".";
