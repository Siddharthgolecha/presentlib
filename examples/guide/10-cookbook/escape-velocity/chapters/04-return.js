// Chapter IV · Mars and the Return: scene geometry and choreography (build-time only).
// Every global here starts with `ret` because all chapter scripts share one scope.

// ---------------------------------------------------------------------------------------------
// Shared helpers. Templates call the scene builders many times, so each is wrapped in memo().
// ---------------------------------------------------------------------------------------------
function retBez(a, b, c, d, t) {
  const u = 1 - t;
  return [
    u * u * u * a[0] + 3 * u * u * t * b[0] + 3 * u * t * t * c[0] + t * t * t * d[0],
    u * u * u * a[1] + 3 * u * u * t * b[1] + 3 * u * t * t * c[1] + t * t * t * d[1],
  ];
}
// Cumulative arc length at every point of film.js's Catmull-Rom curve through `points`.
const retArcs = memo(function (points) {
  const segs = catmull(points);
  const acc = [0];
  let s = 0;
  segs.forEach((seg, i) => {
    let prev = points[i];
    for (let k = 1; k <= 20; k++) {
      const q = retBez(points[i], seg[0], seg[1], seg[2], k / 20);
      s += Math.hypot(q[0] - prev[0], q[1] - prev[1]);
      prev = q;
    }
    acc.push(s);
  });
  return acc;
});
// One stretch (points[from]..points[to]) of the full curve, keeping the full curve's control
// points, so separately drawn or flown parts join exactly where the whole curve would be.
const retPart = memo(function (points, from, to, pad) {
  const segs = catmull(points);
  const samples = [points[from]];
  for (let i = from; i < to; i++) for (let k = 1; k <= 12; k++) samples.push(retBez(points[i], segs[i][0], segs[i][1], segs[i][2], k / 12));
  const box = bbox(samples, pad === undefined ? 4 : pad);
  const o = points[from];
  const d = (fmt, ox, oy) => {
    const t = (q) => fmt(q[0] - ox) + " " + fmt(q[1] - oy);
    const out = [fmt === px ? "M 0 0" : "M " + t(o)];
    for (let i = from; i < to; i++) out.push(" C " + segs[i].map(t).join(" "));
    return out.join("");
  };
  return { box, d: d(r1, 0, 0), motion: d(px, o[0], o[1]), start: point(points, from), end: point(points, to) };
});
function retAt(id, item) { return when(id, item, 0); }

