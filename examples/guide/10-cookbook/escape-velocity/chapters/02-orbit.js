// 02-orbit scene helpers and artwork (build-time only)
// Chapter II · Living in Orbit. Every top-level name starts with `orb` so it cannot collide with
// the shared film helpers or other chapters. Artwork is drawn in metres and scaled by CSS.
// Helpers that templates call more than once are wrapped in film.js memo(). Loops iterate plain
// numbers and fetch each item by key with the index accessors near the end of this file.

const ORB_INK = { mod: "#ffffff", arr: "#3b1204", rad: "#ffd9c7", visit: "#ffb393", glass: "#bfe3ff" };

function orbComma(n) { return Number(n).toLocaleString("en-US"); }
function orbRect(x, y, w, h, fill, rx) {
  return '<rect x="' + r1(x) + '" y="' + r1(y) + '" width="' + r1(w) + '" height="' + r1(h) + '"' + (rx ? ' rx="' + rx + '"' : "") + ' fill="' + fill + '"/>';
}
function orbPath(d, fill) { return '<path d="' + d + '" fill="' + fill + '"/>'; }

// ---------------------------------------------------------------------------------------------
// ISS in one 109 x 73 m frame (solar wingspan x array length). Truss along the middle, the
// pressurised stack across it: Harmony forward, Destiny under the truss, Zvezda aft.
// ---------------------------------------------------------------------------------------------
const orbIssParts = memo(function (tint) {
  const c = (k) => tint || ORB_INK[k];
  const wing = (x) => [orbRect(x, 0, 11.6, 34, c("arr")), orbRect(x, 39, 11.6, 34, c("arr")), orbRect(x + 5.5, 0, 0.6, 73, c("mod"))].join("");
  return {
    zarya: orbRect(52.4, 46.25, 4.2, 12.6, c("mod"), 0.8),
    unity: orbRect(52.2, 40.75, 4.6, 5.5, c("mod"), 0.8),
    zvezda: orbRect(39.65, 65.6, 29.7, 2.6, c("arr")) + orbRect(52.4, 58.85, 4.2, 13.1, c("mod"), 0.8),
    destiny: orbRect(52.35, 32.25, 4.3, 8.5, c("mod"), 0.8),
    truss: [orbRect(30.5, 38, 3.4, 22, c("rad")), orbRect(75.1, 38, 3.4, 22, c("rad")), orbRect(7.5, 35, 94, 3, c("mod")),
      '<path d="M 62 36.5 L 67 28 L 74 33" stroke="' + c("mod") + '" stroke-width="0.9" fill="none"/>'].join(""),
    harmony: orbRect(53.2, 23.4, 2.6, 1.6, c("mod")) + orbRect(52.3, 25, 4.4, 7.2, c("mod"), 0.8),
    columbus: orbRect(56.7, 26.4, 6.9, 4.5, c("mod"), 0.8),
    kibo: orbRect(35.3, 25.9, 5.6, 5, c("rad")) + orbRect(41.1, 26.4, 11.2, 4.4, c("mod"), 0.8),
    arrays: [0, 13, 84.4, 97.4].map(wing).join(""),
    tranquility: orbRect(45.6, 41.25, 6.7, 4.5, c("mod"), 0.8) + '<circle cx="43.9" cy="43.5" r="1.6" fill="' + (tint || ORB_INK.glass) + '"/>',
  };
});
const ORB_ISS_ORDER = ["arrays", "truss", "zvezda", "zarya", "unity", "destiny", "harmony", "columbus", "kibo", "tranquility"];
const orbIss = memo(function (tint) {
  const p = orbIssParts(tint);
  return { vb: "0 0 109 73", svg: ORB_ISS_ORDER.map((k) => p[k]).join("") };
});
function orbIssPiece(part) { return orbIssParts()[part]; }

