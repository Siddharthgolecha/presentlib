// Decision brief: build-time figures for deck.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles. data/ci-history.json holds this
// repository's GitHub Actions runs (tools/fetch-ci.py writes it); decision.json holds the ask, the
// causes with their fixes, and the pilot's pass marks. Every number on the slides is derived here.

const H = loadJSON("data/ci-history.json");
const D = loadJSON("decision.json");
const BROWSERS = ["chromium", "firefox", "webkit"];
const BROWSER_NAME = { chromium: "Chromium", firefox: "Firefox", webkit: "WebKit" };

const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const max = (xs) => Math.max(...xs);
const median = (xs) => {
  const s = xs.slice().sort((a, b) => a - b), n = s.length;
  return n % 2 ? s[(n - 1) / 2] : (s[n / 2 - 1] + s[n / 2]) / 2;
};
function check(ok, what) {
  if (!ok) throw new Error("data/ci-history.json does not reconcile: " + what);
}

// ---------------------------------------------------------------------------------------------
// The brief. Every cause needs a fix, and a handover build may not keep a placeholder.
// ---------------------------------------------------------------------------------------------
const CAUSES = D.causes.map((c, i) => {
  if (!c.fix || !c.fit) throw new Error("decision.json: cause " + (i + 1) + " has no resolution");
  return Object.assign({ n: i + 1 }, c);
});
const OPEN = JSON.stringify(D).match(/\[TBD:[^\]]*\]/g) || [];
if (OPEN.length && !D.draft) throw new Error("decision.json is unresolved: " + OPEN.join(", "));

// ---------------------------------------------------------------------------------------------
// Reconcile the history before deriving anything. Times are whole seconds from each run's start.
// ---------------------------------------------------------------------------------------------
[...H.ci, ...H.playground].forEach((r) => {
  const id = "run " + r.id;
  check(r.jobs.length > 0, id + " has jobs");
  check(r.jobs.every((j) => j.startS >= 0 && j.endS >= j.startS), id + " job times are ordered");
  check(r.endS === max(r.jobs.map((j) => j.endS)), id + " ends with its last job");
  check(r.runnerS === sum(r.jobs.map((j) => j.endS - j.startS)), id + " runner time is the sum of its jobs");
});
H.playground.forEach((r) => {
  const id = "Playground run " + r.id, stage = (s) => r.jobs.filter((j) => j.stage === s);
  const end = (s) => max(stage(s).map((j) => j.endS));
  // playground.yml: web needs wasm, e2e needs web, publish needs all three.
  [["web", "wasm"], ["e2e", "web"], ["publish", "e2e"]].forEach(([after, before]) => {
    if (stage(after).length && stage(before).length) {
      check(stage(after).every((j) => j.startS >= end(before)), id + " starts " + after + " after " + before);
    }
  });
  stage("e2e").filter((j) => j.tests).forEach((j) => {
    const b = j.browsers, count = (k) => sum(BROWSERS.map((x) => b[x][k]));
    check(j.startS <= j.testStartS && j.testStartS <= j.testEndS && j.testEndS <= j.endS, id + " test step sits inside its job");
    check(count("passed") + count("flaky") + count("failed") + count("skipped") === j.tests, id + " " + j.variant + " outcomes add up to its tests");
    ["passed", "failed", "flaky", "skipped"].forEach((k) => {
      check(count(k) === (j.summary[k] || 0), id + " " + j.variant + " " + k + " matches Playwright's summary");
    });
    if (r.conclusion === "success") check(count("failed") === 0, id + " passed with no failed test");
  });
});
const OUTCOME = (r) => {
  const failed = r.jobs.find((j) => j.failedStep);
  check((r.conclusion === "success") === !failed, "CI run " + r.id + " has a failed step exactly when it failed");
  if (!failed) return "passed";
  return { clippy: "clippy", rustfmt: "rustfmt", tests: "tests" }[failed.failedStep] || "other";
};
const CI = H.ci.map((r) => Object.assign({ outcome: OUTCOME(r) }, r));
const COUNT = {};
["passed", "clippy", "rustfmt", "tests", "other"].forEach((k) => { COUNT[k] = CI.filter((r) => r.outcome === k).length; });
check(sum(Object.values(COUNT)) === CI.length, "every CI run has one outcome");
const FAILED = CI.length - COUNT.passed;
const CAUGHT = COUNT.clippy + COUNT.rustfmt;   // failures a local rustfmt and Clippy run would stop