// ---------------------------------------------------------------------------------------------
// IV.1 Rovers to scale: side views in metres on one ground line (42 pt per metre).
// ---------------------------------------------------------------------------------------------
const RET_LINE = { ground: 318, k: 42, x0: 50, gaps: [26, 26, 22] };
// Each part is [x, bottom, width, height] in metres, measured from the rear wheel and the ground.
const RET_ROVER_ART = {
  sojourner: { L: 0.65, H: 0.3, r: 0.065, wheels: [0.07, 0.325, 0.58], links: [[0.07, 0.065, 0.2, 0.15, 0.325, 0.065], [0.325, 0.065, 0.45, 0.15, 0.58, 0.065]],
    parts: [[0.12, 0.13, 0.41, 0.09], [0.02, 0.245, 0.61, 0.025], [0.08, 0.27, 0.012, 0.03], [0.5, 0.22, 0.05, 0.025]] },
  mer: { L: 1.6, H: 1.5, r: 0.13, wheels: [0.16, 0.8, 1.44], links: [[0.16, 0.13, 0.5, 0.4, 0.8, 0.13], [0.8, 0.13, 1.12, 0.36, 1.44, 0.13]],
    arm: [[1.25, 0.45], [1.52, 0.4], [1.52, 0.26]],
    parts: [[0.35, 0.36, 0.9, 0.26], [0, 0.62, 1.6, 0.06], [1.15, 0.68, 0.05, 0.7], [1.04, 1.38, 0.28, 0.12], [0.3, 0.68, 0.025, 0.32], [0.5, 0.68, 0.22, 0.05]] },
  msl: { L: 3.0, H: 2.2, r: 0.25, wheels: [0.32, 1.5, 2.68], links: [[0.32, 0.25, 1.0, 0.72, 1.5, 0.25], [1.5, 0.25, 2.1, 0.66, 2.68, 0.25]],
    arm: [[2.45, 0.95], [2.92, 0.86], [2.92, 0.44]], rtg: [[0.05, 0.8], [0.5, 1.3], [0.7, 1.12], [0.28, 0.66]],
    parts: [[0.6, 0.66, 1.85, 0.46], [0.5, 1.12, 2.0, 0.06], [2.15, 1.18, 0.09, 0.8], [1.95, 1.98, 0.48, 0.22], [1.25, 1.18, 0.32, 0.08], [2.84, 0.26, 0.16, 0.18]] },
  m2020: { L: 3.0, H: 2.2, r: 0.26, wheels: [0.32, 1.5, 2.68], links: [[0.32, 0.26, 1.0, 0.72, 1.5, 0.26], [1.5, 0.26, 2.1, 0.66, 2.68, 0.26]],
    arm: [[2.45, 0.95], [2.9, 0.88], [2.9, 0.46]], rtg: [[0.05, 0.8], [0.5, 1.3], [0.7, 1.12], [0.28, 0.66]],
    parts: [[0.6, 0.66, 1.85, 0.46], [0.5, 1.12, 2.0, 0.06], [2.15, 1.18, 0.09, 0.8], [1.92, 1.97, 0.52, 0.23], [1.25, 1.18, 0.32, 0.08], [2.78, 0.24, 0.22, 0.24]] },
  ingenuity: { L: 1.2, H: 0.49, r: 0, wheels: [], links: [],
    legs: [[0.53, 0.12, 0.25, 0], [0.67, 0.12, 0.95, 0]],
    parts: [[0, 0.42, 1.2, 0.022], [0.05, 0.36, 1.1, 0.022], [0.59, 0.2, 0.02, 0.29], [0.5, 0.12, 0.2, 0.12], [0.48, 0.468, 0.24, 0.022]] },
};
const retRoverSvg = memo(function (key, fill) {
  const s = RET_ROVER_ART[key];
  const H = s.H, f = fill;
  const y = (up) => r1x(H - up);
  const sw = r1x(Math.max(0.012, s.r * 0.32 || 0.014));
  const pts = (list) => list.map((q) => r1x(q[0]) + "," + y(q[1])).join(" ");
  const line = (list) => '<polyline points="' + pts(list) + '" fill="none" stroke="' + f + '" stroke-width="' + sw + '" stroke-linejoin="round"/>';
  const out = s.parts.map((p) => '<rect x="' + r1x(p[0]) + '" y="' + y(p[1] + p[3]) + '" width="' + r1x(p[2]) + '" height="' + r1x(p[3]) + '" fill="' + f + '"/>');
  if (s.rtg) out.push('<polygon points="' + pts(s.rtg) + '" fill="' + f + '"/>');
  s.links.forEach((l) => out.push(line([[l[0], l[1]], [l[2], l[3]], [l[4], l[5]]])));
  if (s.arm) out.push(line(s.arm));
  (s.legs || []).forEach((l) => out.push(line([[l[0], l[1]], [l[2], l[3]]])));
  s.wheels.forEach((x) => out.push('<circle cx="' + r1x(x) + '" cy="' + y(s.r) + '" r="' + r1x(s.r) + '" fill="' + f + '"/>' +
    '<circle cx="' + r1x(x) + '" cy="' + y(s.r) + '" r="' + r1x(s.r * 0.36) + '" fill="#9a2f0e"/>'));
  return { vb: "0 0 " + s.L + " " + H, svg: out.join(""), L: s.L, H };
});
function r1x(n) { return Math.round(n * 1000) / 1000; }