// Side-on station silhouettes in metres; one scale for all (II.1).
const orbStationArt = memo(function (kind) {
  const m = ORB_INK.mod, a = ORB_INK.arr, v = ORB_INK.visit;
  const art = {
    salyut: { w: 16, h: 10, parts: [orbRect(1.2, 0, 1.4, 10, a), orbRect(13.6, 0, 1.4, 10, a), orbRect(0, 4, 3, 2, m, 0.4),
      orbRect(3, 3.55, 4.8, 2.9, m, 0.4), orbRect(7.8, 2.9, 4.8, 4.2, m, 0.6), orbRect(12.6, 3.9, 3.2, 2.2, m, 0.4)] },
    skylab: { w: 26, h: 18, parts: [orbRect(2.5, 11.6, 9.5, 6, a),
      '<polygon points="15.4,0.6 16.8,0 25,16.4 23.6,17" fill="' + a + '"/>', '<polygon points="23.6,0 25,0.6 16.8,17 15.4,16.4" fill="' + a + '"/>',
      orbRect(0, 5, 14.7, 6.6, m, 1), orbRect(14.7, 6.8, 10.4, 3, m, 0.5), orbRect(18.2, 6.3, 4.4, 4, m, 0.6)] },
    mir: { w: 31, h: 28, parts: [orbRect(21, 2, 2.4, 24, a), orbRect(27, 5, 2, 18, a),
      orbRect(0.4, 3.5, 6.2, 2.2, a), orbRect(10.8, 3.5, 6, 2.2, a), orbRect(0.4, 22.3, 6.2, 2.2, a), orbRect(10.8, 22.3, 6, 2.2, a),
      orbRect(0, 12.65, 6.4, 2.7, v, 0.6), orbRect(6.4, 12, 24.6, 4, m, 0.8), orbRect(6.6, 0, 4.2, 12.2, m, 0.8), orbRect(6.6, 15.8, 4.2, 12.2, m, 0.8)] },
    tiangong: { w: 39, h: 56, parts: [orbRect(0.8, 0, 4, 25.4, a), orbRect(0.8, 30.6, 4, 25.4, a), orbRect(34.2, 0, 4, 25.4, a), orbRect(34.2, 30.6, 4, 25.4, a),
      orbRect(18.05, 17.4, 2.5, 8.5, v, 0.6), orbRect(17.6, 46.7, 3.4, 9.3, v, 0.6),
      orbRect(0, 25.9, 17.9, 4.2, m, 0.8), orbRect(17.9, 26.6, 2.8, 2.8, m), orbRect(20.7, 25.9, 17.9, 4.2, m, 0.8), orbRect(17.2, 30.1, 4.2, 16.6, m, 0.8)] },
  };
  if (kind === "iss") return { w: 109, h: 73, svg: orbIss().svg };
  return { w: art[kind].w, h: art[kind].h, svg: art[kind].parts.join("") };
});

// II.1 lineup: every station at 2.6 pt per metre, centred on one horizon line.
const ORB_SCALE = { ptPerM: 2.6, mid: 384 };
const orbStations = memo(function () {
  const id = "orb-scale", k = ORB_SCALE.ptPerM;
  return data("orbStations").map((s) => {
    const art = orbStationArt(s.kind);
    const w = art.w * k, h = art.h * k, t = when(id, s, 0);
    const x = s.cx - w / 2, y = ORB_SCALE.mid - h / 2;
    return Object.assign({}, s, {
      x: r1(x), y: r1(y), w: r1(w), h: r1(h), vb: "0 0 " + art.w + " " + art.h,
      lx: r1(s.cx - 54), ly: r1(y - 48),
      seq: enter(t, s.kind === "iss" ? "fade-zoom" : "rise-up", s.kind === "iss" ? 900 : 700, sfx(s.kind === "iss" ? "whoosh" : "whoosh-soft")),
      labelSeq: enter(t + 350, "fade", 420),
    });
  });
});
const orbSmallStations = memo(function () { return orbStations().filter((s) => s.kind !== "iss"); });
const orbIssStation = memo(function () { return orbStations().filter((s) => s.kind === "iss")[0]; });
// American football field with end zones (109.7 x 48.8 m) behind the ISS, same scale.
const orbField = memo(function () {
  const k = ORB_SCALE.ptPerM, w = 109.7, h = 48.8, yd = 9.144;
  const lines = [];
  for (let i = 0; i <= 10; i++) lines.push(r1(yd + i * yd - 0.15));
  return {
    x: r1(770 - (w * k) / 2), y: r1(ORB_SCALE.mid - (h * k) / 2), w: r1(w * k), h: r1(h * k), vb: "0 0 " + w + " " + h,
    svg: [orbRect(0, 0, w, h, "#d9470f"), orbRect(0, 0, yd, h, "#c63f0c"), orbRect(w - yd, 0, yd, h, "#c63f0c"),
      orbPath(lines.map((x) => "M" + x + " 0h0.3v" + h + "h-0.3z").join(""), "#f9a27f")].join(""),
  };
});

