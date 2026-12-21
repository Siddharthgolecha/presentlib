// Operations review: build-time figures for operations-review.html.
// Runs once in presentlib's QuickJS sandbox while the deck compiles. data/fetch_data.py writes the
// two A&E files from Public Health Scotland open data. Every figure and every status on the slides
// is computed here; the build stops with a message if the files do not reconcile.

const AE = loadCSV("data/ae-scotland.csv");      // Scotland totals by month and department type
const BOARDS = loadCSV("data/ae-boards.csv");    // the same by NHS board, latest 13 months

function check(ok, what) {
  if (!ok) throw new Error("operations-review data: " + what);
}

// The national standard: 95% of patients wait no longer than four hours from arrival to admission,
// discharge or transfer. Public Health Scotland describes it as a milestone towards 98%.
export const STANDARD = 95;
export const FULL_STANDARD = 98;

const sum = (xs) => xs.reduce((a, b) => a + b, 0);
const range = (a, b) => Array.from({ length: b - a + 1 }, (_, i) => a + i);
const list = (xs) => xs.join(", ");
const r1 = (v) => Math.round(v * 10) / 10;
function grouped(v, digits = 0) {
  const [whole, frac] = Math.abs(v).toFixed(digits).split(".");
  return (v < 0 ? "−" : "") + whole.replace(/\B(?=(\d{3})+(?!\d))/g, ",") + (frac ? "." + frac : "");
}
const signed = (v, digits = 1) => (v < 0 ? "−" : "+") + grouped(Math.abs(v), digits);
const MONTHS = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const monthName = (m) => `${MONTHS[+m.slice(5) - 1]} ${m.slice(0, 4)}`;
const monthShort = (m) => `${MONTHS[+m.slice(5) - 1].slice(0, 3)} ${m.slice(2, 4)}`;
const yearBefore = (m) => `${+m.slice(0, 4) - 1}-${m.slice(5)}`;
const short = (board) => board.replace(/^NHS /, "").replace(" and ", " & ");

// ---------------------------------------------------------------------------------------------
// Reconcile first.
// ---------------------------------------------------------------------------------------------
AE.concat(BOARDS).forEach((r) => {
  const where = `${r.board || "Scotland"} ${r.dept} ${r.month}`;
  check(r.within_4h + r.over_4h === r.attendances, `${where}: within and over four hours add up to attendances`);
  if (r.over_8h !== "") check(r.over_12h <= r.over_8h && r.over_8h <= r.over_4h, `${where}: 12-hour waits <= 8-hour <= 4-hour`);
});
const months = [...new Set(AE.map((r) => r.month))].sort();
export const LATEST = months[months.length - 1];
const recentMonths = [...new Set(BOARDS.map((r) => r.month))].sort();
check(recentMonths.length === 13 && recentMonths[12] === LATEST && recentMonths[0] === yearBefore(LATEST), "ae-boards.csv covers the latest 13 months");
const BOARD_NAMES = [...new Set(BOARDS.map((r) => r.board))].sort();
check(BOARD_NAMES.length === 14, "there are 14 territorial NHS boards");
const KEYS = ["attendances", "within_4h", "over_4h", "over_8h", "over_12h"];
recentMonths.forEach((m) => ["ED", "MIU"].forEach((d) => {
  const total = AE.find((r) => r.month === m && r.dept === d);
  const parts = BOARDS.filter((r) => r.month === m && r.dept === d);
  KEYS.forEach((k) => {
    if (total[k] !== "") check(sum(parts.map((r) => r[k] || 0)) === total[k], `boards add up to Scotland for ${d} ${k} in ${m}`);
  });
}));

// Totals for a set of rows, and the share seen within four hours.
function totals(rows) {
  const t = {};
  KEYS.forEach((k) => (t[k] = sum(rows.map((r) => (r[k] === "" ? 0 : r[k])))));
  t.pct = (100 * t.within_4h) / t.attendances;
  return t;
}
const scotland = (m, dept) => totals(AE.filter((r) => r.month === m && (!dept || r.dept === dept)));
const board = (b, m, dept) => totals(BOARDS.filter((r) => r.board === b && r.month === m && (!dept || r.dept === dept)));

// A status is derived from the standard and from the same month a year earlier, and always
// carries its label. Text on the red and orange fills is dark for contrast.
const STATUS = {
  met: { label: "Meets standard", fill: "green", ink: "white" },
  up: { label: "Improving", fill: "orange", ink: "text" },
  down: { label: "Worse", fill: "red", ink: "text" },
};
function status(now, then) {
  if (now >= STANDARD) return STATUS.met;
  return now > then ? STATUS.up : STATUS.down;
}

