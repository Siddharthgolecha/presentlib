// Chapter I · The Race: scene geometry and choreography. Every global here starts with `race`
// because all chapter scripts share one scope.

// ---------------------------------------------------------------------------------------------
// I.1 Head-to-head scoreboard: rows land in date order and each side's tally counts up.
// ---------------------------------------------------------------------------------------------
const raceBoard = memo(function () {
  const id = "race";
  let ussr = 0, usa = 0;
  return data("raceFirsts").map((r, i) => {
    const t = i <= 6 ? cue(id, 0) + 700 + i * 1500 : cue(id, 2) + 200 + (i - 7) * 1150;
    if (r.side === "ussr") ussr += 1; else usa += 1;
    return Object.assign({}, r, {
      i, ms: t, ussr, usa, y: 108 + i * 27,
      seq: enter(t, "fly", 600, { direction: r.side === "ussr" ? "left" : "right" }),
      dateSeq: enter(t + 200, "fade", 300),
    });
  });
});
// One number per value: each replaces the last the moment that side scores.
const raceTally = memo(function (side) {
  const hits = raceBoard().filter((r) => r.side === side);
  const out = [{ v: 0, seq: leave(hits[0].ms + 230, "fade", 120) }];
  hits.forEach((h, k) => {
    const next = hits[k + 1];
    out.push({ v: k + 1, seq: seq(enter(h.ms + 250, "zoom", 320, sfx("chip-tick")), next ? leave(next.ms + 230, "fade", 120) : []) });
  });
  return out;
});

// ---------------------------------------------------------------------------------------------
// I.2 Vostok 1 on a two-hour mission dial. The capsule rides the ring at constant speed, so
// its angle is the mission clock and every event lights exactly when the capsule reaches it.
// ---------------------------------------------------------------------------------------------
const RACE_DIAL = { cx: 236, cy: 274, r: 150, span: 120 };
function raceDialPt(min, radius) {
  const a = (-90 + (360 * min) / RACE_DIAL.span) * Math.PI / 180;
  const rr = radius === undefined ? RACE_DIAL.r : radius;
  return [r1(RACE_DIAL.cx + rr * Math.cos(a)), r1(RACE_DIAL.cy + rr * Math.sin(a))];
}
const raceVostokRun = memo(function () {
  const t0 = cue("vostok", 0) + 600;
  const dur = cue("vostok", 3) - cue("vostok", 0);
  return { t0, dur, at: (m) => Math.round(t0 + (dur * m) / 108) };
});
// Launch, third-stage cutoff, retro-fire, the snagged cable and the ejection, in data order.
const RACE_VOSTOK_SFX = ["launch-far", "stage-clunk", "retro-burst", "latch-clank", "chute-pop"];
const raceVostokEvents = memo(function () {
  const run = raceVostokRun();
  return data("raceVostok").map((e, i) => {
    const p = raceDialPt(e.m);
    const t = run.at(e.m);
    return Object.assign({ n: i + 1 }, e, { x: r1(p[0] - 8), y: r1(p[1] - 8), seq: enter(t, "zoom", 320, sfx(RACE_VOSTOK_SFX[i])), keySeq: enter(t + 100, "fade", 360) });
  });
});
const raceVostokFlight = memo(function () {
  const run = raceVostokRun();
  const pts = [];
  for (let m = 0; m <= 108; m += 3) pts.push(raceDialPt(m));
  return { start: { x: pts[0][0], y: pts[0][1] }, seq: seq(enter(run.t0 - 300, "fade", 300), along(run.t0, run.dur, pts, { options: { smoothStart: 0, smoothEnd: 0 } })) };
});
const raceDialBox = memo(function (pad) { const r = RACE_DIAL.r + (pad || 8); return { x: RACE_DIAL.cx - r, y: RACE_DIAL.cy - r, w: 2 * r, h: 2 * r, vb: (RACE_DIAL.cx - r) + " " + (RACE_DIAL.cy - r) + " " + 2 * r + " " + 2 * r }; });
// Five-minute ticks, longer every quarter hour, with minute labels inside the ring.
const raceDialTicks = memo(function () {
  let out = "";
  for (let m = 0; m < 120; m += 5) {
    const long = m % 15 === 0;
    const a = raceDialPt(m, RACE_DIAL.r - (long ? 7 : 4)), b = raceDialPt(m, RACE_DIAL.r + (long ? 7 : 4));
    out += '<line x1="' + a[0] + '" y1="' + a[1] + '" x2="' + b[0] + '" y2="' + b[1] + '" stroke="#dbe6ff" stroke-width="' + (long ? 1.6 : 0.9) + '"/>';
  }
  return '<circle cx="' + RACE_DIAL.cx + '" cy="' + RACE_DIAL.cy + '" r="' + RACE_DIAL.r + '" fill="none" stroke="#5f86e8" stroke-width="2"/>' + out;
});
// The flown part of the dial as an arc. A one-spoke Wheel reveals it clockwise from 12 o'clock;
// stretching the Wheel to the full circle keeps its edge on the capsule.
const raceDialArc = memo(function () {
  const end = raceDialPt(108);
  const top = raceDialPt(0);
  const run = raceVostokRun();
  return {
    d: "M " + top[0] + " " + top[1] + " A " + RACE_DIAL.r + " " + RACE_DIAL.r + " 0 1 1 " + end[0] + " " + end[1],
    seq: [fx("entrance-wheel", run.t0, (run.dur * RACE_DIAL.span) / 108, { option: "1-spoke" })],
  };
});
const raceDialLabels = memo(function () {
  return [0, 30, 60, 90].map((m) => { const p = raceDialPt(m, RACE_DIAL.r - 22); return { m, x: r1(p[0] - 20), y: r1(p[1] - 6) }; });
});

