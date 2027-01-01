// QEC below threshold: the facts, fits and checks behind every number in the deck.
// Runs once in presentlib's QuickJS sandbox while the deck compiles.
//   data/zenodo-logical-errors.json  shots and logical errors per memory experiment (tools/fetch_zenodo.py)
//   data/zenodo-patches.json         qubit coordinates of each surface code patch (same script)
//   data/published.json              values quoted from the papers, with where each appears
//   references.json                  the bibliography; footnotes and the reference slide come from it
// Every number on the slides is computed or checked here. The build stops if a recomputed value does
// not reconcile with the published one. figures.js turns these values into chart and drawing geometry.

const PUB = loadJSON("data/published.json");
const ZEN = loadJSON("data/zenodo-logical-errors.json");
ZEN.rows = ZEN.rows.map((r) => Object.fromEntries(ZEN.columns.map((c, i) => [c, r[i]])));
const LAYOUT = loadJSON("data/zenodo-patches.json");
const BIB = loadJSON("references.json").references;
const P25 = PUB.qec2025, P23 = PUB.qec2023, BB = PUB.bravyi2024;
const D = P25.eps.distances;                                  // [3, 5, 7]
const [LIBRA, MATCHING] = ZEN.sources["2025"].decoders;
const TN = ZEN.sources["2023"].decoders[0];

function check(ok, what) {
  if (!ok) throw new Error("qec-threshold does not reconcile: " + what);
}
const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const within = (a, b, tol) => Math.abs(a - b) <= tol + 1e-12;

// ---------------------------------------------------------------------------------------------
// Fits. These mirror tools/fit_lambda.py line for line; the fitting-code slide quotes that file.
// ---------------------------------------------------------------------------------------------
function weightedLine(x, y, w) {
  const sw = sum(w);
  const xm = sum(w.map((wi, i) => wi * x[i])) / sw;
  const ym = sum(w.map((wi, i) => wi * y[i])) / sw;
  const sxx = sum(w.map((wi, i) => wi * (x[i] - xm) ** 2));
  const m = sum(w.map((wi, i) => wi * (x[i] - xm) * (y[i] - ym))) / sxx;
  const chi2 = sum(w.map((wi, i) => wi * (y[i] - ym - m * (x[i] - xm)) ** 2));
  return { m, sm: 1 / Math.sqrt(sxx), chi2, c: ym - m * xm };
}

// One code and basis: ln(1 - 2 p_L) = c + t ln(1 - 2 eps), weighted by the binomial variance of p_L.
function errorPerCycle(rounds, shots, errors) {
  const x = [], y = [], w = [];
  rounds.forEach((t, i) => {
    const n = shots[i], p = errors[i] / n;
    x.push(t);
    y.push(Math.log(1 - 2 * p));
    w.push((1 - 2 * p) ** 2 * n / (4 * p * (1 - p)));
  });
  const f = weightedLine(x, y, w);
  const sm = f.sm * Math.max(1, Math.sqrt(f.chi2 / (x.length - 2)));   // drift: excess residuals
  return { eps: (1 - Math.exp(f.m)) / 2, sigma: Math.exp(f.m) * sm / 2 };
}

// ln eps_d against x = (d + 1) / 2; the slope is m = -ln Lambda and the intercept is ln A.
function fitLambda(distances, eps, sigma) {
  const x = distances.map((d) => (d + 1) / 2);
  const f = weightedLine(x, eps.map(Math.log), eps.map((e, i) => (e / sigma[i]) ** 2));
  return { lambda: Math.exp(-f.m), sigma: Math.exp(-f.m) * f.sm, lnA: f.c, at: (d) => Math.exp(f.c + f.m * (d + 1) / 2) };
}

// Average over codes and bases; the uncertainty of the mean is sqrt(sum sigma_i^2) / n (SI, section VI).
function meanEps(fits) {
  const n = fits.length;
  return { eps: sum(fits.map((f) => f.eps)) / n, sigma: Math.sqrt(sum(fits.map((f) => f.sigma ** 2))) / n, n };
}

// Fit each patch and basis separately, then average per distance, as the papers do.
function byDistance(experiment, decoder, firstRound = 0) {
  const groups = {};
  ZEN.rows.filter((r) => r.experiment === experiment && r.decoder === decoder && r.rounds >= firstRound).forEach((r) => {
    const key = r.distance + "|" + r.patch + "|" + r.basis;
    (groups[key] = groups[key] || []).push(r);
  });
  const fits = {};
  Object.keys(groups).sort().forEach((key) => {
    const runs = groups[key].sort((a, b) => a.rounds - b.rounds);
    const d = runs[0].distance;
    const f = errorPerCycle(runs.map((r) => r.rounds), runs.map((r) => r.shots), runs.map((r) => r.errors));
    (fits[d] = fits[d] || []).push(Object.assign(f, { patch: runs[0].patch, basis: runs[0].basis }));
  });
  const out = {};
  Object.keys(fits).forEach((d) => { out[d] = Object.assign(meanEps(fits[d]), { fits: fits[d] }); });
  return out;
}