const retLineup = memo(function () {
  const id = "ret-rovers", g = RET_LINE.ground, k = RET_LINE.k;
  let x = RET_LINE.x0;
  const list = data("retRovers").map((r, i) => {
    const w = r1(r.L * k), h = r1(r.H * k);
    const t = cue(id, 0) + 900 + i * 520;
    const o = Object.assign({}, r, {
      n: i + 1, x: r1(x), y: r1(g - h), w, h, t,
      art: retRoverSvg(r.key, i === 3 ? "#fde68a" : "#ffe6dc"),
      seq: enter(t, "rise-up", 800, sfx("servo")),
      labelSeq: enter(t + 360, "fade", 400),
      massSeq: enter(cue(id, 1) + 400 + i * 700, "float-in", 480),
    });
    x += w + (RET_LINE.gaps[i] || 0);
    return o;
  });
  list.forEach((o, i) => { o.lw = i < list.length - 1 ? r1(list[i + 1].x - o.x - 4) : 128; });
  return list;
});
// Ingenuity and a 1.8 m person stand at the end of the line-up, also to scale.
const retExtras = memo(function () {
  const l = retLineup(), last = l[l.length - 1], g = RET_LINE.ground, k = RET_LINE.k;
  const hx = r1(last.x + last.w + 10), px0 = r1(hx + 1.2 * k + 4);
  const id = "ret-rovers";
  return {
    heli: { x: hx, y: r1(g - 0.49 * k), w: r1(1.2 * k), h: r1(0.49 * k), art: retRoverSvg("ingenuity", "#ffe6dc"),
      seq: seq(enter(cue(id, 0) + 3200, "fade", 500),
        loop("motion-path-custom", cue(id, 4) + 700, 650, 3, sfx("rotor", { path: "M 0 0 L 0 " + px(-46), options: { autoReverse: true, smoothStart: 40, smoothEnd: 40 } }))) },
    person: { x: px0, y: r1(g - 1.8 * k), w: k, h: r1(1.8 * k), seq: enter(cue(id, 0) + 3000, "rise-up", 700) },
    labelSeq: enter(cue(id, 0) + 3500, "fade", 400),
  };
});
// Distance driven, ending with Perseverance edging past Opportunity's record.
const retDrive = memo(function () {
  const id = "ret-rovers", W = 176, max = 45.22;
  return data("retDrive").map((d, i) => {
    const last = i === 4;
    const t = cue(id, 3) + 300 + i * 420 + (last ? 400 : 0);
    const w = Math.max(2, r1((d.km / max) * W));
    const grow = last ? 2200 : 600;
    return Object.assign({}, d, {
      y: 366 + i * 15, w, vx: r1(666 + w + 5),
      seq: enter(t, "fade", 300), barSeq: enter(t, "wipe", grow, { direction: "left" }), valSeq: enter(t + grow, "fade", 300),
    });
  });
});
// Opportunity's design life against its real one, in sols.
const retSols = memo(function () {
  const id = "ret-rovers", t = cue(id, 2), W = 190;
  return [
    { l: "Planned", v: "90 sols", w: Math.max(3, r1((90 / 5111) * W)), y: 314, at: t + 1300, grow: 300 },
    { l: "Worked", v: "5,111 sols", w: W, y: 329, at: t + 2000, grow: 2600 },
  ].map((s) => Object.assign(s, {
    vx: r1(666 + s.w + 5), seq: enter(s.at, "fade", 300),
    barSeq: enter(s.at, "wipe", s.grow, { direction: "left" }), valSeq: enter(s.at + s.grow, "fade", 300),
  }));
});
// Ingenuity's 72 flights, one dot each, in three rows of 24 that fill left to right in turn.
const retFlightRows = memo(function () {
  const per = 770, t0 = Math.max(cue("ret-rovers", 4) + 300, said("ret-rovers", 4, "seventy-two flights") - 3 * per);
  const dots = Array.from({ length: 24 }, (_, c) => '<circle cx="' + (3 + c * 10) + '" cy="3" r="3" fill="#ffe6dc"/>').join("");
  return [0, 1, 2].map((r) => ({ y: 437 + r * 10, svg: dots, seq: enter(t0 + r * per, "wipe", per, sfx("blip", { direction: "left" })) }));
});