// ---------------------------------------------------------------------------------------------
// Saturn V parts are drawn in metres (art.js); these place them at any scale.
// ---------------------------------------------------------------------------------------------
function raceStack(cx, top, k) {
  const part = (key, y0, art) => {
    const [vx, vy, vw, vh] = art.vb.split(" ").map(Number);
    return { key, vb: art.vb, svg: art.svg, x: r1(cx + vx * k), y: r1(top + vy * k), w: r1(vw * k), h: r1(vh * k), bottom: r1(top + (vy + vh) * k) };
  };
  return {
    les: part("les", 0, A.saturnLes), upper: part("upper", 10, A.saturnUpper),
    second: part("second", 51, A.saturnSecond), first: part("first", 68, A.saturnFirst),
  };
}
const RACE_SV = { cx: 262, top: 64, k: 3.78 };
const raceSaturn = memo(function () { return raceStack(RACE_SV.cx, RACE_SV.top, RACE_SV.k); });
const raceSaturnHots = memo(function () {
  return hots("saturn-v").map((h) => Object.assign(h, { x: RACE_SV.cx + 30, y: r1(RACE_SV.top + h.m * RACE_SV.k - 8) }));
});
// Scale figures stand on the same ground line as the rocket (1 unit = 1 m).
function raceFigure(art, cx) {
  const [vx, vy, vw, vh] = art.vb.split(" ").map(Number);
  const ground = RACE_SV.top + 111 * RACE_SV.k;
  return { vb: art.vb, svg: art.svg, x: r1(cx + vx * RACE_SV.k), y: r1(ground - vh * RACE_SV.k), w: r1(vw * RACE_SV.k), h: r1(vh * RACE_SV.k) };
}
// The photographed statue on the same ground line and scale as the rocket.
function raceLiberty() { return liberty(RACE_SV.k, 110, RACE_SV.top + 111 * RACE_SV.k); }