// ---------------------------------------------------------------------------------------------
// Reconcile. Recompute what the open data allows and compare it with the papers.
// ---------------------------------------------------------------------------------------------
const E = P25.eps;
const NN = { eps: E.nn.value, sigma: E.nn.sigma };
const FIT_NN = fitLambda(D, NN.eps, NN.sigma);
check(within(FIT_NN.lambda, P25.lambda.nn.value, P25.lambda.nn.sigma),
  `Lambda fitted to SI Table S1 (neural network), ${FIT_NN.lambda.toFixed(3)}, is not ${P25.lambda.nn.value} ± ${P25.lambda.nn.sigma}`);
const FIT_LIBRA_PUB = fitLambda(D, E.libra.value, E.libra.sigma);
check(within(FIT_LIBRA_PUB.lambda, P25.lambda.libra.value, P25.lambda.libra.sigma), "Lambda fitted to SI Table S1 (Libra)");

// SI Table S7 lists the neural-network fit for every grid and basis; their means are Table S1.
D.forEach((d, i) => {
  const rows = P25.nnPerGrid.rows.filter((r) => r[1] === d);
  const m = meanEps(rows.flatMap((r) => [{ eps: r[2], sigma: r[3] }, { eps: r[4], sigma: r[5] }]));
  check(within(m.eps, NN.eps[i], 0.005e-3), `Table S7 mean for d = ${d} (${m.eps}) is not Table S1's ${NN.eps[i]}`);
  check(within(m.sigma, NN.sigma[i], 0.005e-3), `Table S7 uncertainty for d = ${d}`);
});

// Shots: every 2025 experiment has 50,000 shots per basis; 2023 has the same.
ZEN.rows.forEach((r) => check(r.shots === P25.cycles.shotsPerBasis, `${r.experiment} ${r.patch} ${r.basis} r${r.rounds} has ${r.shots} shots`));

const ZL = byDistance("2025", LIBRA);           // Libra, recomputed from Zenodo
const ZM = byDistance("2025", MATCHING);        // correlated matching, recomputed from Zenodo
const Z23 = byDistance("2023", TN, P23.fitFrom);
// Patches averaged: nine distance-3, four distance-5 and one distance-7, each in two bases.
check(ZL[3].n === 18 && ZL[5].n === 8 && ZL[7].n === 2, "the 2025 patch and basis count");
check(Z23[3].n === 8 && Z23[5].n === 2, "the 2023 patch and basis count");
D.forEach((d, i) => {
  const z = ZL[d], tol = Math.hypot(z.sigma, E.libra.sigma[i]);
  check(within(z.eps, E.libra.value[i], tol),
    `Libra eps_${d} from Zenodo, ${(z.eps * 1e3).toFixed(3)}e-3, differs from Table S1's ${E.libra.value[i] * 1e3}e-3 by more than ${(tol * 1e3).toFixed(3)}e-3`);
});
const FIT_ZL = fitLambda(D, D.map((d) => ZL[d].eps), D.map((d) => ZL[d].sigma));
check(within(FIT_ZL.lambda, P25.lambda.libra.value, P25.lambda.libra.sigma),
  `Lambda from the Zenodo Libra predictions, ${FIT_ZL.lambda.toFixed(3)}, is not ${P25.lambda.libra.value} ± ${P25.lambda.libra.sigma}`);
const FIT_ZM = fitLambda(D, D.map((d) => ZM[d].eps), D.map((d) => ZM[d].sigma));
[[3, P23.eps3], [5, P23.eps5]].forEach(([d, [v, s]]) => {
  const z = Z23[d], tol = Math.hypot(z.sigma, s);
  check(within(z.eps, v, tol), `2023 eps_${d} from Zenodo, ${(z.eps * 100).toFixed(3)}%, is not ${v * 100}% ± ${(tol * 100).toFixed(3)}%`);
});
// 2023: Lambda_{3/5} = eps_3 / eps_5, with the two uncertainties in quadrature.
const L23 = P23.eps3[0] / P23.eps5[0];
const L23_SIGMA = L23 * Math.hypot(P23.eps3[1] / P23.eps3[0], P23.eps5[1] / P23.eps5[0]);
check(within((1 - P23.eps5[0] / P23.eps3[0]) * 100, P23.relativeReductionPct, 0.5), "2023 relative reduction of about 4%");