// ---------------------------------------------------------------------------------------------
// IV.2 Getting to Mars: an idealised Hohmann transfer and the seven minutes of entry,
// descent and landing. Planets and spacecraft fly the same point lists the orbits are drawn from.
// ---------------------------------------------------------------------------------------------
const RET_SUN = { x: 214, y: 296, re: 104, rm: 158, lead: 44, synodic: 0.135 };
function retOrbitAt(r, deg) {
  const a = (deg * Math.PI) / 180;
  return [r1(RET_SUN.x + r * Math.cos(a)), r1(RET_SUN.y + r * Math.sin(a))];
}
const retHohmann = memo(function () {
  const id = "ret-transfer", S = RET_SUN;
  // Screen y points down, so a falling angle is counter-clockwise: the planets' true direction.
  const shift = 360 * S.synodic;
  const tIn = cue(id, 0) + 1500, dIn = 5600;
  const tTr = cue(id, 1) + 2600, dTr = 4800;
  const eIntro = ellipsePts(S.x, S.y, S.re, S.re, 180 + shift, 80, -(2 + S.synodic));
  const mIntro = ellipsePts(S.x, S.y, S.rm, S.rm, 180 - S.lead + shift, 48, -(1 + S.synodic));
  const eRun = ellipsePts(S.x, S.y, S.re, S.re, 180, 30, -255 / 360);
  const mRun = ellipsePts(S.x, S.y, S.rm, S.rm, 180 - S.lead, 18, -136 / 360);
  const a = (S.re + S.rm) / 2, c = (S.rm - S.re) / 2, b = Math.sqrt(S.re * S.rm);
  const craft = ellipsePts(S.x + c, S.y, a, b, 180, 30, -0.5);
  const lin = { options: { smoothStart: 0, smoothEnd: 0 } };
  const dot = (pts, size) => ({ x: r1(pts[0][0] - size / 2), y: r1(pts[0][1] - size / 2), size });
  const box = bbox(craft, 3);
  const wedgeR = 42;
  const wEnd = retOrbitAt(wedgeR, 180), wStart = retOrbitAt(wedgeR, 180 - S.lead);
  return {
    tIn, dIn, tTr, dTr,
    earthIntro: Object.assign(dot(eIntro, 12), { seq: seq(enter(tIn - 600, "zoom", 400), along(tIn, dIn, eIntro, lin), leave(tIn + dIn, "appear", 1)) }),
    marsIntro: Object.assign(dot(mIntro, 11), { seq: seq(enter(tIn - 400, "zoom", 400), along(tIn, dIn, mIntro, lin), leave(tIn + dIn, "appear", 1)) }),
    earth: Object.assign(dot(eRun, 12), { seq: seq(enter(tIn + dIn, "appear", 1), along(tTr, dTr, eRun, lin)) }),
    mars: Object.assign(dot(mRun, 11), { seq: seq(enter(tIn + dIn, "appear", 1), along(tTr, dTr, mRun, lin), loop("emphasis-pulse", tTr + dTr, 500, 2)) }),
    craft: Object.assign(dot(craft, 7), { seq: seq(enter(tTr - 300, "zoom", 300, sfx("burn")), along(tTr, dTr, craft, lin)) }),
    path: { box, d: svgD(craft, 0, 0), seq: enter(cue(id, 1) + 900, "wipe", 1400, { direction: "bottom" }) },
    orbitBox: { x: S.x - S.rm - 3, y: S.y - S.rm - 3, w: 2 * S.rm + 6, h: 2 * S.rm + 6, vb: (S.x - S.rm - 3) + " " + (S.y - S.rm - 3) + " " + (2 * S.rm + 6) + " " + (2 * S.rm + 6) },
    wedge: {
      box: { x: S.x - 128, y: S.y - 10, w: 132, h: 132, vb: (S.x - 128) + " " + (S.y - 10) + " 132 132" },
      d: "M " + S.x + " " + S.y + " L " + retOrbitAt(S.re, 180).join(" ") + " M " + S.x + " " + S.y + " L " + retOrbitAt(S.rm - 32, 180 - S.lead).join(" ") +
        " M " + wEnd.join(" ") + " A " + wedgeR + " " + wedgeR + " 0 0 0 " + wStart.join(" "),
      label: retOrbitAt(wedgeR + 14, 180 - S.lead / 2),
      seq: seq(enter(cue(id, 1) + 300, "fade", 400), leave(tTr - 200, "fade", 300)),
    },
    launch: retOrbitAt(S.re, 180), arrive: retOrbitAt(S.rm, 0), mid: [r1(S.x + c), r1(S.y + b)],
  };
});
// EDL on a time axis (0-420 s) against a square-root altitude scale (schematic shape).
const RET_EDL = { x0: 530, x1: 900, g: 446, top: 290, tMax: 420, aMax: 125 };
const RET_EDL_PROFILE = [[0, 125], [40, 95], [80, 62], [120, 38], [160, 24], [200, 16], [240, 11], [280, 7], [320, 3.5], [360, 1.0], [390, 0.12], [405, 0.02], [420, 0]];
function retEdlPt(t, km) {
  const E = RET_EDL;
  return [r1(E.x0 + (t / E.tMax) * (E.x1 - E.x0)), r1(E.g - E.top * Math.sqrt(km / E.aMax))];
}
const retEdl = memo(function () {
  const id = "ret-transfer";
  const pts = RET_EDL_PROFILE.map(([t, km]) => retEdlPt(t, km));
  const iChute = 6, iCrane = 11, iEnd = pts.length - 1;
  const t1 = cue(id, 3) + 200, t2 = said(id, 3, "eleven kilometers up"), t3 = cue(id, 4) + 600, t4 = cue(id, 5) + 200;
  const lin = { options: { smoothStart: 0, smoothEnd: 0 } };
  const legs = [
    { part: retPart(pts, 0, iChute), t: t1, end: t2, size: 9, tone: "heat" },
    { part: retPart(pts, iChute, iCrane), t: t2, end: t3, size: 8, tone: "chute" },
    { part: retPart(pts, iCrane, iEnd), t: t3, end: t4, size: 8, tone: "lander" },
  ].map((l, i) => Object.assign(l, {
    x: r1(l.part.start.x - l.size / 2), y: r1(l.part.start.y - l.size / 2),
    seq: seq(enter(l.t - (i === 0 ? 300 : 0), i === 0 ? "zoom" : "appear", i === 0 ? 300 : 1),
      [fx("motion-path-custom", l.t + (i === 0 ? 0 : 40), l.end - l.t - 40, Object.assign({ path: l.part.motion }, lin))],
      i < 2 ? leave(l.end, "appear", 1) : []),
  }));
  const offsets = [[-8, -26], [6, -24], [-26, -30], [2, -28]];
  const marks = [0, iChute, iCrane, iEnd].map((k, i) => ({ x: r1(pts[k][0] + offsets[i][0]), y: r1(pts[k][1] + offsets[i][1]), t: [t1, t2, t3, t4][i] }));
  const keys = beat(id).hots.map((h, i) => Object.assign({ n: i + 1 }, h, { seq: enter(marks[i].t, "zoom", 360, sfx(["entry-roar", "chute-pop", "retro-burst", "contact-thud"][i])), keySeq: enter(marks[i].t + 120, "fade", 360), x: marks[i].x, y: marks[i].y }));
  const reads = [
    { v: "≈20,000 km/h", l: "ENTRY SPEED", t: t1, out: t2 },
    { v: "1,512 km/h", l: "PARACHUTE OPENS · 11 KM UP", t: t2, out: t3 },
    { v: "20 m", l: "SKY CRANE HOVER,\n6.4\u00a0M\u00a0CABLES", t: t3, out: t4 },
    { v: "≈7 min", l: "TOUCHDOWN · 18 FEB 2021", t: t4 },
  ].map((r) => Object.assign(r, { seq: r.out ? seq(enter(r.t, "fade", 260), leave(r.out - 160, "fade", 200)) : enter(r.t, "zoom", 360) }));
  return {
    pts, legs, keys, reads, t1, t2, t3, t4,
    curve: { box: bbox(pts, 3), d: svgD(pts, 0, 0), seq: enter(said(id, 2, "seven minutes of terror") + 600, "wipe", 1800, { direction: "left" }) },
  };
});