// ---------------------------------------------------------------------------------------------
// I.4 Liftoff: NASA's launch commentary (Jack King) counts the film down on the third caption.
// The big digits land on his words, measured from audio/archival/a11-countdown.wav (ms into the
// clip). He says "ignition sequence start" over 8 and 7, so those two are spaced evenly between 9
// and 6. T0 is his "zero"; his "Liftoff!" opens the next caption.
// ---------------------------------------------------------------------------------------------
const RACE_COUNT = { 12: 3930, 11: 4740, 10: 5690, 9: 6590, 8: 7810, 7: 9040, 6: 10260, 5: 11010, 4: 11990, 3: 12850, 2: 13880, 1: 14860, 0: 16060 };
const raceT0 = memo(function () { return cue("liftoff", 2) + RACE_COUNT[0]; });
const raceCountdown = memo(function () {
  const c0 = cue("liftoff", 2), out = [];
  for (let n = 12; n >= 1; n--) {
    const t = c0 + RACE_COUNT[n], next = c0 + RACE_COUNT[n - 1];
    out.push({ n, seq: seq(enter(t, "zoom", 220), leave(Math.min(t + 780, next - 200), "fade", 180)) });
  }
  return out;
});
const raceShake = memo(function () {
  return along(raceT0(), 1800, [[0, 0], [2.5, -2], [-2.5, 1.5], [2, 1.5], [-2, -1.5], [1.2, 0.8], [-0.8, -0.5], [0, 0]], { options: { smoothStart: 0, smoothEnd: 0 } });
});

// ---------------------------------------------------------------------------------------------
// I.5 Ascent: altitude against mission time, replayed 30x faster than real time. The curve is a
// monotone cubic through the SP-4029 events, so it never overshoots between them. A left-to-right
// Wipe reveals it at constant speed, which makes its edge the mission clock.
// ---------------------------------------------------------------------------------------------
const RACE_CH = { x: 72, y0: 446, w: 480, h: 320, tMax: 720, kmMax: 200, speed: 30 };
function raceChX(s) { return r1(RACE_CH.x + (s / RACE_CH.tMax) * RACE_CH.w); }
function raceChY(km) { return r1(RACE_CH.y0 - (km / RACE_CH.kmMax) * RACE_CH.h); }
function raceMonotone(xs, ys) {
  const n = xs.length, d = [], m = [];
  for (let i = 0; i < n - 1; i++) d.push((ys[i + 1] - ys[i]) / (xs[i + 1] - xs[i]));
  m[0] = d[0]; m[n - 1] = d[n - 2];
  for (let i = 1; i < n - 1; i++) m[i] = d[i - 1] * d[i] <= 0 ? 0 : (3 * (xs[i + 1] - xs[i - 1])) / ((2 * xs[i + 1] - xs[i] - xs[i - 1]) / d[i - 1] + (xs[i + 1] + xs[i] - 2 * xs[i - 1]) / d[i]);
  m[0] = 0;
  return (x) => {
    let i = 0;
    while (i < n - 2 && x > xs[i + 1]) i++;
    const h = xs[i + 1] - xs[i], t = (x - xs[i]) / h;
    const h00 = 2 * t * t * t - 3 * t * t + 1, h10 = t * t * t - 2 * t * t + t, h01 = -2 * t * t * t + 3 * t * t, h11 = t * t * t - t * t;
    return h00 * ys[i] + h10 * h * m[i] + h01 * ys[i + 1] + h11 * h * m[i + 1];
  };
}
const raceAltitude = memo(function () {
  const known = data("raceAscent").filter((e) => !e.approx);
  return raceMonotone([0].concat(known.map((e) => e.s)), [0].concat(known.map((e) => e.km)));
});
const raceReplayStart = memo(function () { return cue("ascent", 1) + 300 - Math.round((161.6 * 1000) / RACE_CH.speed); });
function raceAt(s) { return Math.round(raceReplayStart() + (s * 1000) / RACE_CH.speed); }
const raceCurve = memo(function () {
  const alt = raceAltitude();
  const end = 709;
  let d = "";
  for (let s = 0; s <= end; s += 4) d += (s ? " L " : "M ") + raceChX(s) + " " + raceChY(alt(Math.min(s, end)));
  d += " L " + raceChX(end) + " " + raceChY(alt(end));
  const x = RACE_CH.x, y = raceChY(200) - 4, w = r1(raceChX(end) - x), h = r1(RACE_CH.y0 + 4 - y);
  return { d, x, y, w, h, vb: x + " " + y + " " + w + " " + h, seq: enter(raceAt(0), "wipe", (end * 1000) / RACE_CH.speed, { direction: "left", options: { smoothStart: 0, smoothEnd: 0 } }) };
});
const raceAscentEvents = memo(function () {
  const alt = raceAltitude();
  return data("raceAscent").map((e) => {
    const cx = raceChX(e.s), cy = raceChY(e.approx ? alt(e.s) : e.km);
    const t = raceAt(e.s);
    return Object.assign({}, e, { x: r1(cx - 5), y: r1(cy - 5), lx: r1(cx + e.dx), ly: r1(cy + e.dy), seq: enter(t, "zoom", 260, sfx("blip")), labelSeq: enter(t + 120, "fade", 300) });
  });
});
const raceAxis = memo(function () {
  return {
    km: [0, 50, 100, 150, 200].map((v) => ({ v, y: r1(raceChY(v) - 6) })),
    min: [0, 2, 4, 6, 8, 10, 12].map((v) => ({ v, x: r1(raceChX(v * 60) - 15) })),
  };
});
// The stack beside the chart sheds each stage at its real event time.
const RACE_ST = { cx: 762, top: 104, k: 3.05 };
const raceAscentStack = memo(function () { return raceStack(RACE_ST.cx, RACE_ST.top, RACE_ST.k); });
function raceDrop(s, dy) { return seq(glide(raceAt(s), 1500, 0, dy, sfx("stage-sep", { options: { smoothStart: 40, smoothEnd: 0 } })), leave(raceAt(s) + 700, "fade", 800)); }
function raceFlame(fromS, toS, sound) {
  const a = raceAt(fromS), b = raceAt(toS);
  return seq(enter(a, "zoom", 260, sfx(sound)), loop("emphasis-transparency", a + 260, 160, Math.max(1, Math.floor((b - a - 300) / 320)), { options: { amount: 45, autoReverse: true } }), leave(b, "fade", 160));
}
function raceStageLabel(fromS, toS) { return toS ? seq(enter(raceAt(fromS), "fade", 300), leave(raceAt(toS), "fade", 300)) : enter(raceAt(fromS), "fade", 300); }
function raceSky() { return enter(raceAt(0), "fade", (560 * 1000) / RACE_CH.speed); }