// ---------------------------------------------------------------------------------------------
// Formats. Minutes with one decimal; dates and times in UTC, as GitHub reports them.
// ---------------------------------------------------------------------------------------------
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const m1 = (s) => (s / 60).toFixed(1);
const m2 = (s) => Math.round(s / 0.6) / 100;               // seconds to minutes, two decimals, for chart values
const pct = (a, b) => Math.round(a / b * 100) + "%";
const day = (iso) => Number(iso.slice(8, 10)) + " " + MONTHS[Number(iso.slice(5, 7)) - 1];
const dayShort = (iso) => Number(iso.slice(8, 10)) + " " + MONTHS[Number(iso.slice(5, 7)) - 1].slice(0, 3);
const clock = (iso) => iso.slice(11, 16);
const stamp = (iso) => dayShort(iso) + " " + clock(iso);
const hours = (a, b) => (Date.parse(b) - Date.parse(a)) / 3600000;
function span(a, b) {
  const h = hours(a, b);
  return h < 2 ? Math.round(h * 60) + " minutes" : h < 48 ? Math.round(h) + " hours" : Math.round(h / 24) + " days";
}
const WINDOW = { from: day(CI[0].created), to: day(H.playground[H.playground.length - 1].created) };
const SRC = `Source: GitHub Actions run history of Siddharthgolecha/presentlib, ${WINDOW.from} to ${WINDOW.to} 2026, ` +
  `read on ${H.retrieved.slice(8)} ${MONTHS[Number(H.retrieved.slice(5, 7)) - 1]} ${H.retrieved.slice(0, 4)}. Times in UTC.`;

// ---------------------------------------------------------------------------------------------
// A Playground run as phases on its critical path. The browser-test job that ends last sets the
// pace; its test step is split between the browsers by their share of summed test time.
// ---------------------------------------------------------------------------------------------
function phases(r) {
  const stage = (s) => r.jobs.filter((j) => j.stage === s);
  const wasmEnd = max(stage("wasm").map((j) => j.endS)), webEnd = max(stage("web").map((j) => j.endS));
  const crit = stage("e2e").reduce((a, j) => (j.endS > a.endS ? j : a));
  const step = crit.testEndS - crit.testStartS, ms = sum(BROWSERS.map((b) => crit.browsers[b].ms));
  const chromium = Math.round(step * crit.browsers.chromium.ms / ms), firefox = Math.round(step * crit.browsers.firefox.ms / ms);
  const p = {
    wasm: wasmEnd, web: webEnd - wasmEnd, setup: crit.testStartS - webEnd,
    chromium, firefox, webkit: step - chromium - firefox, wrap: r.endS - crit.testEndS,
  };
  check(sum(Object.values(p)) === r.endS, "Playground run " + r.id + " phases add up to its duration");
  return Object.assign(p, { step, tests: crit.tests });
}

// The pilot, as a projection. Each of the six shards keeps its variant's observed setup and clean-up
// and runs one browser's share of the observed test step. The build stages and the publish tail do
// not change. The share comes from summed test durations, which Playwright reports for every test.
function sharded(r) {
  const stage = (s) => r.jobs.filter((j) => j.stage === s);
  const p = phases(r), webEnd = p.wasm + p.web, tail = r.endS - max(stage("e2e").map((j) => j.endS));
  const shards = [];
  stage("e2e").forEach((j) => {
    const step = j.testEndS - j.testStartS, ms = sum(BROWSERS.map((b) => j.browsers[b].ms));
    BROWSERS.forEach((b) => {
      const test = Math.round(step * j.browsers[b].ms / ms), setup = j.testStartS - webEnd, post = j.endS - j.testEndS;
      shards.push({ browser: b, variant: j.variant, setup, test, post, total: setup + test + post });
    });
  });
  const slow = shards.reduce((a, s) => (s.total > a.total ? s : a));
  const q = { wasm: p.wasm, web: p.web, setup: slow.setup, test: slow.test, wrap: slow.post + tail };
  const total = sum(Object.values(q));
  check(total <= r.endS, "Playground run " + r.id + " projection is no longer than the run");
  // Runner time: each e2e job becomes three, each repeating the job's setup and clean-up.
  const extra = sum(stage("e2e").map((j) => 2 * ((j.endS - j.startS) - (j.testEndS - j.testStartS))));
  return Object.assign(q, { total, saved: r.endS - total, slow, extra });
}