// ---------------------------------------------------------------------------------------------
// II.2 assembly: each hotspot carries its module; the piece docks just before its marker pops.
// ---------------------------------------------------------------------------------------------
const orbBuild = memo(function () {
  const id = "orb-build", out = cue(id, 5);
  return hots(id).map((h) => {
    const ms = when(id, h, 0);
    return Object.assign({}, h, {
      ms,
      pieceSeq: seq(enter(ms - 760, "fly", 760, { direction: h.from }),
        ["zarya", "unity", "zvezda"].includes(h.part) ? loop("emphasis-pulse", cue(id, 2) + 500, 600, 2) : [],
        leave(out, "fade", 700)),
      dotSeq: seq(h.seq, leave(out - 400, "fade", 300)),
    });
  });
});
const orbYears = memo(function () {
  const id = "orb-build", out = cue(id, 5), ys = [];
  orbBuild().forEach((h) => { if (!ys.length || ys[ys.length - 1].yr !== h.yr) ys.push({ yr: h.yr, t: h.ms - 760 }); });
  ys.push({ yr: "2011", t: cue(id, 4) + 2600 });
  return ys.map((y, i) => Object.assign(y, {
    seq: seq(enter(y.t, "fade", 240), leave(i < ys.length - 1 ? ys[i + 1].t : out, "fade", 200)),
  }));
});

