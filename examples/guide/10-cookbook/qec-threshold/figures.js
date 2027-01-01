// QEC below threshold: geometry for the slides, computed from the values qec.js has checked.
// Fixed coordinates here are local to one figure's <stack>; the slides themselves are laid out by
// flow containers. Illustrations (the repetition code, the error on the patch) are marked as such on
// their slides and computed exactly here; nothing in this file adds a measured number.

const r1 = (v) => Math.round(v * 10) / 10;
const list = (xs, d = 7) => xs.map((v) => +v.toPrecision(d)).join(", ");

// ---------------------------------------------------------------------------------------------
// Slide order: every slide number on a slide or in the notes comes from here. Keep it in step with
// slides/*.html; each <slide name> appears once, in deck order. tools/fit_lambda.py checks it.
// ---------------------------------------------------------------------------------------------
const ORDER = `cover contents notation
  act-1 lifetime yardstick
  act-2 parity repetition pauli z-check x-check qiskit plaquette distance-3 grow detect decode
  act-3 scaling lambda-fan step-2023 improvements
  act-4 decay fit-code main-result recomputed atlas breakeven decoders real-time
  act-5 extrapolation cost budget leakage bursts power
  act-6 overhead close
  appendix-eps appendix-grids appendix-components appendix-2023 appendix-realtime appendix-fit references`.split(/\s+/);
const slideNo = (name) => {
  const i = ORDER.indexOf(name);
  if (i < 0) throw new Error(`slideNo: no slide named ${name} in ORDER`);
  return i + 1;
};

const ACTS = [
  { n: 1, q: "Why can't a qubit just keep its state?", slide: "act-1",
    b: `How long a physical qubit lasts, and how far its gates are from one error in a million cycles` },
  { n: 2, q: "How do you check a qubit without looking at it?", slide: "act-2",
    b: `Parity checks, bit and phase flips, the two check circuits, and the patch that runs them` },
  { n: 3, q: "When does bigger help?", slide: "act-3",
    b: `The surface-code scaling law, what Λ compounds to, and the 2023 attempt that landed at the threshold` },
  { n: 4, q: "Below threshold?", slide: "act-4",
    b: `From 18 million shots to Λ, the main result, the same result recomputed from the open data, and what decoding costs` },
  { n: 5, q: "What stands in the way?", slide: "act-5",
    b: `How far Λ = ${P25.lambda.nn.value} would have to carry, what it costs, and four limits` },
  { n: 6, q: "Is there a cheaper code?", slide: "act-6",
    b: `A bivariate bicycle code, what it would save, and what it would cost in hardware` },
];
for (const a of ACTS) a.at = slideNo(a.slide);
const APPENDIX_AT = slideNo("appendix-eps");

// ---------------------------------------------------------------------------------------------
// Log-scale charts with a drawn 10^n grid. PowerPoint and the preview print log-axis labels as 1E-3,
// so the value axis is hidden and the grid and labels are drawn in the chart's own <stack>, from the
// same plot-area fractions and bounds the chart uses.
// ---------------------------------------------------------------------------------------------
function logChart(w, h, plot, cats, lo, hi) {
  const px = w * plot.x, py = h * plot.y, pw = w * plot.w, ph = h * plot.h;
  return {
    w, h, plot, px, py, pw, ph, lo, hi,
    x: (i) => px + pw * (i + 0.5) / cats,
    y: (v) => py + ph * (1 - (Math.log(v) - Math.log(lo)) / (Math.log(hi) - Math.log(lo))),
  };
}
function decades(values, sigmas) {
  const lo = Math.min(...values.map((v, i) => v - (sigmas ? sigmas[i] : 0)));
  const hi = Math.max(...values.map((v, i) => v + (sigmas ? sigmas[i] : 0)));
  return [10 ** Math.floor(Math.log10(lo)), 10 ** Math.ceil(Math.log10(hi))];
}
// Lines at each power of ten, and lighter ones at 2 and 5 times it when the chart spans two decades or less.
function decadeGrid(g) {
  const lines = [], e0 = Math.round(Math.log10(g.lo)), e1 = Math.round(Math.log10(g.hi));
  for (let e = e0; e <= e1; e++) {
    lines.push({ y: r1(g.y(10 ** e)), label: pow10(e), major: true });
    if (e < e1 && e1 - e0 <= 2) [2, 5].forEach((k) => lines.push({ y: r1(g.y(k * 10 ** e)), label: `${k} × ${pow10(e)}`, major: false }));
  }
  return lines.map((l) => Object.assign(l, { x: r1(g.px), w: r1(g.pw), lx: 0, lw: r1(g.px - 8) }));
}
function chartBox(g) {
  return { w: g.w, h: g.h, plot: { x: g.plot.x, y: g.plot.y, w: g.plot.w, h: g.plot.h } };
}

// One log range for every epsilon-against-distance chart (2023 and 2025), so they share a scale.
const EPS_RANGE = decades([P23.eps3[0], P23.eps5[0]].concat(NN.eps, D.map((d) => ZL[d].eps)),
  [P23.eps3[1], P23.eps5[1]].concat(NN.sigma, D.map((d) => ZL[d].sigma)));
const EPS_PLOT = { x: 0.16, y: 0.04, w: 0.8, h: 0.8 };
function epsChart(w, h) {
  const g = logChart(w, h, EPS_PLOT, 3, EPS_RANGE[0], EPS_RANGE[1]);
  return Object.assign(chartBox(g), { g, grid: decadeGrid(g) });
}