// ---------------------------------------------------------------------------------------------
// IV.3 Saturn V and SLS to scale (2.9 pt per metre) with a butterfly table between them.
// ---------------------------------------------------------------------------------------------
const RET_RK = { g: 470, k: 2.9, lx: 392, rx: 524, max: 230, y0: 156, pitch: 50 };
const retRocketRows = memo(function () {
  const id = "ret-rockets", R = RET_RK;
  const tone = (win, side) => (win === side ? "win" : win ? "lose" : "even");
  return data("retRockets").map((r, i) => {
    const t = retAt(id, r);
    const y = R.y0 + i * R.pitch;
    const top = Math.max(r.sv || 0, r.sls || 0) || 1;
    const wl = r1(((r.sv || 0) / top) * R.max), wr = r1(((r.sls || 0) / top) * R.max);
    const wlo = r.svLo ? r1((r.svLo / top) * R.max) : wl;
    const crew = r.kind === "crew";
    return Object.assign({}, r, {
      i, y, wl, wr, wlo, svTone: tone(r.win, "sv"), slsTone: tone(r.win, "sls"),
      vy: r.kind === "bar" ? y : y + 6, ly: r.kind === "bar" ? y + 10 : y + 8,
      vlx: crew ? R.lx - 290 : R.lx - 230, vrx: crew ? R.rx + 66 : R.rx,
      seq: enter(t, "fade", 360),
      leftSeq: enter(t + 120, "wipe", 800, { direction: "right" }),
      rightSeq: enter(t + 120, "wipe", 800, { direction: "left" }),
      valSeq: enter(t + 700, "fade", 360),
    });
  });
});
const retRocketBars = memo(function () { return retRocketRows().filter((r) => r.kind === "bar"); });
const retRocketRange = memo(function () { return retRocketRows().filter((r) => r.svLo); });
// The crew row: one figure per seat, each side drawn as a single picture that wipes out from the table's spine.
const retRocketCrew = memo(function () {
  const r = retRocketRows().find((row) => row.kind === "crew");
  const fig = A.person("#e8ecff");
  const side = (n, right) => {
    const w = n * 15 - 4;
    const figs = Array.from({ length: n }, (_, j) => '<svg x="' + (right ? j * 15 : w - 11 - j * 15) + '" y="0" width="11" height="20" viewBox="' + fig.vb + '">' + fig.svg + "</svg>").join("");
    return { x: right ? RET_RK.rx + 2 : RET_RK.lx - 2 - w, y: r.y + 4, w, vb: "0 0 " + w + " 20", svg: figs, seq: enter(retAt("ret-rockets", r) + 200, "wipe", 500 + n * 120, { direction: right ? "left" : "right" }) };
  };
  return [side(r.sv, false), side(r.sls, true)];
});
const retRocketArt = memo(function () {
  const R = RET_RK, id = "ret-rockets";
  const fig = (art, mx, my) => {
    const v = art.vb.split(" ").map(Number);
    const w = r1(v[2] * R.k), h = r1(v[3] * R.k);
    return { art, w, h, x: r1(mx - w / 2), y: r1(R.g - h) };
  };
  const t = cue(id, 1);
  const launch = cue(id, 5) + 1500, rise = 3400;
  // audio/sfx/launch-roar.wav runs 7.5 s; the slide holds until it has died away (see the slide's advance-after).
  const roarMs = 7500;
  const up = { path: "M 0 0 L 0 " + px(-560), options: { smoothStart: 85, smoothEnd: 0 } };
  const sv = Object.assign(fig(A.saturnV("#e5e7eb"), 92), { seq: enter(t + 300, "wipe", 1500, { direction: "bottom" }) });
  const sls = Object.assign(fig(A.sls("#f8fafc", "#e8772e"), 826), {
    seq: seq(enter(t + 800, "wipe", 1500, { direction: "bottom" }), loop("emphasis-teeter", launch - 300, 180, 2), [fx("motion-path-custom", launch, rise, sfx("launch-roar", up))]),
  });
  const lib = Object.assign({}, liberty(R.k, 907, R.g), { seq: enter(said(id, 1, "the Statue of Liberty") - 600, "fade", 900) });
  return {
    sv, sls, lib, launch, rise, hold: launch + roarMs,
    flame: { x: 812, y: 462, w: 28, h: 30, seq: seq(enter(launch - 500, "zoom", 300), loop("emphasis-pulse", launch - 200, 240, 6), [fx("motion-path-custom", launch, rise, up)]) },
    smoke: [[748, 452, 62, 34], [858, 454, 70, 32], [790, 460, 48, 26]].map((s, i) => ({ x: s[0], y: s[1], w: s[2], h: s[3],
      seq: seq(enter(launch - 300 + i * 160, "zoom", 500), [fx("emphasis-grow-shrink", launch + 200 + i * 160, 2600, { options: { amount: 150 } })], leave(launch + 2600, "fade", 900)) })),
  };
});