// ---------------------------------------------------------------------------------------------
// II.3 the 24-hour dial. Frame: 380 pt square at (60, 80); centre (250, 270) on the slide.
// Angles run clockwise from 00:00 at the top.
// ---------------------------------------------------------------------------------------------
const ORB_DIAL = { x: 60, y: 80, size: 380, cx: 250, cy: 270 };
const ORB_DAY_INK = { sleep: "#3b1204", personal: "#ff9d76", call: "#ffffff", work: "#ffd9c7", exercise: "#ffd23f", meal: "#8a2a0a" };
function orbDeg(hours) { return (hours / 24) * 360; }
function orbArc(ri, ro, d0, d1) {
  const c = ORB_DIAL.size / 2, rad = (d) => ((d - 90) * Math.PI) / 180;
  const p = (r, d) => r1(c + r * Math.cos(rad(d))) + " " + r1(c + r * Math.sin(rad(d)));
  const large = d1 - d0 > 180 ? 1 : 0;
  return ["M", p(ro, d0), "A", ro, ro, 0, large, 1, p(ro, d1), "L", p(ri, d1), "A", ri, ri, 0, large, 0, p(ri, d0), "Z"].join(" ");
}
function orbAt(r, hours) {
  const a = ((orbDeg(hours) - 90) * Math.PI) / 180;
  return { x: r1(ORB_DIAL.cx + r * Math.cos(a)), y: r1(ORB_DIAL.cy + r * Math.sin(a)) };
}
// Outer ring: orbital day and night from 06:00 (period 92.9 min, about 62% of it sunlit).
const orbDayNight = memo(function () {
  const P = 92.9, lit = 57.6, end = 1800;
  const day = [], night = [], rises = [];
  for (let k = 0; k < 16; k++) {
    const s = 360 + k * P;
    rises.push(s / 60);
    const d0 = (s / 1440) * 360, d1 = (Math.min(s + lit, end) / 1440) * 360, d2 = (Math.min(s + P, end) / 1440) * 360;
    day.push(orbArc(170, 186, d0, d1));
    if (d2 > d1) night.push(orbArc(170, 186, d1, d2));
  }
  return { svg: orbPath(day.join(" "), "#ffffff") + orbPath(night.join(" "), "#3b1204"), rises };
});
// The day/night ring sweeps in like a clock hand; each sunrise marker pops as the sweep passes it.
const ORB_RING = { at: 1500, dur: 2600 };
const orbRingSeq = memo(function () { return enter(ORB_RING.at, "wheel", ORB_RING.dur, { option: "1-spoke", options: { smoothStart: 0, smoothEnd: 0 } }); });
const orbSunrises = memo(function () {
  return orbDayNight().rises.map((h, i) => {
    const p = orbAt(178, h), frac = (orbDeg(h) % 360) / 360;
    return { css: "left: " + r1(p.x - 3) + "pt; top: " + r1(p.y - 3) + "pt", seq: enter(ORB_RING.at + frac * ORB_RING.dur, "zoom", 240, sfx("ting-" + (1 + (i % 3)))) };
  });
});
const orbDialFace = memo(function () {
  const major = [], minor = [];
  for (let h = 0; h < 24; h++) {
    const a = ((orbDeg(h) - 90) * Math.PI) / 180, r0 = h % 6 === 0 ? 152 : 157, r2 = 164;
    (h % 6 === 0 ? major : minor).push("M" + r1(190 + r0 * Math.cos(a)) + " " + r1(190 + r0 * Math.sin(a)) + "L" + r1(190 + r2 * Math.cos(a)) + " " + r1(190 + r2 * Math.sin(a)));
  }
  return ['<circle cx="190" cy="190" r="70" fill="none" stroke="#ffffff" stroke-opacity="0.55" stroke-width="1"/>',
    '<path d="' + major.join("") + '" stroke="#ffffff" stroke-width="1.6" fill="none"/>',
    '<path d="' + minor.join("") + '" stroke="#ffffff" stroke-width="0.8" fill="none"/>'].join("");
});
// The hand sweeps the full day at a constant speed, starting at midnight.
const orbSweep = memo(function () {
  const id = "orb-day", t0 = cue(id, 1) - 1800;
  return { t0, dur: sceneMs(id) - t0 - 700 };
});
function orbAtTime(hours) { const s = orbSweep(); return s.t0 + (hours / 24) * s.dur; }
// The crew schedule ring is revealed by a one-spoke wheel that runs exactly with the hand.
const orbSchedule = memo(function () {
  const sw = orbSweep();
  return {
    svg: data("orbSchedule").map((s) => orbPath(orbArc(110, 150, orbDeg(s.from), orbDeg(s.to)), ORB_DAY_INK[s.kind])).join(""),
    seq: enter(sw.t0, "wheel", sw.dur, { option: "1-spoke", options: { smoothStart: 0, smoothEnd: 0 } }),
  };
});
const orbDayHots = memo(function () {
  return beat("orb-day").hots.map((h, i) => {
    const p = orbAt(130, h.hr), t = orbAtTime(h.from) + 250;
    return Object.assign({ n: i + 1 }, h, { x: r1(p.x - 8), y: r1(p.y - 8), seq: enter(t, "zoom", 360), keySeq: enter(t + 120, "fade", 360) });
  });
});
const orbHourLabels = memo(function () {
  return [0, 6, 12, 18].map((h) => { const p = orbAt(213, h); return { text: String(h).padStart(2, "0") + ":00", x: r1(p.x - 20), y: r1(p.y - 6) }; });
});
const orbHand = memo(function () {
  const s = orbSweep(), r = 195;
  const pts = ellipsePts(ORB_DIAL.cx, ORB_DIAL.cy, r, r, -90, 48, 1);
  return { x: r1(ORB_DIAL.cx - 6), y: r1(ORB_DIAL.cy - r - 6),
    seq: seq(enter(s.t0 - 300, "zoom", 300), along(s.t0, s.dur, pts, { options: { smoothStart: 0, smoothEnd: 0 } })) };
});
// The ISS (Morph-carried from II.2) laps the small Earth 16 times while the hand sweeps one day.
const orbMiniOrbit = memo(function () {
  const pts = ellipsePts(ORB_DIAL.cx, ORB_DIAL.cy, 70, 70, -90, 32, 1);
  return loop("motion-path-custom", 1500, 1650, 16, { path: motionD(pts), options: { smoothStart: 0, smoothEnd: 0 } });
});
const orbRunnerSeq = memo(function () {
  const t = orbAtTime(9.75);
  return seq(enter(t, "float-in", 600), loop("motion-path-custom", t + 600, 650, 8, { path: "M 0 0 L 0 -6", options: { autoReverse: true } }));
});