// Slide 24 and 25: the main result, with the neural-network steps and the recomputed Libra points.
const MAIN = (() => {
  const c = epsChart(500, 350), g = c.g;
  const steps = [0, 1].map((i) => ({
    x: r1((g.x(i) + g.x(i + 1)) / 2 - 24), y: r1((g.y(NN.eps[i]) + g.y(NN.eps[i + 1])) / 2 + 4),
    t: "÷ " + (NN.eps[i] / NN.eps[i + 1]).toFixed(2),
  }));
  return Object.assign(c, {
    steps,
    nnLabels: D.map((d, i) => ({ x: r1(g.x(i) - 96), y: r1(g.y(NN.eps[i]) + 4), v: fx(NN.eps[i] * 1e3) + " × 10⁻³" })),
    zlLabels: D.map((d, i) => ({ x: r1(g.x(i) + 10), y: r1(g.y(ZL[d].eps) - 22), v: fx(ZL[d].eps * 1e3) + " × 10⁻³" })),
    nn: list(NN.eps), nnErr: list(NN.sigma),
    zl: list(D.map((d) => ZL[d].eps)), zlErr: list(D.map((d) => ZL[d].sigma)),
    alt: `Line chart on a logarithmic axis of logical error per cycle against code distance 3, 5 and 7. Neural-network decoder: ` +
      D.map((d, i) => `d = ${d}, ${pm(NN.eps[i], NN.sigma[i])}`).join("; ") + `. Error bars are one standard deviation.`,
    altZ: `The same chart with Libra values recomputed from the Zenodo data added: ` +
      D.map((d) => `d = ${d}, ${pm(ZL[d].eps, ZL[d].sigma)}`).join("; ") + `. Both series fall by about a factor of two per step.`,
  });
})();
const MAIN_ROWS = D.map((d, i) => ({
  d, q: qubits(d), patches: PATCHES.filter((p) => p.distance === d).length,
  nn: pm(NN.eps[i], NN.sigma[i]), zl: pm(ZL[d].eps, ZL[d].sigma), lib: pm(E.libra.value[i], E.libra.sigma[i]),
  // the same, in units of 10^-3, for a narrow table
  nnS: `${fx(NN.eps[i] * 1e3)} ± ${fx(NN.sigma[i] * 1e3)}`, zlS: `${fx(ZL[d].eps * 1e3)} ± ${fx(ZL[d].sigma * 1e3)}`,
  libS: `${fx(E.libra.value[i] * 1e3)} ± ${fx(E.libra.sigma[i] * 1e3)}`,
}));

// Slide 19: 2023, on the same scale.
const STEP23 = (() => {
  const c = epsChart(500, 350), g = c.g;
  const v23 = [P23.eps3[0], P23.eps5[0]], s23 = [P23.eps3[1], P23.eps5[1]];
  return Object.assign(c, {
    // a blank third point keeps d = 7 on the axis, so the scale matches the 2025 chart
    v23: list(v23) + ", ", s23: list(s23) + ", ",
    labels: [0, 1].map((i) => ({ x: r1(g.x(i) + 12), y: r1(g.y(v23[i]) - 24), v: pct(v23[i], 2) })),
    zen: [3, 5].map((d, i) => ({ x: r1(g.x(i) + 12), y: r1(g.y(v23[i]) + 10), v: "Zenodo " + pct(Z23[d].eps, 2) })),
    alt: `Logical error per cycle in 2023 against code distance on a logarithmic axis: d = 3 ${pct(v23[0])}, d = 5 ${pct(v23[1])}, ` +
      `a ${P23.relativeReductionPct}% reduction. Recomputed from Zenodo: ${pct(Z23[3].eps)} and ${pct(Z23[5].eps)}.`,
  });
})();

// Slide 20: the two processors side by side.
const IMPROVE = [
  { name: "Processor", a: `${P23.processorQubits} qubits`, b: `${P25.processorQubits.large} qubits`, c: "" },
  { name: "Mean T₁", a: `${P23.coherence.T1} μs`, b: `${P25.coherence.T1} μs`, c: `× ${(P25.coherence.T1 / P23.coherence.T1).toFixed(1)}` },
  { name: "Mean T₂,CPMG", a: `${P23.coherence.T2cpmg} μs`, b: `${P25.coherence.T2cpmg} μs`, c: `× ${(P25.coherence.T2cpmg / P23.coherence.T2cpmg).toFixed(1)}` },
  { name: "Weight-4 detection probability", a: `${(P23.pdetW4.d5 * 100).toFixed(1)}% (d = 5)`, b: `${P25.pdet.value[2]}% (d = 7)`, c: `× ${(P25.pdet.value[2] / 100 / P23.pdetW4.d5).toFixed(2)}` },
  { name: "Cycles per experiment", a: `up to ${P23.cycles}`, b: `up to ${P25.cycles.max}`, c: `× ${P25.cycles.max / P23.cycles}` },
  { name: "Largest code", a: `d = 5, ${P23.d5Qubits.data + P23.d5Qubits.measure} qubits`, b: `d = 7, ${Q7.total} qubits`, c: "" },
];
check(P25.coherence.T1 / P23.coherence.T1 > 2.9 && P25.coherence.T2cpmg / P23.coherence.T2cpmg > 2.9, "coherence tripled");
check(P25.pdet.value[2] / 100 < P23.pdetW4.d5 / 2, "detection probability more than halved");

