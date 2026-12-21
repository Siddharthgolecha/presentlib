// QEC below threshold: build-time figures for deck.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles.
//   data/zenodo-logical-errors.json  shots and logical errors per memory experiment (tools/fetch_zenodo.py)
//   data/zenodo-patches.json         qubit coordinates of each surface code patch (same script)
//   data/published.json              values quoted from the papers, with where each appears
//   references.json                  the bibliography; footnotes and the reference slide come from it
// Every number on the slides is computed or checked here. The build stops if a recomputed value does
// not reconcile with the published one.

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
  }).join(" · ") + ". Independent talk, not affiliated with or endorsed by the cited groups.";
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
// Palette, mirrored from the theme tokens in styles.css for drawings made as inline SVG.
// ---------------------------------------------------------------------------------------------
const INK = { text: "#1b1f24", muted: "#59626c", subtle: "#8c949c", border: "#dfe3e7", surface: "#f4f6f8",
  primary: "#2a62b8", teal: "#0e9480", orange: "#d4652a", navy: "#1d2a3a", neutral: "#c9cfd5", background: "#ffffff" };

// ---------------------------------------------------------------------------------------------
// Chart geometry. Overlays (direct labels, the Lambda steps) are placed from the same plot-area
// fractions and log bounds the chart uses, so they sit on the points in PowerPoint and the preview.
// ---------------------------------------------------------------------------------------------
function logChart(box, plot, cats, lo, hi) {
  const px = box.x + box.w * plot.x, py = box.y + box.h * plot.y, pw = box.w * plot.w, ph = box.h * plot.h;
  return {
    box, plot, px, py, pw, ph, lo, hi,
    x: (i) => px + pw * (i + 0.5) / cats,
    y: (v) => py + ph * (1 - (Math.log(v) - Math.log(lo)) / (Math.log(hi) - Math.log(lo))),
  };
}
// The decade bounds the chart picks for itself: 10^floor(log10 min) to 10^ceil(log10 max), error bars included.
function decades(values, sigmas) {
  const lo = Math.min(...values.map((v, i) => v - (sigmas ? sigmas[i] : 0)));
  const hi = Math.max(...values.map((v, i) => v + (sigmas ? sigmas[i] : 0)));
  return [10 ** Math.floor(Math.log10(lo)), 10 ** Math.ceil(Math.log10(hi))];
}
const r1 = (v) => Math.round(v * 10) / 10;
// Gridlines and 10^n labels drawn beside a chart whose value axis is hidden: PowerPoint and the preview
// print log-axis labels as decimals or as 1E-07, so the deck sets them in its own notation. A chart that
// spans at most two decades also gets lighter lines at 2 and 5 times each power of ten.
function decadeGrid(g) {
  const lines = [], e0 = Math.round(Math.log10(g.lo)), e1 = Math.round(Math.log10(g.hi));
  for (let e = e0; e <= e1; e++) {
    lines.push({ y: r1(g.y(10 ** e)), label: pow10(e), major: true });
    if (e < e1 && e1 - e0 <= 2) [2, 5].forEach((k) => lines.push({ y: r1(g.y(k * 10 ** e)), label: `${k} × ${pow10(e)}`, major: false }));
  }
  return lines.map((l) => Object.assign(l, { x: r1(g.px), w: r1(g.pw), lx: r1(g.px - 66) }));
}
const list = (xs, d = 7) => xs.map((v) => +v.toPrecision(d)).join(", ");

