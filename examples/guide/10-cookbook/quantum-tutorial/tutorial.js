// tutorial.js: the build-time quantum simulator behind deck.html, and every number on its slides.
//
// Runs once in presentlib's QuickJS sandbox while the deck compiles. A circuit is the JSON
// description that circuit.js draws, and simulate() multiplies a state vector of 2^n complex
// amplitudes through that same description, so a diagram cannot drift from its numbers.
//
// Bit order follows Qiskit. Basis state i has bit q equal to (i >> q) & 1, and a bit string or a
// ket lists q(n-1) ... q1 q0, so q0 is the rightmost character: |q1 q0>, |q2 q1 q0>.
//
// The build stops with a message when a state's probabilities do not sum to 1 within 1e-12, when
// the closed forms for Grover search disagree with the simulation, or when the Qiskit results
// recorded in data/qiskit.json differ from it.

const TOL = 1e-12;
function check(ok, what) {
  if (!ok) throw new Error("tutorial.js: " + what);
}

// ---------------------------------------------------------------------------------------------
// Complex numbers and the gates the circuits use
// ---------------------------------------------------------------------------------------------
const C = (re, im = 0) => ({ re, im });
const cmul = (a, b) => C(a.re * b.re - a.im * b.im, a.re * b.im + a.im * b.re);
const cadd = (a, b) => C(a.re + b.re, a.im + b.im);
const abs2 = (a) => a.re * a.re + a.im * a.im;
const cis = (t) => C(Math.cos(t), Math.sin(t));
const R = Math.SQRT1_2;
const MATRIX = {
  H: [[C(R), C(R)], [C(R), C(-R)]],
  X: [[C(0), C(1)], [C(1), C(0)]],
  Y: [[C(0), C(0, -1)], [C(0, 1), C(0)]],
  Z: [[C(1), C(0)], [C(0), C(-1)]],
  S: [[C(1), C(0)], [C(0), C(0, 1)]],
  T: [[C(1), C(0)], [C(0), cis(Math.PI / 4)]],
};

// U on qubit q, applied only where every control bit is 1.
function applyU(amps, q, U, controls = []) {
  const out = amps.slice(), bit = 1 << q;
  const mask = controls.reduce((m, c) => m | (1 << c), 0);
  for (let i = 0; i < amps.length; i++) {
    if (i & bit || (i & mask) !== mask) continue;
    const j = i | bit, a = amps[i], b = amps[j];
    out[i] = cadd(cmul(U[0][0], a), cmul(U[0][1], b));
    out[j] = cadd(cmul(U[1][0], a), cmul(U[1][1], b));
  }
  return out;
}
// Multi-controlled Z: the sign flips where every listed bit is 1. It is symmetric in its qubits.
function flipAll(amps, qubits) {
  const mask = qubits.reduce((m, q) => m | (1 << q), 0);
  return amps.map((a, i) => ((i & mask) === mask ? C(-a.re, -a.im) : a));
}
const total = (amps) => amps.reduce((s, a) => s + abs2(a), 0);
function normalised(amps, where) {
  const sum = total(amps);
  check(Math.abs(sum - 1) <= TOL, `${where}: probabilities sum to ${sum}, not 1 within ${TOL}`);
  return amps;
}

// ---------------------------------------------------------------------------------------------
// The simulator. Box gates may carry their own "steps" (a sub-circuit, simulated in place but
// drawn as one box) and a global "phase" in radians, like a composed circuit in Qiskit.
// ---------------------------------------------------------------------------------------------
function runSteps(amps, n, steps, measured, where) {
  steps.forEach((col, j) => {
    col.forEach((g) => {
      const x = qcircuit.gate(g, j, n);
      if (x.kind === "barrier") return;
      if (x.kind === "measure") return x.qubits.forEach((q) => measured.add(q));
      x.qubits.forEach((q) => check(!measured.has(q), `${where}: a gate acts on q${q} after it is measured`));
      if (x.kind === "cnot") amps = applyU(amps, x.target, MATRIX.X, x.controls);
      else if (x.kind === "cz") amps = flipAll(amps, x.qubits);
      else if (Array.isArray(g.steps)) amps = runSteps(amps, n, g.steps, measured, `${where} > ${x.label}`);
      else {
        const U = MATRIX[String(g.gate).toUpperCase()];
        check(U && !x.block, `${where}: no matrix for gate ${g.gate}`);
        amps = applyU(amps, x.qubits[0], U);
      }
      if (g.phase) amps = amps.map((a) => cmul(a, cis(g.phase)));
    });
    normalised(amps, `${where}, step ${j}`);
  });
  return amps;
}