// ---------------------------------------------------------------------------------------------
// II.4 the shuttle's 135 flights as one dot per mission, stacked by year and coloured by job.
// ---------------------------------------------------------------------------------------------
const ORB_FLEET = { x0: 340, pitch: 18.6, base: 400, step: 12.5, per: 850 };
const ORB_FLIGHT_INK = { other: "#ffb08f", hub: "#7cc4ff", mir: "#ffd23f", iss: "#ffffff", lost: "#3b1204" };
const ORB_FLIGHT_ORDER = ["other", "hub", "mir", "iss", "lost"];
const orbFleetT0 = memo(function () { return cue("orb-shuttle", 0) + 1100; });
// Mission types for one year, bottom to top.
function orbKinds(f) {
  const count = { hub: f.hub || 0, mir: f.mir || 0, iss: f.iss || 0, lost: f.lost || 0 };
  count.other = f.n - count.hub - count.mir - count.iss - count.lost;
  return ORB_FLIGHT_ORDER.reduce((all, k) => all.concat(Array(count[k]).fill(k)), []);
}
const orbYearsFlown = memo(function () {
  const F = ORB_FLEET, t0 = orbFleetT0();
  return data("orbFlights").map((f, i) => {
    const h = f.n * F.step, cx = F.x0 + i * F.pitch;
    return {
      y: f.y, n: f.n, cx: r1(cx), top: r1(F.base - h), vb: "0 0 12 " + r1(h), t: t0 + i * F.per,
      css: "left: " + r1(cx - 6) + "pt; top: " + r1(F.base - h) + "pt; width: 12pt; height: " + r1(h) + "pt",
      seq: enter(t0 + i * F.per, "wipe", 420, { direction: "up" }),
    };
  });
});
// One path per mission type keeps each year column to a handful of SVG elements.
const orbColSvg = memo(function (year) {
  const f = data("orbFlights").filter((x) => x.y === year)[0];
  const kinds = orbKinds(f), h = kinds.length * ORB_FLEET.step, paths = {};
  kinds.forEach((k, j) => {
    const cy = r1(h - ORB_FLEET.step / 2 - j * ORB_FLEET.step);
    (paths[k] = paths[k] || []).push("M0.5 " + cy + "a5.5 5.5 0 1 0 11 0a5.5 5.5 0 1 0 -11 0z");
  });
  return Object.keys(paths).map((k) => orbPath(paths[k].join(""), ORB_FLIGHT_INK[k])).join("");
});
const orbFlownCols = memo(function () { return orbYearsFlown().filter((c) => c.n > 0); });
const orbYearTicks = memo(function () { return orbYearsFlown().filter((c) => (c.y - 1981) % 5 === 0); });
const orbFleetHots = memo(function () {
  const cols = {};
  orbYearsFlown().forEach((c) => { cols[c.y] = c; });
  return beat("orb-shuttle").hots.map((h, i) => {
    const c = cols[h.yr], t = c.t + 380;
    return Object.assign({ n: i + 1 }, h, { x: r1(c.cx - 8), y: r1(c.top - 21), seq: enter(t, "zoom", 360, sfx(h.sfx)), keySeq: enter(t + 120, "fade", 360) });
  });
});
const orbCursor = memo(function () {
  const F = ORB_FLEET, t0 = orbFleetT0(), run = 30 * F.per;
  return { x: r1(F.x0 - 22), endX: r1(F.x0 + 30 * F.pitch - 22), y: 266, run, t0,
    seq: seq(enter(t0 - 400, "fade", 300), glide(t0, run, 30 * F.pitch, 0, { options: { smoothStart: 0, smoothEnd: 0 } }), leave(t0 + run + 60, "fade", 240)),
    landSeq: enter(t0 + run, "fade", 240, sfx("sonic-boom")) };
});
// The orbiter drawn nose-right (mirror of the shared side view) so it can fly forward in time.
const ORB_SHUTTLE = {
  vb: "0 0 200 80",
  svg: '<path d="M196 50 C190 40 170 34 150 34 L50 34 L24 8 L10 8 L16 36 L4 44 L4 56 L50 58 L80 72 L140 72 L150 58 L180 58 C190 58 196 56 196 50 Z" fill="#ffffff"/>' +
    '<path d="M186 44 C180 40 168 38 160 38 L164 46 L184 48 Z" fill="#3b1204"/><path d="M80 72 L140 72 L150 58 L90 58 Z" fill="#ffd9c7"/>',
};
const orbLadder = memo(function () {
  const id = "orb-shuttle";
  return data("orbOrbiters").map((o, i) => Object.assign({}, o, { w: r1(o.n * 2.8), seq: enter(cue(id, 1) + 900 + i * 260, "wipe", 520, { direction: "left" }), tSeq: enter(cue(id, 1) + 700 + i * 260, "fade", 320) }));
});