// ---------------------------------------------------------------------------------------------
// IV.4 Artemis II. Orion flies film.js's free-return figure eight; the distance chart below is
// the same flight in mission time, wiped in step with Orion so the peak arrives at the far side.
// ---------------------------------------------------------------------------------------------
const RET_FR = { ex: 150, ey: 214, er: 52, mx: 812, my: 196, mr: 32 };
const RET_MET = { tli: 1.05, far: 5.02, end: 9.0639, day2: 0.0589 };
const retFree = memo(function () {
  const F = RET_FR, id = "ret-artemis";
  const pts = freeReturnPts(F.ex, F.ey, F.mx, F.my, F.mr);
  const arcs = retArcs(pts);
  const f5 = arcs[5] / arcs[pts.length - 1];
  const tStart = cue(id, 3) + 200, tFar = cue(id, 4) + 1200, tli = said(id, 2, "a five-minute, fifty-second engine burn");
  const dur = Math.round((tFar - tStart) / f5);
  const lin = { options: { smoothStart: 0, smoothEnd: 0 } };
  const fly = seq(enter(cue(id, 0) + 900, "zoom", 400), along(tStart, dur, pts, lin));
  const start = point(pts, 0);
  return {
    pts, f5, tStart, tFar, dur, tEnd: tStart + dur, start, far: point(pts, 5),
    out: Object.assign(retPart(pts, 0, 5), { seq: enter(tli - 200, "wipe", 2400, { direction: "left" }) }),
    back: Object.assign(retPart(pts, 5, pts.length - 1), { seq: enter(tli + 1600, "wipe", 2400, { direction: "right" }) }),
    orion: { x: r1(start.x - 4.5), y: r1(start.y - 4.5), seq: fly },
    halo: { x: r1(start.x - 10), y: r1(start.y - 10), seq: seq(fly, loop("emphasis-pulse", tStart + 200, 600, Math.max(1, Math.floor(dur / 1200)))) },
    tag: { x: r1(start.x + 8), y: r1(start.y - 15), seq: fly },
    tli: { x: r1(start.x - 13), y: r1(start.y - 13), seq: seq(enter(tli, "zoom", 300, sfx("burn")), loop("emphasis-pulse", tli + 300, 420, 6), leave(tli + 3100, "fade", 400)) },
    ring: { x: r1(pts[5][0] - 14), y: r1(pts[5][1] - 14), seq: seq(enter(tFar - 300, "zoom", 300, sfx("ping")), loop("emphasis-pulse", tFar, 500, 4)) },
  };
});
// Mission elapsed time (days) to slide time: launch to TLI wipes in during the first captions,
// TLI to splashdown runs in step with Orion's flight.
const retMetT = memo(function (m) {
  const F = retFree(), id = "ret-artemis";
  const a0 = cue(id, 0) + 1200, a1 = said(id, 2, "a five-minute, fifty-second engine burn") + 700;
  if (m <= RET_MET.tli) return Math.round(a0 + (m / RET_MET.tli) * (a1 - a0));
  return Math.round(F.tStart + ((m - RET_MET.tli) / (RET_MET.end - RET_MET.tli)) * F.dur);
});
const RET_CH = { x0: 60, x1: 510, y0: 432, h: 110, kmMax: 420000, peak: 406771, apollo13: 400171 };
// Approximate shape of the distance profile (fraction of the 406,771 km peak by mission day).
const RET_DIST = [[0, 0], [0.5, 0.08], [1.05, 0.07], [2, 0.33], [3, 0.6], [4, 0.84], [5.02, 1], [6, 0.86], [7, 0.6], [8, 0.31], [8.7, 0.1], [9.0639, 0]];
function retChX(m) { return r1(RET_CH.x0 + (m / RET_MET.end) * (RET_CH.x1 - RET_CH.x0)); }
function retChY(km) { return r1(RET_CH.y0 - (km / RET_CH.kmMax) * RET_CH.h); }
const retChart = memo(function () {
  const C = RET_CH, F = retFree(), id = "ret-artemis";
  const pts = RET_DIST.map(([m, f]) => [retChX(m), retChY(f * C.peak)]);
  const a = retPart(pts, 0, 2, 3), b = retPart(pts, 2, pts.length - 1, 3);
  const tA0 = retMetT(0), tA1 = retMetT(RET_MET.tli);
  const dot = (k, t, sound) => ({ x: r1(pts[k][0] - 4), y: r1(pts[k][1] - 4), seq: enter(t, "zoom", 300, sfx(sound)) });
  const days = data("retDays").map((d, i) => {
    const m0 = Math.max(0, i - 1 + RET_MET.day2), m1 = Math.min(RET_MET.end, i + RET_MET.day2);
    const x = retChX(m0), w = r1(Math.max(1.5, retChX(m1) - x - 1.5));
    return Object.assign({}, d, { x, w, label: w > 20 ? (i === 1 ? d.d + " " + d.m : d.d) : "", seq: enter(retMetT(m0), "fade", 300) });
  });
  const cells = days.map((d) => '<rect x="' + r1(d.x - 60) + '" y="0" width="' + d.w + '" height="15" fill="#1b2552"/>').join("");
  return {
    pts, days, cells,
    a: Object.assign(a, { seq: enter(tA0, "wipe", tA1 - tA0, { direction: "left" }) }),
    b: Object.assign(b, { seq: enter(F.tStart, "wipe", F.dur, { direction: "left" }) }),
    dots: [dot(0, cue(id, 0) + 900, "launch-far"), dot(2, tA1), dot(6, retMetT(RET_MET.far)), dot(pts.length - 1, F.tEnd, "splash")],
    peak: { x: r1(retChX(RET_MET.far) - 60), y: r1(retChY(C.peak) - 17), seq: enter(retMetT(RET_MET.far) + 200, "float-in", 400) },
    a13: { y: retChY(C.apollo13), seq: enter(cue(id, 4) + 600, "wipe", 900, { direction: "left" }), labelSeq: enter(cue(id, 4) + 1300, "fade", 400) },
    tli: { x: r1(retChX(RET_MET.tli) + 2) },
  };
});
const retCrew = memo(function () {
  const id = "ret-artemis";
  // Cards run left to right as the crew stand in the photo; they light in the order the caption names them.
  return data("retCrew").map((c, i) => Object.assign({}, c, { x: 548 + i * 92, seq: enter(cue(id, 1) + 500 + (3 - i) * 650, "float-in", 480) }));
});