function makeState(n, amps, measured = []) {
  normalised(amps, "state");
  const labels = amps.map((_, i) => i.toString(2).padStart(n, "0"));
  const at = (label) => {
    const i = labels.indexOf(label);
    check(i >= 0, `no basis state ${label}`);
    return i;
  };
  const state = {
    n, amps, labels, measured,
    probabilities: () => amps.map(abs2),
    probability: (label) => abs2(amps[at(label)]),
    amplitude: (label) => amps[at(label)],
    // Real amplitudes, for the bars. Every circuit here keeps them real.
    real: () => amps.map((a) => {
      check(Math.abs(a.im) <= TOL, "an amplitude is not real");
      return a.re;
    }),
    // Born rule for one qubit, and the normalised state after that outcome.
    measure: (q, outcome) => {
      const keep = amps.map((a, i) => (((i >> q) & 1) === outcome ? a : C(0)));
      const p = total(keep);
      return { p, state: p > TOL ? makeState(n, keep.map((a) => C(a.re / Math.sqrt(p), a.im / Math.sqrt(p)))) : null };
    },
    // <psi| P |psi> for a Pauli string written like a ket, q(n-1) first: "ZZ", "XI".
    expect: (pauli) => {
      check(pauli.length === n, `expect("${pauli}") needs ${n} letters`);
      let out = amps;
      [...pauli].reverse().forEach((p, q) => { if (p !== "I") out = applyU(out, q, MATRIX[p]); });
      const v = amps.reduce((s, a, i) => cadd(s, cmul(C(a.re, -a.im), out[i])), C(0));
      check(Math.abs(v.im) <= TOL, `<${pauli}> is not real`);
      return v.re;
    },
  };
  return state;
}

function simulate(circuit) {
  const n = circuit.qubits.length, measured = new Set();
  const start = Array.from({ length: 1 << n }, (_, i) => C(i === 0 ? 1 : 0));
  let amps = runSteps(start, n, circuit.steps, measured, circuit.name || "circuit");
  if (circuit.phase) amps = amps.map((a) => cmul(a, cis(circuit.phase)));
  return makeState(n, amps, [...measured]);
}

// ---------------------------------------------------------------------------------------------
// Dirac notation, written from the amplitudes. Amplitudes here are integers over D or over D√2,
// so each state is shown exactly: a prefactor, then integer coefficients.
// ---------------------------------------------------------------------------------------------
const ket = (label) => `\\left|${label}\\right\\rangle`;
const bra = (label) => `\\left\\langle ${label}\\right|`;
function exactForm(values) {
  for (const rad of [1, 2]) {
    for (let D = 1; D <= 256; D *= 2) {
      const k = values.map((v) => v * D * Math.sqrt(rad));
      if (k.every((x) => Math.abs(x - Math.round(x)) < 1e-9)) return { D, rad, ints: k.map(Math.round) };
    }
  }
  return null;
}
function prefactor(D, rad) {
  if (rad === 1) return D === 1 ? "" : `\\frac{1}{${D}}`;
  return D === 1 ? "\\frac{1}{\\sqrt{2}}" : `\\frac{1}{${D}\\sqrt{2}}`;
}
const coefTex = (c, first) => (c === 1 ? (first ? "" : " + ") : c === -1 ? (first ? "-" : " - ") : c < 0 ? (first ? `-${-c}` : ` - ${-c}`) : first ? `${c}` : ` + ${c}`);