const GREEN = H.playground.filter((r) => r.conclusion === "success");
const LAST_DAY = GREEN[GREEN.length - 1].created.slice(0, 10);
const LATEST = GREEN.filter((r) => r.created.startsWith(LAST_DAY));
const EARLIER = GREEN.filter((r) => !r.created.startsWith(LAST_DAY));
check(LATEST.length >= 3 && EARLIER.length >= 3, "enough passing Playground runs on each side of " + LAST_DAY);
const NOW = median(LATEST.map((r) => r.endS)), BEFORE = median(EARLIER.map((r) => r.endS));
const NOW_SHARDED = median(LATEST.map((r) => sharded(r).total));
const EXTRA = median(GREEN.map((r) => sharded(r).extra));
const TESTS = { before: phases(EARLIER[EARLIER.length - 1]).tests, now: phases(LATEST[LATEST.length - 1]).tests };
const PER_BROWSER = TESTS.now / BROWSERS.length;
const LAST_E2E = LATEST[LATEST.length - 1].jobs.find((j) => j.stage === "e2e");
check(BROWSERS.every((b) => {
  const x = LAST_E2E.browsers[b];
  return x.passed + x.flaky + x.failed + x.skipped === PER_BROWSER;
}), "each browser runs the same tests");
const LAST_PASSED = sum(BROWSERS.map((b) => LAST_E2E.browsers[b].passed + LAST_E2E.browsers[b].flaky));
const LAST_SKIPPED = sum(BROWSERS.map((b) => LAST_E2E.browsers[b].skipped));
const RUNNER = { playground: median(GREEN.map((r) => r.runnerS)), ci: median(CI.filter((r) => r.outcome === "passed").map((r) => r.runnerS)) };
// Each browser's share of all browser-test time on the passing runs, every job counted.
const TEST_MS = {};
BROWSERS.forEach((b) => {
  TEST_MS[b] = sum(GREEN.map((r) => sum(r.jobs.filter((j) => j.stage === "e2e").map((j) => j.browsers[b].ms))));
});
const SLOWEST = BROWSERS.reduce((a, b) => (TEST_MS[b] > TEST_MS[a] ? b : a));
const SHARE = (b) => pct(TEST_MS[b], sum(BROWSERS.map((x) => TEST_MS[x])));

// Commits (and their trigger) that started all three workflows, and how often the Playground ended last.
const TRIO = (() => {
  const by = {};
  [["ci", H.ci], ["playground", H.playground], ["docs", H.docs]].forEach(([w, runs]) => runs.forEach((r) => {
    const k = r.sha + " " + r.event;
    (by[k] = by[k] || {})[w] = r;
  }));
  const all = Object.values(by).filter((v) => v.ci && v.playground && v.docs);
  return { n: all.length, last: all.filter((v) => v.playground.endS > Math.max(v.ci.endS, v.docs.endS)).length };
})();
check(TRIO.n > 0, "some commits ran all three workflows");