// Qubit counts. A distance-d surface code uses d^2 data and d^2 - 1 measure qubits.
const qubits = (d) => 2 * d * d - 1;
const Q7 = P25.qubitsD7;
check(Q7.data === 49 && Q7.measure === 48 && Q7.data + Q7.measure + Q7.leakageRemoval === Q7.total && qubits(7) === 97, "distance-7 qubit count");
const PATCHES = LAYOUT.patches;
PATCHES.forEach((p) => check(p.data.length === p.distance ** 2 && p.measure.length === p.distance ** 2 - 1, "qubits in patch " + p.patch));
check(PATCHES.filter((p) => p.distance === 3).length === 9 && PATCHES.filter((p) => p.distance === 5).length === 4, "patch count");

// Extrapolation of the neural-network fit (Outlook: 10^-6 needs distance 27 and 1,457 qubits).
const TARGET = P25.extrapolation.target;
const D_FAR = Array.from({ length: 13 }, (_, i) => 3 + 2 * i);   // 3, 5, ..., 27
const D_TARGET = D_FAR.find((d) => FIT_NN.at(d) < TARGET);
check(D_TARGET === P25.extrapolation.distance && qubits(D_TARGET) === P25.extrapolation.qubits,
  `first distance below 10^-6 is ${D_TARGET} (${qubits(D_TARGET)} qubits), not ${P25.extrapolation.distance}`);
// Halving p multiplies Lambda by two, so eps_d falls by 2^((d+1)/2): 2^14 at d = 27.
const HALVING = 2 ** ((D_TARGET + 1) / 2);
check(Math.floor(Math.log10(HALVING)) === P25.halving.orders, "four orders of magnitude from halving p");
// The same halving if the power of p were the fraction of (d + 1)/2 fitted under injected errors.
const HALVING_80 = 2 ** (P25.limits.powerLawFraction * (D_TARGET + 1) / 2);
const LT = P25.lifetime;
const RT = P25.realTime;
check(within(LT.logical[0] / LT.best[0], LT.factor[0], LT.factor[1]), "logical lifetime over the best physical qubit");
// Bivariate bicycle [[144,12,12]]: n data and n check qubits. Twelve distance-11 surface code patches for comparison.
const BB_TOTAL = 2 * BB.code.n;
const SC_D = 11, SC_TOTAL = BB.code.k * qubits(SC_D);
check(BB_TOTAL === BB.physical && qubits(SC_D) === BB.surfaceD11Rate && Math.round(SC_TOTAL / BB_TOTAL) === BB.saving, "qLDPC comparison");
// Six buses plus one control line; seven CNOT layers inside the depth-8 cycle.
check(BB.connectionsPerQubit === BB.degree + 1 && BB.cnotLayers === BB.depth - 1, "qLDPC hardware figures");
// Physical qubits per logical qubit, drawn to scale on the overhead slide.
const PER_LOGICAL = { bb: BB_TOTAL / BB.code.k, sc: qubits(SC_D), scale: 1.2 };
check(Number.isInteger(PER_LOGICAL.bb) && PER_LOGICAL.sc * BB.code.k === SC_TOTAL, "qubits per logical qubit");


// Component errors of the 105-qubit processor (SI Table S5); T1 and T2 agree with the main text.
const COMP = P25.components;
check(COMP.T1[0] === P25.coherence.T1 && COMP.T2cpmg[0] === P25.coherence.T2cpmg, "Table S5 coherence against the main text");
check(within(COMP.cycleNs / 1000, RT.cycleTime, 0.05), "Table S5 cycle time against the 1.1 us cycle");
// The 1/Lambda error budget (SI Table S6, 72-qubit processor): each contribution is weight x error,
// they add to 1/Lambda = 1/2.25, which overpredicts the measured 1.97 by about 14%; the CZ rows make
// about 60% of it and leakage plus stray interactions the 17% the main text quotes.
const BUDGET = P25.budget;
BUDGET.rows.forEach(([name, p, w, c]) => check(within(p * w, c, 0.0012), `budget row ${name}: ${p} x ${w} is not ${c}`));
const INV_LAMBDA = sum(BUDGET.rows.map((r) => r[3]));
check(within(1 / INV_LAMBDA, BUDGET.lambdaLinear, 0.01), `the budget adds to Lambda = ${(1 / INV_LAMBDA).toFixed(3)}, not ${BUDGET.lambdaLinear}`);
check(within(BUDGET.lambdaExpt, P25.limits.cmLambda72[0], 1e-9), "measured Lambda with correlated matching");
check(Math.round((BUDGET.lambdaLinear / BUDGET.lambdaExpt - 1) * 100) === BUDGET.overpredictPct, "budget overprediction");
check(Math.round((BUDGET.lambdaLinear / BUDGET.lambdaExpt - 1) * 100) === P25.limits.budgetExcessPct, "overprediction against the main text");
const SHARE = (names) => sum(BUDGET.rows.filter((r) => names.includes(r[0])).map((r) => r[4]));
check(Math.abs(SHARE(["CZ gates", "CZ crosstalk", "CZ leakage"]) - BUDGET.czSharePct) <= 3, "CZ share of the budget");
check(SHARE(["CZ crosstalk", "CZ leakage", "Leakage from heating"]) === P25.limits.budgetLeakageStrayPct, "leakage and stray share");
check(sum(BUDGET.rows.map((r) => r[4])) === 100, "budget shares add to 100%");
// Physical lifetimes in cycles, for the opening slide: median and best physical qubit over one cycle.
const LIFE_CYCLES = [Math.round(LT.median[0] / RT.cycleTime), Math.round(LT.best[0] / RT.cycleTime)];
check(LIFE_CYCLES[0] === 77 && LIFE_CYCLES[1] === 108, "lifetimes in cycles");