// The state as LaTeX. A coefficient shared by all but one or two basis states becomes a sum.
function dirac(state) {
  const vals = state.real();
  const nz = vals.map((v, i) => ({ v, i })).filter((t) => Math.abs(t.v) > 1e-12);
  const form = exactForm(nz.map((t) => t.v));
  check(form, "an amplitude has no exact form");
  const terms = nz.map((t, k) => ({ c: form.ints[k], label: state.labels[t.i] }));
  const groups = new Map();
  terms.forEach((t) => groups.set(t.c, [...(groups.get(t.c) || []), t.label]));
  let sum = null;
  groups.forEach((labels, c) => {
    const rest = state.labels.filter((l) => !labels.includes(l));
    if (labels.length >= 4 && rest.length <= 2) sum = { c, rest };
  });
  const parts = [];
  if (sum) {
    const sub = sum.rest.length ? `x \\neq ${sum.rest.join(",\\,")}` : "x";
    parts.push({ c: sum.c, tex: `\\sum_{${sub}} ${ket("x")}` });
  }
  terms.filter((t) => !sum || t.c !== sum.c).forEach((t) => parts.push({ c: t.c, tex: ket(t.label) }));
  const body = parts.map((p, k) => coefTex(p.c, k === 0) + p.tex).join("");
  const pre = prefactor(form.D, form.rad);
  if (parts.length === 1) return pre + body;
  return `${pre}\\left(${body}\\right)`;
}

// A two-qubit state as |a> ⊗ |b> when the product test c00 c11 - c01 c10 = 0 passes.
function productTest(state) {
  check(state.n === 2, "productTest takes two qubits");
  const [c00, c01, c10, c11] = state.amps;
  const det = cadd(cmul(c00, c11), cmul(C(-c01.re, -c01.im), c10));
  return { det: det.re, product: Math.sqrt(abs2(det)) <= TOL };
}
function factors(state) {
  const a = state.real();
  const big = a.reduce((b, v, i) => (Math.abs(v) > Math.abs(a[b]) ? i : b), 0);
  const i1 = big >> 1, i0 = big & 1;
  const q1 = [a[i0], a[2 + i0]], q0 = [a[2 * i1], a[2 * i1 + 1]];
  const norm = (v) => { const s = Math.hypot(...v); return v.map((x) => x / s); };
  const [u, w] = [norm(q1), norm(q0)];
  const sign = Math.sign(a[big]) * Math.sign(u[i1] * w[i0]);
  a.forEach((v, i) => check(Math.abs(sign * u[i >> 1] * w[i & 1] - v) < 1e-12, "the factors do not rebuild the state"));
  const one = (v) => dirac(makeState(1, v.map((x) => C(x))));
  return { q1: one(u.map((x) => x * sign)), q0: one(w) };
}

// ---------------------------------------------------------------------------------------------
// Number formats
// ---------------------------------------------------------------------------------------------
const MINUS = "−";
const fix = (v, d = 3) => (v < -0.5 * 10 ** -d ? MINUS : "") + Math.abs(v).toFixed(d);
const signed = (v, d = 3) => (v < 0 ? MINUS : "+") + Math.abs(v).toFixed(d);
const pct = (p, d = 1) => (p * 100).toFixed(d) + "%";
const corrFmt = (v) => (Math.abs(v) < 1e-12 ? "0.00" : signed(v, 2));
const deg = (rad, d = 1) => (rad * 180 / Math.PI).toFixed(d) + "°";

// ---------------------------------------------------------------------------------------------
// Part 1: a Bell state. Start in |00>, H on q0, then CNOT from q0 to q1, then measure both.
// ---------------------------------------------------------------------------------------------
const BELL = {
  name: "Bell",
  qubits: ["q0", "q1"],
  steps: [
    [{ gate: "H", on: 0 }],
    [{ gate: "CNOT", control: 0, target: 1 }],
    [{ gate: "M", on: 0 }, { gate: "M", on: 1 }],
  ],
};
const upTo = (circuit, k) => ({ ...circuit, steps: circuit.steps.slice(0, k) });
const BELL_STATES = [0, 1, 2].map((k) => simulate(upTo(BELL, k)));
const PHI = BELL_STATES[2];
const BELL_TESTS = BELL_STATES.map(productTest);
check(BELL_TESTS[1].product && !BELL_TESTS[2].product, "H alone should leave a product state and CNOT should entangle it");
const AFTER_H = factors(BELL_STATES[1]);