// ---------------------------------------------------------------------------------------------
// Cover: the distance-7 patch from the Zenodo metadata. One tile per stabiliser: a square through the
// four data qubits around each weight-4 measure qubit, a triangle for the weight-2 ones on the edge.
// ---------------------------------------------------------------------------------------------
const COVER = (() => {
  const p = PATCHES.find((q) => q.distance === 7);
  const key = (q) => q[0] + "," + q[1], data = new Set(p.data.map(key));
  const qs = p.data.concat(p.measure), r0 = Math.min(...qs.map((q) => q[0])), c0 = Math.min(...qs.map((q) => q[1]));
  const span = Math.max(Math.max(...qs.map((q) => q[0])) - r0, Math.max(...qs.map((q) => q[1])) - c0);
  const at = (q) => `${q[1] - c0},${q[0] - r0}`;
  let weight4 = 0, weight2 = 0;
  const tiles = p.measure.map((m) => {
    const around = [[m[0] - 1, m[1]], [m[0], m[1] + 1], [m[0] + 1, m[1]], [m[0], m[1] - 1]].filter((q) => data.has(key(q)));
    if (around.length === 4) weight4++;
    else if (around.length === 2) weight2++;
    const pts = around.length === 4 ? around : around.concat([m]);
    return `<polygon points="${pts.map(at).join(" ")}" fill="${INK.primary}" fill-opacity="${around.length === 4 ? 0.16 : 0.08}" stroke="${INK.background}" stroke-width="0.06"/>`;
  }).join("");
  check(weight4 === 36 && weight2 === 12, `distance-7 stabilisers: ${weight4} weight-4 and ${weight2} weight-2`);
  const dot = (q, r, fill) => `<circle cx="${q[1] - c0}" cy="${q[0] - r0}" r="${r}" fill="${fill}"/>`;
  return {
    viewBox: `-0.6 -0.6 ${span + 1.2} ${span + 1.2}`, weight4, weight2,
    svg: tiles + p.measure.map((q) => dot(q, 0.2, INK.teal)).join("") + p.data.map((q) => dot(q, 0.24, INK.navy)).join(""),
  };
})();

// ---------------------------------------------------------------------------------------------
// Slide: logical error per cycle against code distance
// ---------------------------------------------------------------------------------------------
const MAIN_BOX = { x: 40, y: 112, w: 470, h: 372 };
const MAIN_PLOT = { x: 0.17, y: 0.04, w: 0.8, h: 0.8 };
const MAIN = (() => {
  const all = NN.eps.concat(D.map((d) => ZL[d].eps)), sig = NN.sigma.concat(D.map((d) => ZL[d].sigma));
  const [lo, hi] = decades(all, sig);
  const g = logChart(MAIN_BOX, MAIN_PLOT, 3, lo, hi);
  // the factor between neighbouring neural-network points, placed between them
  const steps = [0, 1].map((i) => ({
    x: r1((g.x(i) + g.x(i + 1)) / 2 - 30), y: r1((g.y(NN.eps[i]) + g.y(NN.eps[i + 1])) / 2 + 6),
    t: "÷ " + (NN.eps[i] / NN.eps[i + 1]).toFixed(2),
  }));
  const labels = D.map((d, i) => ({ x: r1(g.x(i) - 80), y: r1(g.y(NN.eps[i]) + 8), v: fx(NN.eps[i] * 1e3) }))
    .concat(D.map((d, i) => ({ x: r1(g.x(i) + 8), y: r1(g.y(ZL[d].eps) - 24), v: fx(ZL[d].eps * 1e3), teal: true })));
  return {
    lo, hi, steps, labels, grid: decadeGrid(g), top: r1(g.py),
    nn: list(NN.eps), nnErr: list(NN.sigma),
    zl: list(D.map((d) => ZL[d].eps)), zlErr: list(D.map((d) => ZL[d].sigma)),
    alt: `Line chart on a logarithmic axis of logical error per cycle against code distance 3, 5 and 7. Neural-network decoder: ` +
      D.map((d, i) => `d = ${d}, ${pm(NN.eps[i], NN.sigma[i])}`).join("; ") + `. Libra recomputed from the Zenodo data: ` +
      D.map((d) => `d = ${d}, ${pm(ZL[d].eps, ZL[d].sigma)}`).join("; ") + `. Error bars are one standard deviation.`,
  };
})();
// Table rows beside the chart
const MAIN_ROWS = D.map((d, i) => ({
  d, q: qubits(d), patches: PATCHES.filter((p) => p.distance === d).length,
  nn: pm(NN.eps[i], NN.sigma[i]), zl: pm(ZL[d].eps, ZL[d].sigma), lib: pm(E.libra.value[i], E.libra.sigma[i]),
}));