// The longest run of failed CI runs, and when the next one passed.
const STREAK = (() => {
  let best = { n: 0 }, start = 0;
  CI.forEach((r, i) => {
    if (r.outcome === "passed") { start = i + 1; return; }
    if (i - start + 1 > best.n) best = { n: i - start + 1, from: start, to: i };
  });
  const next = CI[best.to + 1];
  check(next && next.outcome === "passed", "a passing run ends the longest failing streak");
  const runs = CI.slice(best.from, best.to + 1);
  return { n: best.n, caught: runs.filter((r) => r.outcome === "clippy" || r.outcome === "rustfmt").length,
           first: runs[0].created, green: next.created };
})();
const LINTS = [...new Set(CI.filter((r) => r.outcome === "clippy").map((r) => r.jobs.find((j) => j.failedStep).detail))];
const RUSTC = [...new Set(CI.flatMap((r) => r.jobs.map((j) => j.rustc)).filter(Boolean))];
const FMT = CI.filter((r) => r.outcome === "rustfmt");
check(LINTS.length >= 1 && RUSTC.length >= 1 && FMT.length >= 1, "the failed checks name their lint and toolchain");

// ---------------------------------------------------------------------------------------------
// Slide 1: every passing Playground run, as one column each, with a day row under the plot.
// ---------------------------------------------------------------------------------------------
const RUNS_CHART = { w: 520, plotX: 0.07, plotW: 0.91 };
const runsChart = {
  categories: GREEN.map((r) => clock(r.created)).join(", "),
  values: GREEN.map((r) => m2(r.endS)).join(", "),
  label: [0, GREEN.indexOf(EARLIER[EARLIER.length - 1]), GREEN.length - 1].join(", "),
  alt: "Minutes from start to finish of each passing Playground run: " + GREEN.map((r) => stamp(r.created) + " " + m1(r.endS)).join(", ") + ".",
  days: (() => {
    const out = [];
    GREEN.forEach((r) => {
      const d = r.created.slice(0, 10), last = out[out.length - 1];
      if (last && last.d === d) last.n += 1; else out.push({ d, n: 1, label: dayShort(r.created) });
    });
    return out;
  })(),
};

// ---------------------------------------------------------------------------------------------
// Slides 2 and 3: the trace of every push to main, as now and as the pilot projects it. A
// horizontal bar chart draws its first category at the bottom, so the lists run newest first.
// ---------------------------------------------------------------------------------------------
const TRACE = GREEN.filter((r) => r.event === "push" && r.branch === "main");
check(TRACE.length >= 3, "at least three pushes to main ran the browser tests");
const TRACE_DOWN = TRACE.slice().reverse();
const PHASES = [
  { key: "wasm", name: "WebAssembly build", color: "wasm" },
  { key: "web", name: "Web build and unit tests", color: "web" },
  { key: "setup", name: "Browser-test setup", color: "setup" },
  { key: "chromium", name: "Chromium tests", color: "chromium" },
  { key: "firefox", name: "Firefox tests", color: "firefox" },
  { key: "webkit", name: "WebKit tests", color: "webkit", labels: true },
  { key: "wrap", name: "Clean-up and publish", color: "wrap" },
];
const series = (list, f) => list.map((r) => m2(f(r))).join(", ");
const traceChart = {
  categories: TRACE_DOWN.map((r) => stamp(r.created)).join(", "),
  series: PHASES.map((p) => Object.assign({ values: series(TRACE_DOWN, (r) => phases(r)[p.key]) }, p)),
  alt: "Phases of each push to main, in minutes: " + TRACE.map((r) => {
    const p = phases(r);
    return stamp(r.created) + ": " + PHASES.map((x) => x.name + " " + m1(p[x.key])).join(", ") + ", total " + m1(r.endS);
  }).join("; ") + ".",
};
const SLOW_BROWSERS = [...new Set(TRACE.map((r) => sharded(r).slow.browser))];
const shardChart = {
  categories: traceChart.categories,
  series: [
    PHASES[0], PHASES[1], PHASES[2],
    { key: "test", name: SLOW_BROWSERS.length === 1 ? BROWSER_NAME[SLOW_BROWSERS[0]] + " shard, the slowest" : "Slowest shard",
      color: SLOW_BROWSERS.length === 1 ? SLOW_BROWSERS[0] : "webkit", labels: true },
    PHASES[6],
    { key: "saved", name: "Time saved (projection)", color: "saved", labels: true, format: "\\−0.0" },
  ].map((p) => Object.assign({ values: series(TRACE_DOWN, (r) => sharded(r)[p.key]) }, p)),
  alt: "Projected phases of the same pushes with one job per browser, in minutes: " + TRACE.map((r) => {
    const q = sharded(r);
    return stamp(r.created) + " " + m1(q.total) + " instead of " + m1(r.endS);
  }).join("; ") + ".",
};
const stepShare = TRACE.map((r) => phases(r).step / r.endS);
const STEP_SHARE = { lo: pct(Math.min(...stepShare), 1), hi: pct(max(stepShare), 1) };
const TRACE_NOW = median(TRACE.map((r) => r.endS)), TRACE_SHARDED = median(TRACE.map((r) => sharded(r).total));
// Setup is not steady: a cache miss rebuilds the wasm-bindgen CLI, and the browsers' system packages
// install on every run. Name the trace run where each cost the most.
const SETUP_NOTE = (() => {
  const crit = (r) => r.jobs.filter((j) => j.stage === "e2e").reduce((a, j) => (j.endS > a.endS ? j : a));
  const bindgen = (r) => max(r.jobs.filter((j) => j.stage === "wasm").map((j) => j.bindgenInstallS));
  const install = (r) => crit(r).depsOnlyS + crit(r).browserInstallS;
  const a = TRACE.reduce((x, r) => (bindgen(r) > bindgen(x) ? r : x)), b = TRACE.reduce((x, r) => (install(r) > install(x) ? r : x));
  const out = [];
  if (bindgen(a) > 0) out.push(`${stamp(a.created)} rebuilt the wasm-bindgen CLI after a cache miss (${m1(bindgen(a))} min)`);
  out.push(`${stamp(b.created)} spent ${m1(install(b))} min installing the browsers' system packages`);
  return "Setup varies: " + out.join("; ") + ".";
})();