// Measure q0 of the Bell state: each outcome fixes q1. (Templates copy p-for items as data, so
// values the slides need are stored here rather than computed by methods.)
const BRANCHES = [0, 1].map((b) => {
  const m = PHI.measure(0, b);
  const q1 = m.state.measure(1, b);
  check(Math.abs(q1.p - 1) <= TOL, `after q0 = ${b}, q1 should equal ${b} with certainty`);
  return { bit: b, p: m.p, then: q1.p, state: m.state, label: m.state.labels[m.state.probabilities().findIndex((p) => p > 0.5)] };
});
// Correlations: <Z⊗Z> + <X⊗X> is at most 1 for every separable state.
const corr = (states) => {
  const z = states.reduce((s, t) => s + t.w * t.s.expect("ZZ"), 0);
  const x = states.reduce((s, t) => s + t.w * t.s.expect("XX"), 0);
  return { z, x, sum: z + x };
};
const WITNESS = [
  { name: "Bell state, before measuring", tex: ket("\\Phi^{+}"), ...corr([{ w: 1, s: PHI }]) },
  { name: "Measured, results forgotten", tex: "\\tfrac{1}{2}\\left(\\left|00\\right\\rangle\\left\\langle 00\\right| + \\left|11\\right\\rangle\\left\\langle 11\\right|\\right)",
    ...corr(BRANCHES.map((b) => ({ w: b.p, s: b.state }))) },
  { name: "After H only (a product state)", tex: `${ket("0")} \\otimes ${ket("+")}`, ...corr([{ w: 1, s: BELL_STATES[1] }]) },
];
check(WITNESS[0].sum > 1 + 1e-9 && WITNESS[1].sum <= 1 + TOL && WITNESS[2].sum <= 1 + TOL, "the witness should separate the Bell state");

// ---------------------------------------------------------------------------------------------
// Part 2: Grover search on three qubits. N = 8 items, one marked item w.
// ---------------------------------------------------------------------------------------------
const NQ = 3, N = 2 ** NQ, MARKED = "110";
const THETA = Math.asin(1 / Math.sqrt(N));
const K_OPT = Math.floor(Math.PI / 4 * Math.sqrt(N));
const P_SUCCESS = (k) => Math.sin((2 * k + 1) * THETA) ** 2;
const ALL = Array.from({ length: NQ }, (_, q) => q);
const column = (gate) => ALL.map((q) => ({ gate, on: q }));

// The oracle flips the sign of |w>: X on each qubit that is 0 in w, a multi-controlled Z, X again.
function oracle(marked) {
  const zeros = ALL.filter((q) => marked[NQ - 1 - q] === "0");
  const xs = zeros.map((q) => ({ gate: "X", on: q }));
  const steps = [xs, [{ gate: "CZ", controls: ALL.slice(0, -1), target: NQ - 1 }], xs].filter((c) => c.length);
  return { gate: "Oracle", label: "Oracle", on: ALL, steps };
}
// The diffuser is 2|s><s| - I. Its gates give minus that, so it carries a global phase of pi.
const DIFFUSER = {
  gate: "Diffuser", label: "Diffuser", on: ALL, phase: Math.PI,
  steps: [column("H"), column("X"), [{ gate: "CZ", controls: ALL.slice(0, -1), target: NQ - 1 }], column("X"), column("H")],
};
function grover({ marked, iterations }) {
  const steps = [column("H")];
  for (let k = 0; k < iterations; k++) steps.push([oracle(marked)], [DIFFUSER]);
  steps.push(ALL.map((q) => ({ gate: "M", on: q })));
  return { name: `Grover, k = ${iterations}`, qubits: ALL.map((q) => "q" + q), steps, marked, iterations };
}
// One iteration with its blocks opened up, for the step slides.
function opened(circuit) {
  const steps = [], groups = [];
  circuit.steps.forEach((col) => {
    const block = col.length === 1 && Array.isArray(col[0].steps) ? col[0] : null;
    if (!block) return steps.push(col);
    groups.push({ from: steps.length, to: steps.length + block.steps.length - 1, label: block.label });
    steps.push(...block.steps);
  });
  return { ...circuit, steps, groups };
}