// Where the codes sit: every patch outlined on the distance-7 patch's qubits (Zenodo metadata.json).
const ATLAS = (() => {
  const all = PATCHES.find((p) => p.distance === 7);
  const rs = all.data.concat(all.measure).map((q) => q[0]), cs = all.data.concat(all.measure).map((q) => q[1]);
  const r0 = Math.min(...rs) - 1, c0 = Math.min(...cs) - 1, rows = Math.max(...rs) - r0 + 1, cols = Math.max(...cs) - c0 + 1;
  const dot = (q, r, fill) => `<circle cx="${q[1] - c0}" cy="${q[0] - r0}" r="${r}" fill="${fill}"/>`;
  const outline = (p) => {
    const pts = [p.data.reduce((a, q) => (q[0] < a[0] ? q : a)), p.data.reduce((a, q) => (q[1] > a[1] ? q : a)),
      p.data.reduce((a, q) => (q[0] > a[0] ? q : a)), p.data.reduce((a, q) => (q[1] < a[1] ? q : a))];
    return `<polygon points="${pts.map((q) => `${q[1] - c0},${q[0] - r0}`).join(" ")}" fill="${INK.primary}" fill-opacity="0.07" stroke="${INK.primary}" stroke-width="0.12" stroke-linejoin="round"/>`;
  };
  return [3, 5, 7].map((d) => ({
    d, rows, cols, n: PATCHES.filter((p) => p.distance === d).length,
    svg: PATCHES.filter((p) => p.distance === d).map(outline).join("") +
      all.measure.map((q) => dot(q, 0.2, INK.neutral)).join("") + all.data.map((q) => dot(q, 0.26, INK.navy)).join(""),
  }));
})();

// ---------------------------------------------------------------------------------------------
// Slide: the scaling law and its extrapolation
// ---------------------------------------------------------------------------------------------
const FAR_BOX = { x: 456, y: 104, w: 464, h: 308 };
const FAR_PLOT = { x: 0.12, y: 0.06, w: 0.86, h: 0.78 };
const FAR = (() => {
  const fit = D_FAR.map((d) => FIT_NN.at(d));
  const [lo, hi] = decades(fit.concat(NN.eps), null);
  const g = logChart(FAR_BOX, FAR_PLOT, D_FAR.length, lo, hi);
  const i7 = D_FAR.indexOf(7), iT = D_FAR.indexOf(D_TARGET);
  return {
    lo, hi, fit: list(fit, 5), cats: D_FAR.join(", "), grid: decadeGrid(g), top: r1(g.py),
    // shade from halfway between d = 7 and d = 9 to the right edge of the plot
    band: { x: r1((g.x(i7) + g.x(i7 + 1)) / 2), y: r1(g.py), w: r1(g.px + g.pw - (g.x(i7) + g.x(i7 + 1)) / 2), h: r1(g.ph) },
    target: { x: r1(g.x(iT) - 118), y: r1(g.y(FIT_NN.at(D_TARGET)) + 6) },
    alt: `Logical error per cycle against code distance on a logarithmic axis. Measured neural-network values at d = 3, 5 and 7, ` +
      `and the fitted line extrapolated to d = 27, where it reaches ${sci(FIT_NN.at(D_TARGET))} per cycle, below the 10⁻⁶ line.`,
  };
})();
const FAR_ROWS = [7, 11, 15, 19, 23, 27].map((d) => ({ d, q: grp(qubits(d)), e: sci(FIT_NN.at(d)), measured: d <= 7 }));