// ---------------------------------------------------------------------------------------------
// I.6 Mission profile: one point list feeds the drawn route and the travelling marker. The
// marker moves at constant speed, so each step lights at its share of the route's length.
// ---------------------------------------------------------------------------------------------
const RACE_E = { x: 150, y: 238, r: 56 }, RACE_M = { x: 792, y: 238, r: 40 };
function raceAround(c, radius, deg) { const a = deg * Math.PI / 180; return [r1(c.x + radius * Math.cos(a)), r1(c.y + radius * Math.sin(a))]; }
const raceRoute = memo(function () {
  const E = RACE_E, M = RACE_M;
  const parking = [-40, 20, 80, 140, 200, 260, 310].map((a) => raceAround(E, 74, a));
  const out = [[E.x + 110, E.y - 86], [E.x + 210, E.y - 108], [E.x + 320, E.y - 104], [E.x + 420, E.y - 70], [M.x - 142, M.y], [M.x - 64, M.y + 54], [M.x + 10, M.y + 60]];
  const lunar = ellipsePts(M.x, M.y, 60, 60, 30, 24, -2).map((q) => [r1(q[0]), r1(q[1])]);
  const home = [[M.x + 34, M.y - 76], [M.x - 60, M.y - 64], [M.x - 142, M.y], [E.x + 420, E.y + 72], [E.x + 320, E.y + 104], [E.x + 210, E.y + 104], [E.x + 110, E.y + 80], [E.x + 56, E.y + 56], raceAround(E, E.r, 50)];
  const pts = [raceAround(E, E.r, -40)].concat(parking, out, lunar, home);
  return { pts, idx: { launch: 0, orbit: 1, tli: 7, dock: 9, loi: 8 + out.length, tei: 8 + out.length + lunar.length - 1, splash: pts.length - 1 } };
});
function raceArc(pts) {
  // Arc length along the same Catmull-Rom spline the motion path uses, sampled per segment.
  const segs = catmull(pts);
  const cum = [0];
  let total = 0;
  segs.forEach((s, i) => {
    const p0 = pts[i];
    let prev = p0;
    for (let k = 1; k <= 16; k++) {
      const t = k / 16, u = 1 - t;
      const x = u * u * u * p0[0] + 3 * u * u * t * s[0][0] + 3 * u * t * t * s[1][0] + t * t * t * s[2][0];
      const y = u * u * u * p0[1] + 3 * u * u * t * s[0][1] + 3 * u * t * t * s[1][1] + t * t * t * s[2][1];
      total += Math.hypot(x - prev[0], y - prev[1]);
      prev = [x, y];
    }
    cum.push(total);
  });
  return cum.map((c) => c / total);
}
const raceVoyage = memo(function () { const t0 = cue("apollo-profile", 0) + 500; return { t0, dur: cue("apollo-profile", 4) + 300 - t0 }; });
// Each step of the mission sounds like what happens there; keyed by step number.
const RACE_STEP_SFX = { 1: "launch-far", 2: "blip", 3: "burn", 4: "dock-clunk", 5: "burn", 6: "contact-thud", 7: "burn", 8: "burn", 9: "splash" };
const raceProfile = memo(function () {
  const route = raceRoute();
  const frac = raceArc(route.pts);
  const v = raceVoyage();
  const tAt = (i) => Math.round(v.t0 + v.dur * frac[i]);
  const id = "apollo-profile";
  const site = raceMoonXY(0.674, 23.473, { x: RACE_M.x - RACE_M.r, y: RACE_M.y - RACE_M.r, size: 2 * RACE_M.r });
  const pos = {
    1: route.pts[route.idx.launch], 2: route.pts[route.idx.orbit], 3: route.pts[route.idx.tli], 4: route.pts[route.idx.dock],
    5: route.pts[route.idx.loi], 6: [site.x, site.y], 7: raceAround(RACE_M, 60, -120), 8: route.pts[route.idx.tei], 9: route.pts[route.idx.splash],
  };
  const times = {
    1: tAt(route.idx.launch), 2: tAt(route.idx.orbit), 3: tAt(route.idx.tli), 4: tAt(route.idx.dock), 5: tAt(route.idx.loi),
    6: cue(id, 3) + 200, 7: cue(id, 3) + 2400, 8: tAt(route.idx.tei), 9: tAt(route.idx.splash),
  };
  const off = { 1: [12, -22], 2: [-30, 14], 3: [-4, -24], 4: [0, 16], 5: [14, 12], 6: [-22, -18], 7: [-24, -22], 8: [20, -30], 9: [-4, 12] };
  const box = bbox(route.pts, 6);
  return {
    box, d: svgD(route.pts, 0, 0), start: { x: route.pts[0][0], y: route.pts[0][1] },
    marker: seq(enter(v.t0 - 200, "zoom", 260), along(v.t0, v.dur, route.pts, { options: { smoothStart: 0, smoothEnd: 0 } })),
    steps: data("raceSteps").map((s) => Object.assign({}, s, {
      x: r1(pos[s.n][0] + off[s.n][0] - 8), y: r1(pos[s.n][1] + off[s.n][1] - 8),
      seq: enter(times[s.n], "zoom", 300, sfx(RACE_STEP_SFX[s.n])), keySeq: enter(times[s.n] + 100, "fade", 360),
    })),
  };
});