// ---------------------------------------------------------------------------------------------
// Slide 1: the latest month.
// ---------------------------------------------------------------------------------------------
export const PRIOR = yearBefore(LATEST);
export const STATUS_KEY = [
  { ...STATUS.met, rule: `${STANDARD}% or more seen within four hours` },
  { ...STATUS.up, rule: `Below ${STANDARD}%, but higher than in ${monthName(PRIOR)}` },
  { ...STATUS.down, rule: `Below ${STANDARD}% and no higher than in ${monthName(PRIOR)}` },
];
export const latest = (() => {
  const all = scotland(LATEST), allThen = scotland(PRIOR);
  const ed = scotland(LATEST, "ED"), edThen = scotland(PRIOR, "ED");
  const kpi = (value, then, unit, digits) => ({ value: grouped(value, digits) + unit, then: grouped(then, digits) + unit });
  const allStatus = status(all.pct, allThen.pct), edStatus = status(ed.pct, edThen.pct);
  return {
    month: monthName(LATEST), prior: monthName(PRIOR),
    attendances: { ...kpi(all.attendances, allThen.attendances, "", 0), change: signed((100 * all.attendances) / allThen.attendances - 100) },
    all: { ...kpi(all.pct, allThen.pct, "%", 1), gap: r1(STANDARD - all.pct), status: allStatus },
    ed: { ...kpi(ed.pct, edThen.pct, "%", 1), gap: r1(STANDARD - ed.pct), status: edStatus },
    twelve: { ...kpi(ed.over_12h, edThen.over_12h, "", 0), share: r1((100 * ed.over_12h) / ed.attendances), oneIn: Math.round(ed.attendances / ed.over_12h) },
    pct: all.pct.toFixed(1),
  };
})();
export const recent = {
  months: list(recentMonths.map(monthShort)),
  all: list(recentMonths.map((m) => r1(scotland(m).pct))),
  ed: list(recentMonths.map((m) => r1(scotland(m, "ED").pct))),
};

// ---------------------------------------------------------------------------------------------
// Slide 2: the long trend, by calendar year, and the run of months below the standard.
// ---------------------------------------------------------------------------------------------
export const history = (() => {
  const full = months.filter((m) => months.filter((n) => n.slice(0, 4) === m.slice(0, 4)).length === 12).map((m) => +m.slice(0, 4));
  const firstYear = Math.min(...full), lastFull = Math.max(...full), current = +LATEST.slice(0, 4);
  const years = range(firstYear, current);
  const yearPct = (y, dept) => totals(AE.filter((r) => r.month.startsWith(String(y)) && (!dept || r.dept === dept))).pct;
  const pcts = years.map((y) => yearPct(y));
  const lastMet = Math.max(...years.filter((y, i) => pcts[i] >= STANDARD));
  check(lastMet < lastFull, "at least one recent full year missed the standard");
  check(years.filter((y, i) => y > lastMet && pcts[i] >= STANDARD).length === 0, "no year after the last one at standard met it");
  const met = months.filter((m) => scotland(m).pct >= STANDARD);
  const lastMetMonth = met[met.length - 1];
  const run = months.filter((m) => m > lastMetMonth).length;
  // The last spell of consecutive months at the standard, the month before it that met it, and
  // how far attendances were below the same months a year earlier.
  let spell = [lastMetMonth];
  while (met.includes(months[months.indexOf(spell[0]) - 1])) spell.unshift(months[months.indexOf(spell[0]) - 1]);
  const before = met[met.indexOf(spell[0]) - 1];
  const spellDrop = 100 - (100 * sum(spell.map((m) => scotland(m).attendances))) / sum(spell.map((m) => scotland(yearBefore(m)).attendances));
  check(spellDrop > 0, "attendances were lower in the last spell at the standard than a year earlier");
  const partial = current > lastFull;
  return {
    categories: list(years.map((y) => (y === current && partial ? `${y}*` : String(y)))),
    all: list(pcts.map(r1)),
    ed: list(years.map((y) => r1(yearPct(y, "ED")))),
    lastMet, lastMetAt: years.indexOf(lastMet), lastMetPct: pcts[years.indexOf(lastMet)].toFixed(1),
    lastMetMonth: monthName(lastMetMonth), run,
    spell: spell.length === 1 ? monthName(spell[0]) : `${monthName(spell[0]).split(" ")[0]} to ${monthName(lastMetMonth)}`,
    before: monthName(before), spellDrop: Math.round(spellDrop),
    firstYear, current, partial, toDate: monthName(LATEST).split(" ")[0],
    lowest: full[full.map((y) => pcts[years.indexOf(y)]).indexOf(Math.min(...full.map((y) => pcts[years.indexOf(y)])))],
    lowestPct: Math.min(...full.map((y) => pcts[years.indexOf(y)])).toFixed(1),
    currentPct: pcts[pcts.length - 1].toFixed(1),
  };
})();