// ---------------------------------------------------------------------------------------------
// Slide: from raw shots to Lambda (logical fidelity decay, Zenodo, Libra)
// ---------------------------------------------------------------------------------------------
const ROUNDS = [...new Set(ZEN.rows.filter((r) => r.experiment === "2025").map((r) => r.rounds))].sort((a, b) => a - b);
const DECAY = D.map((d) => {
  const runs = ZEN.rows.filter((r) => r.experiment === "2025" && r.decoder === LIBRA && r.distance === d);
  // F = 1 - 2 p_L, with p_L averaged over patches and bases at each number of cycles
  const f = ROUNDS.map((t) => { const at = runs.filter((r) => r.rounds === t); return 1 - 2 * sum(at.map((r) => r.errors / r.shots)) / at.length; });
  return { d, values: list(f, 5), last: f[f.length - 1] };
});
const DECAY_RANGE = decades(DECAY.map((s) => s.last).concat([1]), null);
const DECAY_BOX = { x: 564, y: 102, w: 356, h: 200 }, DECAY_PLOT = { x: 0.12, y: 0.04, w: 0.76, h: 0.78 };
const DECAY_LABELS = (() => {
  const g = logChart(DECAY_BOX, DECAY_PLOT, ROUNDS.length, DECAY_RANGE[0], DECAY_RANGE[1]);
  return DECAY.map((s) => ({ d: s.d, x: r1(g.x(ROUNDS.length - 1) + 6), y: r1(g.y(s.last) - 6) }));
})();
const SHOTS = sum(ZEN.rows.filter((r) => r.experiment === "2025" && r.decoder === LIBRA).map((r) => r.shots));
const RUNS = ZEN.rows.filter((r) => r.experiment === "2025" && r.decoder === LIBRA).length;

// ---------------------------------------------------------------------------------------------
// Slide: 2023 against 2025
// ---------------------------------------------------------------------------------------------
const STEP_BOX = { x: 40, y: 112, w: 420, h: 344 };
const STEP_PLOT = { x: 0.17, y: 0.05, w: 0.8, h: 0.78 };
const STEP = (() => {
  const v23 = [P23.eps3[0], P23.eps5[0]], s23 = [P23.eps3[1], P23.eps5[1]];
  const [lo, hi] = decades(v23.concat(NN.eps), s23.concat(NN.sigma));
  const g = logChart(STEP_BOX, STEP_PLOT, 3, lo, hi);
  return {
    lo, hi, v23: list(v23), s23: list(s23), grid: decadeGrid(g), top: r1(g.py),
    l23: { x: r1(g.x(0.5) - 70), y: r1(g.y(v23[0]) - 30) }, l25: { x: r1(g.x(1) - 116), y: r1(g.y(NN.eps[1]) + 4) },
    alt: `Logical error per cycle against code distance, logarithmic axis. 2023: d = 3 ${pct(v23[0])}, d = 5 ${pct(v23[1])}. ` +
      `2025: d = 3 ${pct(NN.eps[0])}, d = 5 ${pct(NN.eps[1])}, d = 7 ${pct(NN.eps[2])}.`,
  };
})();
// Bar charts list their first category at the bottom, so the logical qubit comes last to sit on top.
const LIFE = { values: [LT.median[0], LT.best[0], LT.logical[0]].join(", "), errs: [LT.median[1], LT.best[1], LT.logical[1]].join(", ") };