// ---------------------------------------------------------------------------------------------
// Landing-site positions on the full-Moon photo. The photo shows the Moon with libration, so
// the projection uses the sub-observer point (5.5° N, 2° E) and 17° tilt fitted to eight craters.
// ---------------------------------------------------------------------------------------------
function raceMoonXY(lat, lon, box) {
  const R = box.size / 2, cx = box.x + R, cy = box.y + R;
  const d = Math.PI / 180, la = lat * d, lo = lon * d, la0 = 5.5 * d, lo0 = 2 * d, rot = 17 * d;
  const x = Math.cos(la) * Math.sin(lo - lo0);
  const y = Math.cos(la0) * Math.sin(la) - Math.sin(la0) * Math.cos(la) * Math.cos(lo - lo0);
  return { x: r1(cx + R * (x * Math.cos(rot) - y * Math.sin(rot))), y: r1(cy - R * (x * Math.sin(rot) + y * Math.cos(rot))) };
}

// ---------------------------------------------------------------------------------------------
// I.7 Eagle's approach: a motion path that ends where the lander sits on the slide, so the static
// layout (and any thumbnail) shows Eagle landed while playback shows it arriving.
// ---------------------------------------------------------------------------------------------
function raceArriveD(points) {
  const o = points[points.length - 1];
  const t = (q) => px(q[0] - o[0]) + " " + px(q[1] - o[1]);
  return "M " + t(points[0]) + catmull(points).map((s) => " C " + s.map(t).join(" ")).join("");
}
const raceEagle = memo(function () {
  const id = "eagle";
  const t0 = cue(id, 0) + 200, land = cue(id, 3);
  // Leave room for the scene title on the left as Eagle moves into view.
  const pts = [[440, -100], [435, 10], [414, 112], [390, 182], [368, 228], [356, 254]];
  return {
    seq: seq(enter(t0, "fade", 500, sfx("engine-hiss")), [fx("motion-path-custom", t0, land - t0, { path: raceArriveD(pts), options: { smoothStart: 0, smoothEnd: 70 } })]),
    dust: seq(enter(land - 150, "zoom", 500, sfx("contact-thud")), leave(land + 1600, "fade", 1200)),
  };
});
// The read-outs stay quiet except the first program alarm and the low-fuel call.
const RACE_DESCENT_SFX = [null, "master-alarm", null, "blip"];
const raceDescent = memo(function () {
  return data("raceDescent").map((r, i) => Object.assign({}, r, { seq: enter(when("eagle", r, 0), "float-in", 420, sfx(RACE_DESCENT_SFX[i])) }));
});