// The stages shown on the slides: the uniform state, then the oracle and the diffuser in turn.
const STAGES = (() => {
  let state = simulate({ name: "uniform", qubits: ALL.map((q) => "q" + q), steps: [column("H")] });
  const out = [{ label: "uniform", k: 0, state, prev: null }];
  for (let k = 1; k <= 3; k++) {
    [[`oracle ${k}`, oracle(MARKED)], [`diffuser ${k}`, DIFFUSER]].forEach(([label, gate]) => {
      const next = makeState(NQ, runSteps(state.amps, NQ, [[gate]], new Set(), label));
      out.push({ label, k, state: next, prev: state });
      state = next;
    });
  }
  return out;
})();
const stage = (label) => STAGES.find((s) => s.label === label);
const mean = (v) => v.reduce((a, b) => a + b, 0) / v.length;

// Cross-checks. The oracle is a pure phase flip of w; the diffuser is a_x -> 2<a> - a_x; and the
// probability of w after k iterations is sin^2((2k+1) theta), with sin theta = 1/sqrt(N).
STAGES.forEach((s) => {
  if (!s.prev) return;
  const a = s.prev.real(), b = s.state.real();
  if (s.label.startsWith("oracle")) {
    b.forEach((v, i) => check(Math.abs(v - (s.state.labels[i] === MARKED ? -a[i] : a[i])) < TOL, `${s.label} is not a phase flip of ${MARKED}`));
  } else {
    const m = mean(a);
    b.forEach((v, i) => check(Math.abs(v - (2 * m - a[i])) < TOL, `${s.label} is not an inversion about the mean`));
    check(Math.abs(mean(b) - m) < TOL, `${s.label} should keep the mean`);
  }
});
const K_RANGE = Array.from({ length: 8 }, (_, k) => k);
const P_SIM = K_RANGE.map((k) => simulate(grover({ marked: MARKED, iterations: k })).probability(MARKED));
K_RANGE.forEach((k) => check(Math.abs(P_SIM[k] - P_SUCCESS(k)) < TOL, `k = ${k}: simulated ${P_SIM[k]}, sin^2((2k+1)theta) = ${P_SUCCESS(k)}`));
K_RANGE.slice(0, 4).forEach((k) => check(Math.abs(stage(k ? `diffuser ${k}` : "uniform").state.probability(MARKED) - P_SIM[k]) < TOL, `stage ${k} disagrees with a fresh run`));
check(K_OPT === Math.round(Math.PI / (4 * THETA) - 0.5), "the rounded optimum differs from the floor formula");
// The best classical strategy with K_OPT queries: query K_OPT distinct items, then guess.
const P_CLASSICAL = K_OPT / N + (1 - K_OPT / N) / (N - K_OPT);

// ---------------------------------------------------------------------------------------------
// Qiskit agrees. tools/qiskit_check.py runs the code shown on the Qiskit slide and records
// Statevector's amplitudes and probabilities in data/qiskit.json; the build stops if they differ.
// ---------------------------------------------------------------------------------------------
const QISKIT = loadJSON("data/qiskit.json");
check(QISKIT.grover && QISKIT.grover_iterations, "data/qiskit.json is incomplete; rerun tools/qiskit_check.py");
const QISKIT_RUNS = [
  { name: "bell", state: PHI, rec: QISKIT.bell },
  { name: "grover", state: simulate(grover({ marked: MARKED, iterations: K_OPT })), rec: QISKIT.grover },
  ...[1, 3].map((k) => ({ name: `grover, k = ${k}`, state: simulate(grover({ marked: MARKED, iterations: k })), rec: QISKIT.grover_iterations[k] })),
].map(({ name, state, rec }) => {
  check(rec, `data/qiskit.json has no "${name}" run`);
  let worst = 0;
  state.labels.forEach((label, i) => {
    const [re, im] = rec.amplitudes[label];
    const a = state.amps[i], p = rec.probabilities[label] ?? 0;
    worst = Math.max(worst, Math.abs(a.re - re), Math.abs(a.im - im), Math.abs(abs2(a) - p));
  });
  check(worst <= TOL, `Qiskit's ${name} state differs from the simulation by ${worst}`);
  return { name, state, rec, worst };
});
const QISKIT_WORST = Math.max(...QISKIT_RUNS.map((r) => r.worst));
// The largest difference as a mantissa and a power of ten, for "{{ SCI.m }} × 10<sup>{{ SCI.e }}</sup>".
const SCI = (() => {
  if (QISKIT_WORST === 0) return { m: "0", e: "0" };
  const e = Math.floor(Math.log10(QISKIT_WORST));
  return { m: (QISKIT_WORST / 10 ** e).toFixed(1), e: (e < 0 ? MINUS : "") + Math.abs(e) };
})();