// Slide 31: the fit carried to d = 27.
const FAR = (() => {
  const fit = D_FAR.map((d) => FIT_NN.at(d));
  const [lo, hi] = decades(fit.concat(NN.eps), null);
  const g = logChart(560, 268, { x: 0.12, y: 0.05, w: 0.86, h: 0.76 }, D_FAR.length, lo, hi);
  const i7 = D_FAR.indexOf(7), iT = D_FAR.indexOf(D_TARGET);
  const bandX = (g.x(i7) + g.x(i7 + 1)) / 2;
  return Object.assign(chartBox(g), {
    lo, hi, grid: decadeGrid(g), fit: list(fit, 5), cats: D_FAR.join(", "), nn: list(NN.eps), nnErr: list(NN.sigma),
    band: { x: r1(bandX), y: r1(g.py), w: r1(g.px + g.pw - bandX), h: r1(g.ph) },
    target: { x: r1(g.x(iT) - 150), y: r1(g.y(FIT_NN.at(D_TARGET)) + 8) },
    alt: `Logical error per cycle against code distance on a logarithmic axis. Measured neural-network values at d = 3, 5 and 7, ` +
      `and the fitted line extrapolated to d = 27, where it reaches ${sci(FIT_NN.at(D_TARGET))} per cycle, below the 10⁻⁶ line.`,
  });
})();
const FAR_ROWS = [7, 11, 15, 19, 23, 27].map((d) => ({ d, q: grp(qubits(d)), e: sci(FIT_NN.at(d)) }));

// Slide 22: logical fidelity 1 - 2 p_L against cycles, Libra, averaged over patches and bases.
const ROUNDS = [...new Set(ZEN.rows.filter((r) => r.experiment === "2025").map((r) => r.rounds))].sort((a, b) => a - b);
const DECAY = D.map((d) => {
  const runs = ZEN.rows.filter((r) => r.experiment === "2025" && r.decoder === LIBRA && r.distance === d);
  const f = ROUNDS.map((t) => { const at = runs.filter((r) => r.rounds === t); return 1 - 2 * sum(at.map((r) => r.errors / r.shots)) / at.length; });
  return { d, values: list(f, 5), last: f[f.length - 1] };
});
const DECAY_FIG = (() => {
  const [lo, hi] = decades(DECAY.map((s) => s.last).concat([1]), null);
  const g = logChart(520, 330, { x: 0.12, y: 0.04, w: 0.74, h: 0.8 }, ROUNDS.length, lo, hi);
  return Object.assign(chartBox(g), {
    lo, hi, cats: ROUNDS.join(", "),
    labels: DECAY.map((s) => ({ d: s.d, x: r1(g.x(ROUNDS.length - 1) + 8), y: r1(g.y(s.last) - 8) })),
  });
})();
const SHOTS = sum(ZEN.rows.filter((r) => r.experiment === "2025" && r.decoder === LIBRA).map((r) => r.shots));
const RUNS = ZEN.rows.filter((r) => r.experiment === "2025" && r.decoder === LIBRA).length;
check(RUNS === 14 * 2 * ROUNDS.length, "runs: 14 patches, 2 bases and every duration");

// ---------------------------------------------------------------------------------------------
// Bars drawn to scale with native shapes: each row is { name, v, err, label }.
// ---------------------------------------------------------------------------------------------
function scaleBars(rows, width, max, rowH = 34, barH = 18) {
  return rows.map((r, i) => ({
    ...r, y: r1(i * rowH), by: r1(i * rowH + (rowH - barH) / 2), bh: barH,
    w: r1(Math.max(1.5, width * r.v / max)), ew: r.err ? r1(width * r.err / max) : 0,
    lx: r1(Math.max(1.5, width * (r.v + (r.err || 0)) / max) + 8),
  }));
}
// Slides 4 and 27: lifetimes in microseconds, to one scale, so the logical qubit's bar joins later.
const LIFE_MAX = 300, LIFE_W = 500;
const LIFE_ROWS = [
  { id: "cycle", name: "One error-correction cycle", fill: "navy", v: RT.cycleTime, err: 0, label: `${RT.cycleTime} μs` },
  { id: "median", name: "Median physical qubit", fill: "navy", v: LT.median[0], err: LT.median[1], label: `${LT.median[0]} ± ${LT.median[1]} μs` },
  { id: "best", name: "Best physical qubit", fill: "navy", v: LT.best[0], err: LT.best[1], label: `${LT.best[0]} ± ${LT.best[1]} μs` },
  { id: "logical", name: "Distance-7 logical qubit", fill: "primary", v: LT.logical[0], err: LT.logical[1], label: `${LT.logical[0]} ± ${LT.logical[1]} μs` },
];
const LIFE = scaleBars(LIFE_ROWS, LIFE_W, LIFE_MAX, 60, 28);
const LIFE_TICKS = [0, 50, 100, 150, 200, 250, 300].map((t) => ({ t, x: r1(LIFE_W * t / LIFE_MAX) }));
check(LT.logical[0] < LIFE_MAX, "lifetime scale");

// Slide 29: time per cycle, to scale.
const THROUGHPUT = { ratio: RT.nnPerCycle / RT.cycleTime };
const TIME_ROWS = scaleBars([
  { id: "cycle", name: "One cycle on the processor", fill: "navy", v: RT.cycleTime, label: `${RT.cycleTime} μs` },
  { id: "nn", name: "Neural network, per cycle", fill: "primary", v: RT.nnPerCycle, label: `${RT.nnPerCycle} μs` },
], 220, 26, 44, 26);