// ---------------------------------------------------------------------------------------------
// Number formats
// ---------------------------------------------------------------------------------------------
const SUP = { "-": "⁻", "0": "⁰", "1": "¹", "2": "²", "3": "³", "4": "⁴", "5": "⁵", "6": "⁶", "7": "⁷", "8": "⁸", "9": "⁹" };
const pow10 = (e) => "10" + String(e).split("").map((c) => SUP[c]).join("");
const minus = (s) => s.replace(/-/g, "−");
const fx = (v, d = 2) => minus(v.toFixed(d));
// "(6.50 ± 0.06) × 10⁻³" with a fixed exponent, so a column of values lines up
const pm = (v, s, e = -3, d = 2) => `(${fx(v / 10 ** e, d)} ± ${fx(s / 10 ** e, d)}) × ${pow10(e)}`;
const sci = (v, d = 1) => { const e = Math.floor(Math.log10(v)); return `${fx(v / 10 ** e, d)} × ${pow10(e)}`; };
const pct = (v, d = 3) => (v * 100).toFixed(d) + "%";
const grp = (n) => Math.round(n).toLocaleString("en-US");

// ---------------------------------------------------------------------------------------------
// Footnotes and references, numbered in the order of references.json
// ---------------------------------------------------------------------------------------------
const REF_NO = {};
BIB.forEach((r, i) => { REF_NO[r.id] = i + 1; });
const ref = (id) => { check(REF_NO[id], "unknown reference " + id); return REF_NO[id]; };
const DISCLAIMER = "An independent talk built with presentlib from published papers and open data. It is not affiliated with or " +
  "endorsed by Google Quantum AI, its collaborators or any other cited group, and it shows no lab or company logo.";
// foot("qec2025: SI Table S1", "zenodo2025") gives "[1] … SI Table S1. [2] …" plus the short disclaimer.
function foot(...items) {
  return items.map((it) => {
    const [id, detail] = it.split(/:\s*/);
    const r = BIB[ref(id) - 1];
    return `[${ref(id)}] ${r.short}${detail ? ", " + detail : ""}`;
  }).join(" · ") + ". Independent talk, not endorsed by the cited groups.";
}
const BIBLIO = BIB.map((r, i) => ({
  n: i + 1,
  // Author lists that end in an initial already carry the full stop.
  head: `${r.authors.replace(/\.$/, "")}. ${r.title}.`,
  where: [r.journal + (r.volume ? " " + r.volume : "") + (r.pages ? ", " + r.pages : "") + ` (${r.year})`,
    r.doi ? "doi:" + r.doi : "", r.arxiv ? "arXiv:" + r.arxiv : ""].filter(Boolean).join(". ") + ".",
  note: r.note,
}));

// ---------------------------------------------------------------------------------------------
// Palette, mirrored from styles.css :root for the drawings figures.js makes as inline SVG.
// ---------------------------------------------------------------------------------------------
const INK = { text: "#1b1f24", muted: "#59626c", subtle: "#8c949c", border: "#dfe3e7", surface: "#f4f6f8",
  primary: "#2a62b8", teal: "#0e9480", orange: "#d4652a", navy: "#1d2a3a", neutral: "#c9cfd5", background: "#ffffff",
  purple: "#6a4cc2", zcheck: "#d5e1f2", xcheck: "#f2e3cc",
  primaryWash: "#eef2f9" };   // primary at 8% on white, as a solid colour