// ---------------------------------------------------------------------------------------------
// Slide 3: every board, best first, with its derived status.
// ---------------------------------------------------------------------------------------------
export const boards = (() => {
  const rows = BOARD_NAMES.map((b) => {
    const now = board(b, LATEST), then = board(b, PRIOR);
    const s = status(now.pct, then.pct);
    return {
      name: short(b), attendances: grouped(now.attendances), pct: now.pct.toFixed(1), value: r1(now.pct),
      change: signed(now.pct - then.pct), trend: recentMonths.map((m) => r1(board(b, m).pct)).join(","),
      status: s, sort: now.pct,
    };
  }).sort((x, y) => y.sort - x.sort);
  const all = scotland(LATEST), then = scotland(PRIOR);
  const count = (s) => rows.filter((r) => r.status === s).length;
  return {
    rows,
    total: { attendances: grouped(all.attendances), pct: all.pct.toFixed(1), value: r1(all.pct), change: signed(all.pct - then.pct),
             trend: recentMonths.map((m) => r1(scotland(m).pct)).join(","), status: status(all.pct, then.pct) },
    met: count(STATUS.met), up: count(STATUS.up), down: count(STATUS.down),
    headline: count(STATUS.met) === 0
      ? `No NHS board met the ${STANDARD}% standard in ${monthName(LATEST)}: ${count(STATUS.up)} improved on a year earlier and ${count(STATUS.down)} did worse`
      : `${count(STATUS.met)} of 14 NHS boards met the ${STANDARD}% standard in ${monthName(LATEST)}; ${count(STATUS.down)} did worse than a year earlier`,
    best: rows[0], worst: rows[rows.length - 1],
    summary: (count(STATUS.met) === 0 ? "None of the 14 boards meets the standard" : `${count(STATUS.met)} of the 14 boards meet the standard`) +
      `; ${count(STATUS.up)} are improving and ${count(STATUS.down)} are worse.`,
  };
})();
check(boards.met + boards.up + boards.down === 14, "every board has a status");

// ---------------------------------------------------------------------------------------------
// Slide 4: the bridge in over-four-hour waits by board, and the funnel of long ED waits.
// ---------------------------------------------------------------------------------------------
export const bridge = (() => {
  const BIGGEST = 6;
  const label = (b) => short(b).replace("Greater Glasgow", "Glasgow");
  const moves = BOARD_NAMES.map((b) => ({ label: label(b), value: board(b, LATEST).over_4h - board(b, PRIOR).over_4h }))
    .sort((x, y) => Math.abs(y.value) - Math.abs(x.value));
  const shown = moves.slice(0, BIGGEST), rest = moves.slice(BIGGEST);
  const start = scotland(PRIOR).over_4h, end = scotland(LATEST).over_4h;
  const items = shown.concat([{ label: `Other ${rest.length} boards`, value: sum(rest.map((m) => m.value)) }]);
  check(start + sum(items.map((i) => i.value)) === end, "the board movements bridge the two months");
  const rise = end - start, top2 = shown[0].value + shown[1].value;
  check(rise > 0 && top2 > 0, "over-four-hour waits rose and the two largest movements are rises");
  return {
    start, end, items, rise: grouped(rise), riseRaw: rise,
    first: shown[0].label, second: shown[1].label, topShare: Math.round((100 * top2) / rise),
    from: monthShort(PRIOR), to: monthShort(LATEST),
  };
})();
export const funnel = (() => {
  const ed = scotland(LATEST, "ED");
  return {
    stages: [
      { label: "ED attendances", value: ed.attendances },
      { label: "Over 4 hours", value: ed.over_4h },
      { label: "Over 8 hours", value: ed.over_8h },
      { label: "Over 12 hours", value: ed.over_12h },
    ],
    over4: grouped(ed.over_4h), over8: grouped(ed.over_8h), over12: grouped(ed.over_12h),
    over4Share: r1((100 * ed.over_4h) / ed.attendances), over8Share: r1((100 * ed.over_8h) / ed.attendances),
    over12Share: r1((100 * ed.over_12h) / ed.attendances),
  };
})();

// ---------------------------------------------------------------------------------------------
// Slide 5: attendances by department type and board, over the latest 12 months.
// ---------------------------------------------------------------------------------------------
export const where = (() => {
  const year = recentMonths.slice(1);
  const rows = BOARDS.filter((r) => year.includes(r.month));
  const DEPT = { ED: "Emergency departments", MIU: "Minor injuries units" };
  const items = [];
  ["ED", "MIU"].forEach((d) => BOARD_NAMES.forEach((b) => {
    const t = totals(rows.filter((r) => r.dept === d && r.board === b));
    if (t.attendances > 0) items.push({ path: `${DEPT[d]}/${short(b)}`, value: t.attendances });
  }));
  const ed = totals(rows.filter((r) => r.dept === "ED")), miu = totals(rows.filter((r) => r.dept === "MIU"));
  const all = ed.attendances + miu.attendances;
  const byBoard = BOARD_NAMES.map((b) => ({ name: short(b), n: totals(rows.filter((r) => r.board === b)).attendances })).sort((x, y) => y.n - x.n);
  return {
    items: items.sort((x, y) => y.value - x.value),
    from: monthName(year[0]), to: monthName(year[year.length - 1]),
    total: grouped(all),
    edShare: Math.round((100 * ed.attendances) / all), miuShare: 100 - Math.round((100 * ed.attendances) / all),
    edPct: ed.pct.toFixed(1), miuPct: miu.pct.toFixed(1),
    top: byBoard.slice(0, 2).map((b) => b.name).join(" and "),
    topShare: Math.round((100 * (byBoard[0].n + byBoard[1].n)) / all),
  };
})();