// Slide 33: leakage removal
const DQLR = scaleBars([
  { id: "lam", name: "Λ₃/₅", v: P25.limits.dqlrLambdaGainPct, label: `+${P25.limits.dqlrLambdaGainPct}%` },
  { id: "pdet", name: "Detection probability", v: P25.limits.dqlrPdetDropPct, label: `−${P25.limits.dqlrPdetDropPct}%` },
], 260, 40, 56, 26);

// Slide 35: the power of p under injected errors against the ideal (d + 1)/2.
const POWER = { ideal: 2 ** ((D_TARGET + 1) / 2), real: 2 ** (P25.limits.powerLawFraction * (D_TARGET + 1) / 2) };

// Slide 5: component errors against the logical error and the 10^-6 yardstick, on one log axis.
const NUMLINE = (() => {
  const w = 600, lo = -7, hi = -1, x = (v) => r1(w * (Math.log10(v) - lo) / (hi - lo));
  const rows = COMP.rows.map(([name, v, sd]) => ({ name, v, sd, kind: "comp", label: sci(v, 1) }))
    .concat([{ name: "Logical error per cycle, distance 7", v: NN.eps[2], kind: "logical", label: sci(NN.eps[2], 2) },
      { name: "The paper's yardstick", v: TARGET, kind: "target", label: "10⁻⁶" }]);
  return {
    w, ticks: Array.from({ length: hi - lo + 1 }, (_, i) => ({ x: r1(w * i / (hi - lo)), t: pow10(lo + i) })),
    rows: rows.map((r, i) => Object.assign(r, { x: x(r.v), y: i * 34 })),
  };
})();

// Slide 32: the 1/Lambda budget as one proportion bar, in the order of SI Table S6 (the CZ terms first).
const BUDGET_BAR = (() => {
  const w = 880, rows = BUDGET.rows.map(([name, p, wt, c, share]) => ({ name, p, wt, c, share }));
  let x = 0;
  return rows.map((r, i) => {
    const seg = { ...r, x: r1(x), w: r1(w * r.share / 100 - 2), fill: i === 0 ? "primary" : i < 3 ? "primary-mid" : "neutral",
      ink: i === 0 ? "background" : "text", pl: `${(r.p * 1e3).toFixed(2)}`, show: w * r.share / 100 > 44 };
    x += w * r.share / 100;
    return seg;
  });
})();

// ---------------------------------------------------------------------------------------------
// The surface code patch, drawn as native shapes from the Zenodo qubit coordinates. Every qubit and
// every check tile is its own shape, named by its coordinates, so Morph keeps a qubit in place when
// the patch grows and when one slide zooms into a plaquette. Tiles: a diamond through the four data
// qubits around a weight-4 measure qubit, a right triangle for a weight-2 one on the edge. The two
// kinds of check follow the textbook CSS convention on alternate rows; the 2025 device itself measures
// ZXXZ on every check, which differs from it by Hadamards on alternate data qubits.
// ---------------------------------------------------------------------------------------------
const P7 = PATCHES.find((p) => p.distance === 7);
const key = (q) => q[0] + "-" + q[1];
function frameOf(patch) {
  const qs = patch.data.concat(patch.measure);
  const r0 = Math.min(...qs.map((q) => q[0])), c0 = Math.min(...qs.map((q) => q[1]));
  const span = Math.max(Math.max(...qs.map((q) => q[0])) - r0, Math.max(...qs.map((q) => q[1])) - c0);
  return { r0, c0, span };
}
const FRAME = frameOf(P7);
const zType = (m) => ((m[0] % 2) + 2) % 2 === 0;
function geom(w, h, pts) {
  return JSON.stringify({ paths: [{ width: w, height: h, commands: [{ move: pts[0] }].concat(pts.slice(1).map((p) => ({ line: p })), ["close"]) }] });
}
// size: the square box in pt; view: optional { r0, c0, span } to zoom on part of the frame.
function drawPatch(patch, size, view = FRAME) {
  const u = size / (view.span + 1.2), o = 0.6 * u;
  const X = (c) => r1(o + (c - view.c0) * u), Y = (r) => r1(o + (r - view.r0) * u);
  const data = new Set(patch.data.map(key));
  const tiles = patch.measure.map((m) => {
    const around = [[m[0] - 1, m[1]], [m[0], m[1] + 1], [m[0] + 1, m[1]], [m[0], m[1] - 1]].filter((q) => data.has(key(q)));
    const z = zType(m), fill = z ? "zcheck" : "xcheck";
    if (around.length === 4) {
      return { name: "t" + key(m), m, z, fill, weight: 4, x: X(m[1] - 1), y: Y(m[0] - 1), w: r1(2 * u), h: r1(2 * u),
        geom: geom(2, 2, [[1, 0], [2, 1], [1, 2], [0, 1]]) };
    }
    const pts = around.concat([m]), rm = Math.min(...pts.map((q) => q[0])), cm = Math.min(...pts.map((q) => q[1]));
    return { name: "t" + key(m), m, z, fill, weight: 2, x: X(cm), y: Y(rm), w: r1(u), h: r1(u),
      geom: geom(1, 1, pts.map((q) => [q[1] - cm, q[0] - rm])) };
  });
  const dot = (q, r, kind) => ({ name: "q" + key(q), q, kind, x: r1(X(q[1]) - r), y: r1(Y(q[0]) - r), s: r1(2 * r) });
  return {
    size, u, X, Y, tiles,
    measure: patch.measure.map((q) => dot(q, 0.2 * u, "measure")),
    data: patch.data.map((q) => dot(q, 0.24 * u, "data")),
  };
}
check(drawPatch(P7, 100).tiles.filter((t) => t.weight === 4).length === 36 && drawPatch(P7, 100).tiles.filter((t) => t.weight === 2).length === 12,
  "distance-7 tiles: 36 weight-4 and 12 weight-2");