// ---------------------------------------------------------------------------------------------
// Slide: decoders
// ---------------------------------------------------------------------------------------------
const DECODERS = [
  { name: "Correlated matching (Zenodo)", v: FIT_ZM.lambda, s: FIT_ZM.sigma, how: "recomputed" },
  { name: "Libra (Zenodo)", v: FIT_ZL.lambda, s: FIT_ZL.sigma, how: "recomputed" },
  { name: "Libra (paper)", v: P25.lambda.libra.value, s: P25.lambda.libra.sigma, how: "published" },
  { name: "Neural network (paper)", v: P25.lambda.nn.value, s: P25.lambda.nn.sigma, how: "published" },
];
// Horizontal bars: value labels sit past the end of each error bar, since a native data label would
// sit on the error bar's cap. The first category is drawn at the bottom.
function barLabels(box, plot, max, values, errs, text) {
  const px = box.x + box.w * plot.x, py = box.y + box.h * plot.y, pw = box.w * plot.w, ph = box.h * plot.h, n = values.length;
  const xAt = (v) => px + pw * v / max;
  return {
    xAt, px, py, pw, ph,
    labels: values.map((v, i) => ({ x: r1(xAt(v + errs[i]) + 5), y: r1(py + ph * (1 - (i + 0.5) / n) - 6.5), t: text(v, errs[i], i) })),
  };
}
const DEC_BOX = { x: 40, y: 106, w: 440, h: 214 }, DEC_PLOT = { x: 0.37, y: 0.08, w: 0.5, h: 0.79 };
const DEC_BARS = barLabels(DEC_BOX, DEC_PLOT, 2.5, DECODERS.map((r) => r.v), DECODERS.map((r) => r.s),
  (v, s) => `${v.toFixed(2)} ± ${s.toFixed(2)}`);
const LIFE_BOX = { x: 484, y: 380, w: 436, h: 120 }, LIFE_PLOT = { x: 0.3, y: 0.04, w: 0.56, h: 0.78 };
const LIFE_BARS = barLabels(LIFE_BOX, LIFE_PLOT, 350, [LT.median[0], LT.best[0], LT.logical[0]], [LT.median[1], LT.best[1], LT.logical[1]],
  (v, s) => `${v} ± ${s} μs`);
const RT = P25.realTime;
// Throughput: the decoder must keep up with one cycle every 1.1 us.
const THROUGHPUT = { need: RT.cycleTime, nn: RT.nnPerCycle, ratio: RT.nnPerCycle / RT.cycleTime };
const MEASURE_PER_CYCLE = [5, 7, D_TARGET].map((d) => ({ d, n: d * d - 1 }));

// ---------------------------------------------------------------------------------------------
// Slide: qLDPC against surface code overhead. One square per physical qubit, both to the same scale.
// ---------------------------------------------------------------------------------------------
function squares(n, cols, cell, gap, fill) {
  let d = "";
  for (let i = 0; i < n; i++) {
    const x = (i % cols) * (cell + gap), y = Math.floor(i / cols) * (cell + gap);
    d += `M${r1(x)} ${r1(y)}h${cell}v${cell}h-${cell}z`;
  }
  const rows = Math.ceil(n / cols);
  return { w: r1(cols * (cell + gap) - gap), h: r1(rows * (cell + gap) - gap), svg: `<path d="${d}" fill="${fill}"/>` };
}
const OVERHEAD = {
  bb: squares(BB_TOTAL, 24, 4, 1.4, INK.teal),
  sc: squares(SC_TOTAL, 72, 4, 1.4, INK.primary),
};

// ---------------------------------------------------------------------------------------------
// Slide: the stabiliser circuits, in the description format of the shared circuit.js component.
// Wires q0 to q3 are data qubits and q4 the measure qubit, the indices tools/stabilizer_qiskit.py
// uses. Both circuits share one column grid, so the Z check leaves the Hadamard columns empty.
// ---------------------------------------------------------------------------------------------
const DATA_WIRES = [0, 1, 2, 3], ANCILLA = 4;
function stabilizerSpec(basis) {
  const x = basis === "X";
  const h = x ? [{ gate: "H", on: ANCILLA }] : [];
  return {
    qubits: ["q_0", "q_1", "q_2", "q_3", "q_4"],
    steps: [
      [{ gate: "reset", on: ANCILLA, label: "|0⟩" }],
      h,
      ...DATA_WIRES.map((q) => [x ? { gate: "CNOT", control: ANCILLA, target: q } : { gate: "CNOT", control: q, target: ANCILLA }]),
      h,
      [{ gate: "M", on: ANCILLA }],
    ],
    groups: [{ from: 2, to: 5, label: x ? "q₄ controls, data targets" : "data controls, q₄ targets" }],
  };
}
const Z_CHECK = stabilizerSpec("Z"), X_CHECK = stabilizerSpec("X");