// ---------------------------------------------------------------------------------------------
// II.5 cost per kilogram to low Earth orbit, and what one million dollars lifts.
// ---------------------------------------------------------------------------------------------
const ORB_COST = { x: 176, L: 372, top: 150, row: 46, max: 65400 };
const orbCosts = memo(function () {
  const id = "orb-price", C = ORB_COST;
  return data("orbCost").map((c, i) => {
    const w = Math.max(4, (c.usd / C.max) * C.L), t = when(id, c, 0), grow = Math.round(Math.max(420, w * 4.2));
    return Object.assign({}, c, {
      y: C.top + i * C.row, w: r1(w), vx: r1(C.x + w + 10), usdText: "$" + orbComma(c.usd), dark: c.usd > 60000 ? "dark" : "",
      labSeq: enter(t - 250, "fade", 300), barSeq: enter(t, "wipe", grow, { direction: "left" }), valSeq: enter(t + grow - 100, "float-in", 420),
    });
  });
});
// One square = 5 kg, 18 squares to a row.
const ORB_LIFT = { per: 18, s: 7.5 };
function orbLiftKg(usd) { return Math.round(1e6 / usd); }
const orbLiftSvg = memo(function (i) {
  const c = data("orbCost")[i], n = Math.max(1, Math.round(orbLiftKg(c.usd) / 5)), L = ORB_LIFT, d = [];
  for (let j = 0; j < n; j++) d.push("M" + r1((j % L.per) * L.s) + " " + r1(Math.floor(j / L.per) * L.s) + "h6v6h-6z");
  return orbPath(d.join(""), i === 1 ? "#3b1204" : "#ffffff");
});
const orbLifts = memo(function () {
  const id = "orb-price", L = ORB_LIFT, t0 = cue(id, 3) + 1600;
  return data("orbCost").map((c, i) => {
    const kg = orbLiftKg(c.usd), rows = Math.ceil(Math.max(1, Math.round(kg / 5)) / L.per), w = L.per * L.s, h = r1(rows * L.s);
    return { i, name: c.name, kg: orbComma(kg) + " kg", w, h, vb: "0 0 " + w + " " + h,
      x: 48 + i * 146, seq: enter(t0 + i * 450, "wipe", 600, sfx("whoosh-soft", { direction: "down" })), tSeq: enter(t0 + i * 450 - 150, "fade", 300) };
  });
});

// Index accessors: loops iterate plain numbers and read their item here.
function orbB(i) { return orbBuild()[i]; }
function orbY(i) { return orbYears()[i]; }
function orbL(i) { return orbLadder()[i]; }
function orbF(i) { return orbFleetHots()[i]; }
function orbF4(i) { return orbFleetHots()[i + 4]; }
function orbC(i) { return orbFlownCols()[i]; }
function orbT(i) { return orbYearTicks()[i]; }
function orbSS(i) { return orbSmallStations()[i]; }
function orbS(i) { return orbStations()[i]; }
function orbR(i) { return orbSunrises()[i]; }
function orbD(i) { return orbDayHots()[i]; }
function orbK(i) { return orbCosts()[i]; }
function orbLi(i) { return orbLifts()[i]; }