check(P7.measure.filter(zType).length === 24, "half the distance-7 checks of each kind");

// The distance-3 and distance-5 patches nearest the centre of the distance-7 patch.
const centre = (p) => [sum(p.data.map((q) => q[0])) / p.data.length, sum(p.data.map((q) => q[1])) / p.data.length];
const C7 = centre(P7);
const nearest = (d) => PATCHES.filter((p) => p.distance === d)
  .sort((a, b) => Math.hypot(...centre(a).map((v, i) => v - C7[i])) - Math.hypot(...centre(b).map((v, i) => v - C7[i])))[0];
const P3 = nearest(3), P5 = nearest(5);
const all7 = new Set(P7.data.concat(P7.measure).map(key));
check(P3.data.concat(P3.measure).every((q) => all7.has(key(q))), "the distance-3 patch lies on the distance-7 qubits");

const COVER = drawPatch(P7, 380);
// Two-qubit gates per distance-7 cycle: one per data qubit of every check.
const CZ_PER_CYCLE = sum(COVER.tiles.map((t) => t.weight));
check(CZ_PER_CYCLE === 36 * 4 + 12 * 2, "CZ gates per distance-7 cycle");
// Distance 3 fills its own frame; Morph then zooms out to distance 7, each qubit keeping its place in the grid.
const GROW = { d3: drawPatch(P3, 360, frameOf(P3)), d7: drawPatch(P7, 360) };

// The textbook assignment of check types is a valid code: every Z check shares an even number of data
// qubits with every X check, so all checks commute.
const around = (m) => [[m[0] - 1, m[1]], [m[0], m[1] + 1], [m[0] + 1, m[1]], [m[0], m[1] - 1]];
PATCHES.forEach((p) => {
  const data = new Set(p.data.map(key));
  const zs = p.measure.filter(zType), xs = p.measure.filter((m) => !zType(m));
  zs.forEach((z) => xs.forEach((x) => {
    const shared = around(z).filter((q) => data.has(key(q)) && around(x).some((n) => key(n) === key(q))).length;
    check(shared % 2 === 0, `Z and X checks commute on patch ${p.patch}`);
  }));
});
// A logical bit flip of the distance-3 patch: d data qubits in a line along one edge that every Z check
// touches an even number of times, so no check sees it, yet it is not a product of checks.
const LOGICAL = (() => {
  const data = new Set(P3.data.map(key));
  const lines = [];
  P3.data.forEach((q) => [[1, 1], [1, -1]].forEach(([a, b]) => {
    const line = [0, 1, 2].map((i) => [q[0] + a * i, q[1] + b * i]);
    if (line.every((x) => data.has(key(x)))) lines.push(line);
  }));
  const quiet = (line) => P3.measure.filter(zType).every((m) => around(m).filter((n) => line.some((x) => key(x) === key(n))).length % 2 === 0);
  const line = lines.find(quiet);
  check(line, "a weight-3 bit-flip string that no Z check sees");
  const g = GROW.d3;
  return { q: line, dots: line.map((q) => g.data.find((d) => key(d.q) === key(q))) };
})();

// Slide 12: zoom on the central weight-4 plaquette of the distance-3 patch, with the CNOT order of the
// circuits (data qubits 0 to 3 clockwise from the top).
const PLAQ = (() => {
  const m = P3.measure.find((q) => zType(q) && [[q[0] - 1, q[1]], [q[0], q[1] + 1], [q[0] + 1, q[1]], [q[0], q[1] - 1]]
    .every((n) => P3.data.some((d) => key(d) === key(n))));
  const view = { r0: m[0] - 1, c0: m[1] - 1, span: 2 };
  const p = drawPatch({ data: P3.data, measure: [m] }, 380, view);
  const corners = [[m[0] - 1, m[1]], [m[0], m[1] + 1], [m[0] + 1, m[1]], [m[0], m[1] - 1]];
  const mx = p.X(m[1]), my = p.Y(m[0]), R = 0.24 * p.u;
  const lab = [[-20, -R - 22], [R + 6, -9], [-20, R + 4], [-R - 34, -9]];
  return {
    m, p,
    spokes: corners.map((q, i) => ({ x1: mx, y1: my, x2: p.X(q[1]), y2: p.Y(q[0]),
      nx: r1((mx + p.X(q[1])) / 2 + (i % 2 ? 0 : 10)), ny: r1((my + p.Y(q[0])) / 2 + (i % 2 ? -22 : -10)), n: i + 1,
      lx: r1(p.X(q[1]) + lab[i][0]), ly: r1(p.Y(q[0]) + lab[i][1]), q: i })),
    data: p.data.filter((d) => corners.some((c) => key(c) === key(d.q))),
    mlabel: { x: r1(mx + 0.2 * p.u + 4), y: r1(my + 4) },
  };
})();