// ---------------------------------------------------------------------------------------------
// The 48-run strip: one cell per CI run, oldest first. On the resolution slide the cells that a
// local rustfmt and Clippy run would stop turn hollow; Morph keeps every cell in place.
// ---------------------------------------------------------------------------------------------
const OUTCOMES = [
  { key: "passed", name: "Passed" },
  { key: "clippy", name: "Clippy" },
  { key: "rustfmt", name: "rustfmt" },
  { key: "tests", name: "Tests" },
  { key: "other", name: "Other" },
].map((o) => Object.assign({ n: COUNT[o.key] }, o));
const caughtBy = (o) => o === "clippy" || o === "rustfmt";
const CELLS = CI.map((r, i) => ({
  morph: "run-" + (i + 1), outcome: r.outcome, fill: r.outcome,
  after: caughtBy(r.outcome) ? "background" : r.outcome, line: caughtBy(r.outcome) ? r.outcome : "none",
}));
// ---------------------------------------------------------------------------------------------
// Slide 4: the pilot's pass marks.
// ---------------------------------------------------------------------------------------------
const PASS = [
  `At most ${m1(NOW - D.passMarginMinutes * 60)} minutes, ${D.passMarginMinutes} under the ${m1(NOW)} of ${day(LAST_DAY)}. Projected: ${m1(NOW_SHARDED)}`,
  `${TESTS.now} per variant (${LAST_PASSED} passed, ${LAST_SKIPPED} skipped), as on ${day(LAST_DAY)}`,
  `None. Before the pilot: ${CAUGHT} of ${CI.length} runs`,
  `At most ${D.extraRunnerMinutesCap}. Projected: ${m1(EXTRA)}, free on a public repository's standard runners`,
];
const MEASURES = D.measures.map((m, i) => Object.assign({ pass: PASS[i] }, m));
check(MEASURES.length === PASS.length, "decision.json lists one measure per pass mark");
const PILOT_RUNS_DAYS = (() => {
  // How long the pilot takes at the observed pace of Playground runs on the days that had any.
  const days = new Set(H.playground.map((r) => r.created.slice(0, 10))).size;
  return Math.ceil(D.pilotRuns / (H.playground.length / days));
})();