// ---------------------------------------------------------------------------------------------
// Slide geometry, in points on the 960 x 540 slide.
// ---------------------------------------------------------------------------------------------
// Probability charts list basis states in Qiskit's order, 00 01 10 11.
const BELL_CHART = BELL_STATES.map((s) => s.probabilities().join(", "));
const BELL_ALT = BELL_STATES.map((s) => "Measurement probabilities: " + s.labels.map((l, i) => `${l} ${pct(s.probabilities()[i])}`).join(", ") + ".");
const marginal = (s, q, bit) => s.probabilities().reduce((t, p, i) => t + (((i >> q) & 1) === bit ? p : 0), 0);
const agree = (s) => s.probabilities().reduce((t, p, i) => t + (((i >> 1) & 1) === (i & 1) ? p : 0), 0);

// Amplitude bars for the Grover slides. Same-named shapes on consecutive slides let Morph
// animate each bar's height; a dashed outline keeps the previous step in view.
const BARS = { x: 72, w: 480, y0: 352, unit: 116, barW: 36, top: 236 };
function barBox(v, i) {
  const slot = BARS.w / N, x = Math.round(BARS.x + slot * i + (slot - BARS.barW) / 2);
  const end = Math.round(BARS.y0 - v * BARS.unit);
  const y = Math.min(end, BARS.y0), h = Math.max(1, Math.abs(end - BARS.y0));
  return { x, y, w: BARS.barW, h, end };
}
const ampLabel = (v) => fix(v, 3);
const BAR_CACHE = new Map();
function bars(label) {
  if (!BAR_CACHE.has(label)) BAR_CACHE.set(label, barsFor(label));
  return BAR_CACHE.get(label);
}
function barsFor(label) {
  const st = stage(label), a = st.state.real(), prev = st.prev ? st.prev.real() : null;
  const labels = st.state.labels, m = mean(a);
  const first = labels.findIndex((l) => l !== MARKED);
  return {
    bars: a.map((v, i) => ({ ...barBox(v, i), name: `amp-${labels[i]}`, fill: labels[i] === MARKED ? "orange" : "primary" })),
    ghosts: prev ? prev.map((v, i) => ({ ...barBox(v, i), name: `was-${labels[i]}` })) : [],
    cats: labels.map((l, i) => ({ text: l, x: barBox(0, i).x - 8, marked: l === MARKED })),
    // Direct labels on the marked bar and on the first of the seven equal ones, clear of the
    // previous step's outline.
    values: [labels.indexOf(MARKED), first].map((i) => {
      const b = barBox(a[i], i), was = prev ? barBox(prev[i], i) : b;
      const y = a[i] >= 0 ? Math.min(b.end, was.end, BARS.y0) - 15 : Math.max(b.end, was.end, BARS.y0) + 2;
      return { name: `amp-v-${i === first ? "rest" : "w"}`, text: ampLabel(a[i]) + (i === first ? " each" : ""),
        x: b.x - 20, y, marked: i !== first };
    }),
    mean: { y: Math.round(BARS.y0 - m * BARS.unit), value: m, text: `mean ${ampLabel(m)}` },
    pMarked: st.state.probability(MARKED),
    amp: a[labels.indexOf(MARKED)], rest: a[first],
    alt: `Amplitudes ${label}: ${labels.map((l, i) => `${l} ${ampLabel(a[i])}`).join(", ")}. Mean ${ampLabel(m)}.`,
  };
}
const TICKS = [1, 0.5, 0, -0.5, -1].map((v) => ({ v, y: Math.round(BARS.y0 - v * BARS.unit), text: v === 0 ? "0" : fix(v, 1) }));
// A small copy of the bars, for the second oracle step on the iteration-2 slide.
function miniBars(label, box) {
  const a = stage(label).state.real(), slot = box.w / N, unit = box.h / 2;
  return a.map((v, i) => {
    const y0 = box.y + unit, end = Math.round(y0 - v * unit);
    return { x: Math.round(box.x + slot * i + slot * 0.2), y: Math.min(end, y0), w: Math.round(slot * 0.6), h: Math.max(1, Math.abs(end - y0)),
      fill: stage(label).state.labels[i] === MARKED ? "orange" : "primary" };
  });
}