// ---------------------------------------------------------------------------------------------
// IV.5 What's next: a four-stop road over the Earthset photograph.
// ---------------------------------------------------------------------------------------------
// The photograph and its cut-out ground (tools/earthset_ground.py) both push in about Earth's
// centre on the limb, the near ground faster than Earth: the parallax of flying toward it. With
// the anchor on a limb that curves away below it, the ground's edge always stays above the
// photograph's own. Grow/shrink scales about the plate's centre, so a straight glide of
// -(s - 1) * (anchor - centre) over the same time holds the anchor still.
const RET_EARTHSET = { ax: 682 / 1440, ay: 404 / 690, far: 105, near: 114 };
function retPush(amount) {
  const dur = sceneMs("ret-next"), s = amount / 100;
  const dx = (RET_EARTHSET.ax - 0.5) * 960, dy = (RET_EARTHSET.ay - 0.5) * 460; // .plate is 960 x 460 pt
  const lin = { options: { smoothStart: 0, smoothEnd: 0 } };
  return seq(fx("emphasis-grow-shrink", 0, dur, { options: { amount } }), glide(0, dur, -(s - 1) * dx, -(s - 1) * dy, lin));
}
const retRoad = memo(function () {
  const id = "ret-next";
  return data("retRoad").map((r, i) => {
    const t = retAt(id, r);
    return Object.assign({}, r, { x: 48 + i * 220, seq: enter(t, "float-in", 520, sfx("blip")), chipSeq: enter(t + 200, "zoom", 320) });
  });
});