// ---------------------------------------------------------------------------------------------
// I.9 Twelve moonwalkers: mission rows with time outside and rock returned drawn to scale.
// ---------------------------------------------------------------------------------------------
const RACE_MOON_BOX = { x: 40, y: 146, size: 290 };
const raceWalkers = memo(function () {
  const id = "twelve";
  const rows = data("raceWalkers");
  let n = 0;
  return rows.map((r, i) => {
    // Landed missions arrive in order; the Apollo 13 row slots in when its caption plays.
    const t = r.abort ? cue(id, 2) + 300 : cue(id, 0) + 1200 + n * 650;
    const site = r.abort ? null : raceMoonXY(r.lat, r.lon, RACE_MOON_BOX);
    if (!r.abort) n += 1;
    return Object.assign({}, r, {
      i, y: 92 + i * 50, label: r.m.replace("APOLLO ", ""),
      evaW: r.abort ? 0 : r1(Math.max(3, (r.eva / 22.07) * 78)), kgW: r.abort ? 0 : r1(Math.max(3, (r.kg / 110.5) * 70)),
      dot: site ? { x: r1(site.x - 8 + (r.dx || 0)), y: r1(site.y - 8) } : null,
      seq: enter(t, "fly", 560, { direction: "right" }), barSeq: enter(t + 450, "wipe", 700, { direction: "left" }),
      valSeq: enter(t + 900, "fade", 300), dotSeq: enter(t + 200, "zoom", 320, sfx("blip")),
    });
  });
});

// The first three human flights side by side: duration bars share one scale.
const raceFirstFlights = memo(function () {
  const t0 = cue("vostok", 3) + 500;
  return data("raceFirstFlights").map((f, i) => Object.assign({}, f, {
    w: r1(Math.max(3, (f.min / 295) * 190)),
    seq: enter(t0 + i * 650, "fade", 360), barSeq: enter(t0 + i * 650 + 150, "wipe", 600, { direction: "left" }),
  }));
});