// The drawn circuits, simulated on real amplitudes (H and CNOT keep them real). qcircuit.gate() reads
// each gate exactly as the drawing does. The ancilla must return the data parity: Z parity on all 16
// basis states, X parity on all 16 products of |+> and |->, and 0 on (|0000> + |1111>)/sqrt(2).
function ancillaOne(spec, prepare) {
  const n = spec.qubits.length;
  let psi = new Float64Array(1 << n);
  psi[0] = 1;
  const H = (s, q) => {
    const o = new Float64Array(s.length), b = 1 << q;
    for (let i = 0; i < s.length; i++) {
      if (!s[i]) continue;
      const a = s[i] * Math.SQRT1_2;
      if (i & b) { o[i ^ b] += a; o[i] -= a; } else { o[i] += a; o[i | b] += a; }
    }
    return o;
  };
  const CX = (s, c, t) => { const o = new Float64Array(s.length); s.forEach((v, i) => { o[(i >> c) & 1 ? i ^ (1 << t) : i] += v; }); return o; };
  const X = (s, q) => { const o = new Float64Array(s.length); s.forEach((v, i) => { o[i ^ (1 << q)] = v; }); return o; };
  psi = prepare({ H, CX, X }, psi);
  let p1 = null;
  spec.steps.forEach((col, j) => col.forEach((g) => {
    const x = qcircuit.gate(g, j, n);
    if (x.kind === "cnot") x.controls.forEach((c) => { psi = CX(psi, c, x.target); });
    else if (x.kind === "box" && x.label === "H") psi = H(psi, x.qubits[0]);
    else if (x.kind === "box" && x.label === "|0⟩") check(psi.every((v, i) => !((i >> x.qubits[0]) & 1) || Math.abs(v) < 1e-12), "ancilla starts in |0>");
    else if (x.kind === "measure") p1 = psi.reduce((s, v, i) => s + ((i >> x.qubits[0]) & 1 ? v * v : 0), 0);
    else check(false, "unexpected gate " + g.gate);
  }));
  return p1;
}
for (let k = 0; k < 16; k++) {
  const bits = DATA_WIRES.filter((q) => (k >> q) & 1), parity = bits.length % 2;
  const z = ancillaOne(Z_CHECK, (op, s) => bits.reduce((t, q) => op.X(t, q), s));
  const x = ancillaOne(X_CHECK, (op, s) => DATA_WIRES.reduce((t, q) => op.H(bits.includes(q) ? op.X(t, q) : t, q), s));
  check(Math.abs(z - parity) < 1e-12 && Math.abs(x - parity) < 1e-12, `stabiliser parity for data ${k}`);
}
check(ancillaOne(Z_CHECK, (op, s) => [1, 2, 3].reduce((t, q) => op.CX(t, 0, q), op.H(s, 0))) < 1e-12, "code state passes the Z check");

// One weight-4 plaquette of the rotated code, drawn with native shapes: data qubits on the corners,
// the measure qubit in the middle, and the CNOT order of the circuits above.
const PLAQ = (() => {
  const x = 548, y = 352, s = 96, r = 9;
  const corners = [[x, y], [x + s, y], [x, y + s], [x + s, y + s]];
  const mid = [x + s / 2, y + s / 2];
  return {
    tile: { x, y, s }, r, mid,
    data: corners.map(([cx, cy], q) => ({ q, cx, cy,
      lx: cx + (cx < mid[0] ? -32 : 13), ly: cy - 7 })),
    order: corners.map(([cx, cy], q) => ({ n: q + 1, x: (cx + mid[0]) / 2 + (cx < mid[0] ? -14 : 4), y: (cy + mid[1]) / 2 - 7 })),
  };
})();