// The rotation picture: the state stays in the plane of |w> and |s'>, the equal superposition of
// the other seven items, at angle (2k+1) theta from |s'>. Each angle is checked against the
// simulated amplitudes.
const WHEEL = { cx: 240, cy: 400, r: 180 };
const ROTATION = [0, 1, 2, 3].map((k) => {
  const st = k ? stage(`diffuser ${k}`).state : stage("uniform").state;
  const a = st.real(), w = a[st.labels.indexOf(MARKED)];
  const s = a.filter((_, i) => st.labels[i] !== MARKED).reduce((t, v) => t + v, 0) / Math.sqrt(N - 1);
  const angle = Math.atan2(w, s);
  check(Math.abs(angle - (2 * k + 1) * THETA) < 1e-9, `k = ${k}: the state is at ${angle}, not (2k+1) theta`);
  const tip = (r) => [WHEEL.cx + r * Math.cos(angle), WHEEL.cy - r * Math.sin(angle)];
  const [x, y] = tip(WHEEL.r), [lx, ly] = tip(WHEEL.r + 20);
  // Labels sit beyond the tip: left of it on the left half, right of it on the right half.
  const side = Math.cos(angle) < -0.35 ? "right" : Math.cos(angle) > 0.35 ? "left" : "center";
  const bx = side === "right" ? Math.max(32, Math.round(lx) - 60) : side === "left" ? Math.round(lx) - 4 : Math.round(lx) - 30;
  const bw = side === "right" ? Math.round(lx) + 4 - bx : 60;
  return { k, angle, x: Math.round(x * 10) / 10, y: Math.round(y * 10) / 10, bx, bw, by: Math.round(ly) - 12, align: side,
    p: st.probability(MARKED) };
});
const ARC = Array.from({ length: 37 }, (_, i) => {
  const t = Math.PI * i / 36;
  return `${(WHEEL.cx + WHEEL.r * Math.cos(t)).toFixed(1)},${(WHEEL.cy - WHEEL.r * Math.sin(t)).toFixed(1)}`;
}).join(" ");
const P_CHART = P_SIM.join(", ");
const P_ALT = "Probability of measuring 110 after k Grover iterations, k = 0 to 7: " + P_SIM.map((p, k) => `k = ${k}, ${pct(p)}`).join("; ") + ".";

// Circuits as drawn on the slides: Grover with its blocks shown as boxes, and one iteration opened up.
const GROVER_BLOCKS = grover({ marked: MARKED, iterations: K_OPT });
const GROVER_ONE = opened(grover({ marked: MARKED, iterations: 1 }));
const span = (g) => Array.from({ length: g.to - g.from + 1 }, (_, i) => g.from + i).join(",");
const HL = { h: "0", oracle: span(GROVER_ONE.groups[0]), diffuser: span(GROVER_ONE.groups[1]),
  iteration: span({ from: GROVER_ONE.groups[0].from, to: GROVER_ONE.groups[1].to }) };
const fraction = (p) => {
  const f = exactForm([p]);
  check(f && f.rad === 1, `${p} is not a simple fraction`);
  return f.D === 1 ? String(f.ints[0]) : `${f.ints[0]}/${f.D}`;
};
// Gates and measurements in a circuit, counting inside blocks.
const countGates = (c) => c.steps.reduce((n, col) => n + col.reduce((m, g) => m + (Array.isArray(g.steps) ? countGates(g) : 1), 0), 0);
// The first basis state other than the marked one.
const otherThan = (marked) => Array.from({ length: N }, (_, i) => i.toString(2).padStart(NQ, "0")).find((l) => l !== marked);
const chartAlt = (state) => "Probability of each measurement outcome: " + state.labels.map((l, i) => `${l} ${pct(state.probabilities()[i])}`).join(", ") + ".";
const CHECKS = {
  states: STAGES.length + BELL_STATES.length + K_RANGE.length + QISKIT_RUNS.length,
};