// Slide 15: one bit flip on a data qubit near the centre lights the two Z-type checks beside it.
function lit(errors) {
  const count = {};
  errors.forEach((q) => [[q[0] - 1, q[1]], [q[0] + 1, q[1]], [q[0], q[1] - 1], [q[0], q[1] + 1]].forEach((n) => {
    if (P7.measure.some((m) => key(m) === key(n)) && zType(n)) count[key(n)] = (count[key(n)] || 0) + 1;
  }));
  return Object.keys(count).filter((k) => count[k] % 2 === 1);
}
const ERR1 = (() => {
  const q = P7.data.slice().sort((a, b) => Math.hypot(a[0] - C7[0], a[1] - C7[1]) - Math.hypot(b[0] - C7[0], b[1] - C7[1]))[0];
  const on = lit([q]);
  check(on.length === 2, "a bulk bit flip lights two checks");
  return { q, on: new Set(on), dot: GROW.d7.data.find((d) => key(d.q) === key(q)) };
})();
// Slide 16: a chain of two bit flips along a column; only its two ends light up.
const ERR2 = (() => {
  // The second flip sits across the Z-type check it shares with the first, so that check sees two flips.
  const q1 = ERR1.q;
  const q2 = [[0, 2], [2, 0], [0, -2], [-2, 0]].map(([a, b]) => [q1[0] + a, q1[1] + b])
    .find((q) => P7.data.some((d) => key(d) === key(q)) && lit([q1, q]).length === 2);
  check(q2, "a second error on a data qubit next to the first");
  const on = lit([q1, q2]);
  check(on.length === 2, "a two-error chain lights its two ends");
  const g = GROW.d7;
  return { q: [q1, q2], on: new Set(on), dots: [q1, q2].map((q) => g.data.find((d) => key(d.q) === key(q))),
    path: [q1, q2].map((q) => `${r1(g.X(q[1]))},${r1(g.Y(q[0]))}`).join(" ") };
})();
const patchWith = (g, on) => Object.assign({}, g, { tiles: g.tiles.map((t) => Object.assign({}, t, { lit: on.has(key(t.m)) })) });
const DETECT = patchWith(GROW.d7, ERR1.on), DECODE = patchWith(GROW.d7, ERR2.on);

// Slide 26: where the averaged patches sit, one inline drawing with three panels.
const ATLAS = (() => {
  const rs = P7.data.concat(P7.measure).map((q) => q[0]), cs = P7.data.concat(P7.measure).map((q) => q[1]);
  const r0 = Math.min(...rs) - 1, c0 = Math.min(...cs) - 1, rows = Math.max(...rs) - r0 + 1, cols = Math.max(...cs) - c0 + 1;
  const gap = 3;
  const panel = (d, k) => {
    const ox = k * (cols + gap);
    const dot = (q, r, fill) => `<circle cx="${ox + q[1] - c0}" cy="${q[0] - r0}" r="${r}" fill="${fill}"/>`;
    const outline = (p) => {
      const pts = [p.data.reduce((a, q) => (q[0] < a[0] ? q : a)), p.data.reduce((a, q) => (q[1] > a[1] ? q : a)),
        p.data.reduce((a, q) => (q[0] > a[0] ? q : a)), p.data.reduce((a, q) => (q[1] < a[1] ? q : a))];
      return `<polygon points="${pts.map((q) => `${ox + q[1] - c0},${q[0] - r0}`).join(" ")}" fill="${INK.primaryWash}" stroke="${INK.primary}" stroke-width="0.12" stroke-linejoin="round"/>`;
    };
    return PATCHES.filter((p) => p.distance === d).map(outline).join("") +
      P7.measure.map((q) => dot(q, 0.2, INK.neutral)).join("") + P7.data.map((q) => dot(q, 0.26, INK.navy)).join("");
  };
  return {
    viewBox: `0 0 ${3 * cols + 2 * gap} ${rows}`, aspect: (3 * cols + 2 * gap) / rows,
    svg: [3, 5, 7].map(panel).join(""),
    counts: [3, 5, 7].map((d) => ({ d, n: PATCHES.filter((p) => p.distance === d).length })),
  };
})();

// ---------------------------------------------------------------------------------------------
// Part 2 illustrations: the three-bit repetition code. Exact, not data.
// ---------------------------------------------------------------------------------------------
// Parities Z1Z2 and Z2Z3 for no flip and for a flip on each bit.
const REP_TABLE = [null, 0, 1, 2].map((flip) => {
  const bits = [0, 0, 0].map((b, i) => (i === flip ? 1 : 0));
  return { flip: flip === null ? "none" : `bit ${flip + 1}`, bits: bits.join(""), s1: bits[0] ^ bits[1], s2: bits[1] ^ bits[2],
    fix: flip === null ? "nothing" : `flip bit ${flip + 1} back` };
});
check(new Set(REP_TABLE.map((r) => `${r.s1}${r.s2}`)).size === 4, "each single flip has its own syndrome");
// Majority vote of n copies, each flipped with probability p: p_L = sum over k > n/2 of C(n,k) p^k (1-p)^(n-k).
const choose = (n, k) => { let c = 1; for (let i = 1; i <= k; i++) c = c * (n - k + i) / i; return c; };
const majority = (n, p) => { let s = 0; for (let k = (n + 1) / 2; k <= n; k++) s += choose(n, k) * p ** k * (1 - p) ** (n - k); return s; };
const REP_P = Array.from({ length: 41 }, (_, i) => i / 40);
const REP = [1, 3, 5, 7].map((n) => ({ n, y: list(REP_P.map((p) => majority(n, p)), 5) }));
[3, 5, 7].forEach((n) => check(Math.abs(majority(n, 0.5) - 0.5) < 1e-12 && majority(n, 0.1) < majority(n - 2, 0.1) && majority(n, 0.7) > majority(n - 2, 0.7),
  `repetition code n = ${n} crosses at one half`));
const REP_X = list(REP_P, 4);
const REP_AT = [1, 3, 5, 7].map((n) => ({ n, v: majority(n, 0.1) }));
// Two significant figures as a percentage: 10%, 2.8%, 0.86%.
const pct2 = (v) => +(v * 100).toPrecision(2) + "%";

// ---------------------------------------------------------------------------------------------
// Slide 37: one square per physical qubit, both codes to one scale.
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
const OVERHEAD = { bb: squares(BB_TOTAL, 24, 4, 1.4, INK.teal), sc: squares(SC_TOTAL, 72, 4, 1.4, INK.primary) };

// Slide 28: Lambda by decoder, horizontal bars with labels past each error bar.
const DECODERS = [
  { name: "Correlated matching, Zenodo", v: FIT_ZM.lambda, s: FIT_ZM.sigma },
  { name: "Libra, Zenodo", v: FIT_ZL.lambda, s: FIT_ZL.sigma },
  { name: "Libra, paper", v: P25.lambda.libra.value, s: P25.lambda.libra.sigma },
  { name: "Neural network, paper", v: P25.lambda.nn.value, s: P25.lambda.nn.sigma },
];
const DEC_FIG = (() => {
  const w = 520, h = 260, plot = { x: 0.36, y: 0.06, w: 0.5, h: 0.8 }, max = 2.5, n = DECODERS.length;
  const px = w * plot.x, py = h * plot.y, pw = w * plot.w, ph = h * plot.h;
  return { w, h, plot, max,
    labels: DECODERS.map((r, i) => ({ x: r1(px + pw * (r.v + r.s) / max + 6), y: r1(py + ph * (1 - (i + 0.5) / n) - 8), t: `${r.v.toFixed(2)} ± ${r.s.toFixed(2)}` })) };
})();

// One effect class and one step class per item, so a list or a set of bars builds in reading order.
const build = (rows, effect, start, every = 1) => rows.map((r, i) => Object.assign({}, r, { cls: `${effect} t${start + i * every}` }));

// Slide 28: Lambda by decoder as bars to scale, teal where recomputed here, blue where quoted.
const DEC_W = 440, DEC_MAX = 2.5;
const DEC_ROWS = scaleBars(DECODERS.map((r, i) => ({ id: "dec" + i, name: r.name, v: r.v, err: r.s,
  label: `${r.v.toFixed(2)} ± ${r.s.toFixed(2)}`, fill: r.name.includes("Zenodo") ? "teal" : "primary" })), DEC_W, DEC_MAX, 62, 28);
const DEC_TICKS = [0, 0.5, 1, 1.5, 2, 2.5].map((t) => ({ t: t.toFixed(1), x: r1(DEC_W * t / DEC_MAX) }));
const RT_RATIO = Math.round(RT.nnPerCycle / RT.cycleTime);

// Slide 35: the gain from halving p at distance 27, ideal against the fitted 80% power, to scale.
const POWER_ROWS = scaleBars([
  { id: "ideal", name: "Ideal power (d + 1)/2 = 14", fill: "neutral", v: POWER.ideal, label: `2¹⁴ ≈ ${grp(POWER.ideal)}` },
  { id: "real", name: "At 80% of it, 11.2", fill: "primary", v: POWER.real, label: `2¹¹·² ≈ ${grp(Math.round(POWER.real / 100) * 100)}` },
], 170, POWER.ideal, 70, 30);
check(POWER.ideal === HALVING && within(POWER.real, HALVING_80, 1e-9), "halving gains");

// Slide 37: both codes' qubits in one drawing (one picture keeps the preview renderer happy).
const OVER = (() => {
  const gap = 34, y2 = OVERHEAD.bb.h + gap;
  return { w: OVERHEAD.sc.w, h: r1(y2 + OVERHEAD.sc.h), y2: r1(y2),
    svg: OVERHEAD.bb.svg + `<g transform="translate(0 ${r1(y2)})">${OVERHEAD.sc.svg}</g>` };
})();
const BB_ROWS = [
  { k: "Checks", bb: `weight ${BB.checkWeight}`, sc: "weight 4, 2 at the edges" },
  { k: "Links per qubit", bb: `${BB.degree}, some long-range, on ${BB.thickness} layers`, sc: "4, nearest neighbours" },
  { k: "Syndrome circuit", bb: `depth ${BB.depth}, ${BB.cnotLayers} CNOT layers`, sc: "4 CNOT layers" },
  { k: "Threshold, circuit noise", bb: `≈ ${BB.threshold}%`, sc: "comparable" },
  { k: "At p = 10⁻³", bb: `${sci(BB.pL, 0)} per cycle for ${BB.cycles.replace(/ (\S+)$/, "\u00a0$1")} cycles`, sc: "about 10 × the qubits" },
  { k: "Evidence", bb: "simulation, 2024", sc: "experiment to d = 7, 2025" },
];

// ---------------------------------------------------------------------------------------------
// Worked maths shown on the slides. Each value the slide prints is computed here, and checked
// where it restates a number the paper gives.
// ---------------------------------------------------------------------------------------------

// Slide 16: one check's outcome over eight cycles, with a bit flip before cycle 4. A detection
// event is a change from the cycle before: D_t = m_t XOR m_(t-1), with m_0 = 0.
const STRIP = (() => {
  const m = [0, 0, 0, 1, 1, 1, 1, 1];
  const det = m.map((v, i) => v ^ (i ? m[i - 1] : 0));
  check(det.join("") === "00010000", "one flip gives one detection event");
  const cell = 34, gap = 6;
  return { m, det, cell, gap, w: m.length * (cell + gap) - gap, x: (i) => i * (cell + gap) };
})();

// Slide 20: the meaning of Lambda. An illustration: each step of two in distance divides the error
// by Lambda, from 1% at distance 3, for four values of Lambda.
const FAN_D = [3, 5, 7, 9, 11, 13, 15];
const FAN = (() => {
  const lambdas = [0.9, 1, 2, 4], e3 = 1e-2;
  const series = lambdas.map((L) => ({ L, v: FAN_D.map((d) => e3 * L ** (-(d - 3) / 2)) }));
  const [lo, hi] = decades(series.flatMap((s) => s.v), null);
  const g = logChart(500, 340, { x: 0.13, y: 0.04, w: 0.72, h: 0.8 }, FAN_D.length, lo, hi);
  const last = FAN_D.length - 1;
  const gain = (L) => L ** ((FAN_D[last] - 3) / 2);
  check(gain(2) === 64 && gain(4) === 4096, "Lambda gains from distance 3 to 15");
  const rows = lambdas.map((L) => ({ L, g: gain(L), t: gain(L) === 1 ? "no change" : gain(L) > 1 ? `${grp(gain(L))} × less` : `${fx(1 / gain(L), 1)} × more` }));
  return Object.assign(chartBox(g), {
    g, lo, hi, grid: decadeGrid(g), cats: FAN_D.join(", "), gain, rows,
    series: series.map((s, i) => ({
      ...s, values: list(s.v), color: ["orange", "subtle", "primary", "navy"][i], cls: ["orange", "muted", "blue", ""][i],
      lx: r1(g.x(last) + 8), ly: r1(g.y(s.v[last]) + [-17, -1, -9, -9][i]),
    })),
    alt: `Illustration: logical error per cycle against code distance 3 to 15 on a logarithmic axis, starting at 1% at distance 3, ` +
      `for Lambda = 0.9, 1, 2 and 4. Lambda below 1 rises, Lambda = 1 stays flat, Lambda = 2 falls 64-fold and Lambda = 4 falls 4,096-fold by distance 15.`,
  });
})();

// Slide 26: the fitted line, written out with its numbers.
const FIT_EQ = { lnA: FIT_NN.lnA.toFixed(2), lnL: Math.log(FIT_NN.lambda).toFixed(3), A: fx(Math.exp(FIT_NN.lnA) * 1e2, 2) };
check(within(Math.exp(FIT_NN.lnA + Math.log(FIT_NN.lambda) * -4), NN.eps[2], 3 * NN.sigma[2]), "the fitted line passes near eps_7");

// Slide 33: solve the fitted line for the target, d >= 2 ln(A / eps*) / ln(Lambda) - 1, then round up to odd.
const D_SOLVE = 2 * (FIT_NN.lnA - Math.log(TARGET)) / Math.log(FIT_NN.lambda) - 1;
check(Math.ceil(D_SOLVE) + (Math.ceil(D_SOLVE) % 2 === 0 ? 1 : 0) === D_TARGET, "the solved distance rounds up to the extrapolated one");

// Slide 34: what one logical qubit costs as it grows: qubits 2d^2 - 1, and d^2 - 1 check results
// every cycle that the decoder must keep up with.
const COST = (() => {
  const ds = [7, 15, D_TARGET];
  const rows = ds.map((d) => ({ d, q: qubits(d), bits: d * d - 1, rate: (d * d - 1) / RT.cycleTime }));
  check(rows[0].bits === Q7.measure && rows[2].q === P25.extrapolation.qubits, "cost rows against the paper");
  const W = 150;
  const bar = (key, max, fmt) => scaleBars(rows.map((r) => ({ id: `${key}-${r.d}`, name: `d = ${r.d}`, v: r[key], label: fmt(r), fill: "navy" })), W, max, 44, 22);
  // The data qubits of each patch, d x d, drawn at one pitch so the areas compare.
  const P = 6.4, S = 4.4, H = (D_TARGET - 1) * P + S;
  let x = 0;
  const grids = ds.map((d) => {
    const side = (d - 1) * P + S, g = { d, x: r1(x), side: r1(side), y: r1(H - side), dots: [] };
    for (let i = 0; i < d; i++) for (let j = 0; j < d; j++) g.dots.push({ x: r1(g.x + i * P), y: r1(g.y + j * P) });
    x += side + 46;
    return g;
  });
  check(grids.map((g) => g.dots.length).join() === ds.map((d) => d * d).join(), "d x d data qubits per patch");
  return {
    rows, W, grids, S, H, gw: r1(x - 46),
    q: bar("q", 1500, (r) => `${grp(r.q)} qubits`),
    rate: bar("bits", 750, (r) => `${r.bits} per cycle`),
  };
})();

// Slide 40: the encoding rate k/n, counting data and check qubits.
const RATE = { bb: `${BB.code.k}/${BB_TOTAL}`, bbInv: BB_TOTAL / BB.code.k, sc: `1/${qubits(SC_D)}`, scInv: qubits(SC_D) };
check(RATE.bbInv === PER_LOGICAL.bb && RATE.scInv === PER_LOGICAL.sc, "encoding rate and qubits per logical qubit");
const PER_ROWS = scaleBars([
  { id: "per-sc", name: `Surface code, d = ${SC_D}`, v: RATE.scInv, label: `${RATE.scInv} qubits`, fill: "primary" },
  { id: "per-bb", name: "Bivariate bicycle", v: RATE.bbInv, label: `${RATE.bbInv} qubits`, fill: "teal" },
], 160, 260, 30, 16);

// Slide 5: the gap between the distance-7 logical error and the yardstick, in decades.
const GAP = Math.log10(NN.eps[2] / TARGET).toFixed(1);
check(Math.round(+GAP) === 3, "three decades from eps_7 to the yardstick");
