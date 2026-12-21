// Chapter III · Seeing Further: geometry for the distance ladder, Hubble, the Deep Field, the
// Voyager map, the Pale Blue Dot and Webb's mirror. Build-time only; every name starts with "fur".
// Helpers the template calls more than once are wrapped in film.js memo(), so each computes once.

// Scene-bounded starfield twinkles. The shared <star-field> twinkles can run for about 24 s,
// which holds shorter scenes past their narration; these stop before the scene ends.
const furTwinkles = memo(function (seed, n, id) {
  const r = rng(seed);
  const end = sceneMs(id) - 300;
  const out = [];
  for (let i = 0; i < n; i++) {
    const size = r1(3 + r() * 3), at = 200 + r() * 1800, dur = 900 + r() * 900;
    out.push({ x: r1(20 + r() * 920), y: r1(60 + r() * 420), size, seq: loop("emphasis-transparency", at, dur, Math.max(1, Math.min(6, Math.floor((end - at) / (2 * dur)))), { options: { amount: 85, autoReverse: true } }) });
  }
  return out;
});

// ---------------------------------------------------------------------------------------------
// III.1 Distance ladder: log10(km) on a horizontal axis, revealed by a light front.
// ---------------------------------------------------------------------------------------------
const FUR_AXIS = { x0: 70, x1: 900, y: 292, lo: 2, hi: 11 };
// Label tops for the four tiers: two above the axis, two below.
const FUR_TIER = { up1: 198, up2: 136, down1: 316, down2: 370 };

function furLogX(km) {
  return r1(FUR_AXIS.x0 + (Math.log10(km) - FUR_AXIS.lo) * (FUR_AXIS.x1 - FUR_AXIS.x0) / (FUR_AXIS.hi - FUR_AXIS.lo));
}
// The light front leaves Earth at t0 and reaches Voyager 1 at t1; each rung lights up as it passes.
const furFront = memo(function () {
  const id = "fur-ladder";
  const rungs = data("furRungs");
  const t0 = cue(id, 0) + 600, t1 = cue(id, 3) + 900;
  const xEnd = furLogX(rungs[rungs.length - 1].km);
  return { t0, t1, dur: t1 - t0, x0: FUR_AXIS.x0, xEnd, dx: r1(xEnd - FUR_AXIS.x0), y: FUR_AXIS.y };
});
function furFrontAt(x) {
  const f = furFront();
  return Math.round(f.t0 + (x - f.x0) / (f.xEnd - f.x0) * f.dur);
}
function furSatArt() {
  return { vb: "0 0 40 20", svg: '<rect x="0" y="6" width="14" height="8" fill="#bfdbfe"/><rect x="26" y="6" width="14" height="8" fill="#bfdbfe"/><rect x="15" y="4" width="10" height="12" fill="#ffffff"/>' };
}
const furIcon = memo(function (kind) {
  if (kind === "iss") return A.station("iss", "#ffffff");
  if (kind === "sat") return furSatArt();
  if (kind === "hex") return A.hex("#f2c14e");
  if (kind === "mars") return A.planet("fur-mars", "#fdba74", "#dc5a2a", "#7c2d12", false);
  return A[kind];
});
const furRungs = memo(function () {
  return data("furRungs").map((r) => {
    const x = furLogX(r.km);
    const t = furFrontAt(x);
    const up = r.side === "up";
    const top = FUR_TIER[r.side + r.tier];
    const right = r.align === "right";
    const stemTop = up ? top + 44 : FUR_AXIS.y + 5;
    const stemBottom = up ? FUR_AXIS.y - 5 : top - 3;
    return Object.assign({}, r, {
      x, t, right,
      dot: { x: r1(x - 4), y: FUR_AXIS.y - 4 },
      stem: { x: r1(x - 0.6), y: stemTop, h: stemBottom - stemTop },
      text: { x: r1(right ? x - 156 : x + 36), y: top },
      icon: { x: r1(right ? x - 32 : x + 6), y: top + 2, art: furIcon(r.icon) },
      span: r.km2 ? { x: x, w: r1(furLogX(r.km2) - x) } : null,
      dotSeq: seq(enter(t, "zoom", 300, sfx("blip")), r.id === "voy" ? loop("emphasis-pulse", t + 400, 700, 6) : []),
      stemSeq: enter(t + 80, "wipe", 380, { direction: up ? "bottom" : "top" }),
      iconSeq: enter(t + 200, "fade-zoom", 420),
      textSeq: enter(t + 260, "float-in", 420),
      spanSeq: enter(t, "wipe", 1800, { direction: "left" }),
    });
  });
});
const furRung = memo(function (id) { return furRungs().find((r) => r.id === id); });
// Per-loop views: each p-for gets only the fields it prints.
const furLadder = memo(function (part) { return furRungs().map((r) => ({
  dot: { x: r.dot.x, y: r.dot.y, seq: r.dotSeq },
  stem: { x: r.stem.x, y: r.stem.y, h: r.stem.h, seq: r.stemSeq },
  icon: { x: r.icon.x, y: r.icon.y, vb: r.icon.art.vb, svg: r.icon.art.svg, seq: r.iconSeq, skip: r.id === "hst" },
  text: { x: r.text.x, y: r.text.y, cls: r.right ? "right" : "", name: r.name, dist: r.dist, light: r.light, seq: r.textSeq },
  span: r.span ? { x: r.span.x, w: r.span.w, seq: r.spanSeq } : null,
}[part])).filter((v) => v && !v.skip); });
const furTicks = memo(function () {
  const names = ["100 km", "1,000", "10,000", "100,000", "1 million", "10 million", "100 million", "1 billion", "10 billion", "100 billion"];
  return names.map((n, i) => {
    const x = furLogX(Math.pow(10, i + 2));
    return { n, x, label: r1(x - 34), seq: enter(500 + i * 90, "fade", 300) };
  });
});

// ---------------------------------------------------------------------------------------------
// III.2 Hubble: servicing missions on an evenly spaced strip under the photo.
// ---------------------------------------------------------------------------------------------
const furService = memo(function () {
  const id = "fur-hubble";
  const list = data("furService");
  const x0 = 40, step = 88;
  return list.map((s, i) => {
    const t = when(id, s, cue(id, 3) + i * 400);
    return Object.assign({}, s, { x: x0 + i * step, dotX: x0 + i * step + 1, seq: enter(t, "zoom", 320, sfx("servo")), textSeq: enter(t + 120, "float-in", 420) });
  });
});

// ---------------------------------------------------------------------------------------------
// III.3 Deep Field: the Big Dipper projected around the field, and galaxy rings on the photo.
// ---------------------------------------------------------------------------------------------
const FUR_SKY = { cx: 336, cy: 284, k: 19, ra0: 185, dec0: 56 };
function furSky(ra, dec) {
  const c = Math.cos(FUR_SKY.dec0 * Math.PI / 180);
  return [FUR_SKY.cx - (ra - FUR_SKY.ra0) * c * FUR_SKY.k, FUR_SKY.cy - (dec - FUR_SKY.dec0) * FUR_SKY.k];
}
const furDipper = memo(function () {
  const stars = data("furDipper").map((s) => {
    const p = furSky(s.ra, s.dec);
    return Object.assign({}, s, { cx: r1(p[0]), cy: r1(p[1]) });
  });
  const by = {};
  stars.forEach((s) => { by[s.n] = s; });
  const order = ["Alkaid", "Mizar", "Alioth", "Megrez", "Phecda", "Merak", "Dubhe", "Megrez"];
  const pts = order.map((n) => [by[n].cx, by[n].cy]);
  const box = bbox(pts, 6);
  const d = "M " + pts.map((p) => r1(p[0] - box.x) + " " + r1(p[1] - box.y)).join(" L ");
  const t0 = cue("fur-patch", 0) + 300;
  return {
    box, d, lineSeq: enter(t0 + 700, "wipe", 1600, { direction: "left" }),
    stars: stars.map((s, i) => Object.assign(s, {
      x: r1(s.cx - s.size / 2), y: r1(s.cy - s.size / 2), lx: r1(s.cx + (s.lx || 6)), ly: r1(s.cy + (s.ly || -16)),
      seq: enter(t0 + i * 160, "zoom", 320, sfx("ting-" + (1 + (i % 3)))), labelSeq: enter(t0 + 900 + i * 160, "fade", 360),
    })),
  };
});
const furField = memo(function () {
  const f = data("furHdf");
  const p = furSky(f.ra, f.dec);
  const moon = furSky(f.moonRa, f.moonDec);
  const mr = r1(0.52 * FUR_SKY.k / 2);
  return { cx: r1(p[0]), cy: r1(p[1]), size: 10, x: r1(p[0] - 5), y: r1(p[1] - 5), moon: { x: r1(moon[0] - mr), y: r1(moon[1] - mr), d: r1(mr * 2) } };
});
const furTickSvg = memo(function () {
  return furTicks().map((k) => '<rect x="' + r1(k.x - 0.5 - FUR_AXIS.x0 + 1) + '" y="0" width="1" height="8" fill="#c9bff7"/>').join("");
});
const furRings = memo(function () {
  const id = "fur-deep";
  const t0 = cue(id, 0) + 1500;
  return data("furGalaxies").slice(0, 36).map(([x, y, d], i) => {
    const s = Math.max(9, d + 6);
    const t = t0 + i * 90;
    return { x: r1(x - s / 2), y: r1(y - s / 2), s: r1(s), seq: seq(enter(t, "zoom", 220, sfx(i % 4 ? null : "ting-" + (1 + ((i / 4) % 3)))), leave(t + 1100, "fade", 400)) };
  });
});

// ---------------------------------------------------------------------------------------------
// III.4 Voyager: a top-down map of the outer solar system, radii scaled by sqrt(AU) so that
// Neptune still fits. Angles are heliocentric ecliptic longitudes at each encounter, rotated so
// the probes leave towards the right edge. Each leg is drawn and flown on the same points.
// ---------------------------------------------------------------------------------------------
const FUR_MAP = { cx: 650, cy: 262, k: 36, rot: 272 };
function furPolar(au, lon) {
  const r = FUR_MAP.k * Math.sqrt(au), a = (lon - FUR_MAP.rot) * Math.PI / 180;
  return [FUR_MAP.cx + r * Math.cos(a), FUR_MAP.cy - r * Math.sin(a)];
}
function furArc(a, b, n) {
  const pts = [];
  const steps = n || 10;
  for (let i = 0; i <= steps; i++) {
    const k = i / steps;
    pts.push(furPolar(a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k));
  }
  return pts;
}
function furWipe(pts) {
  const a = pts[0], b = pts[pts.length - 1];
  const dx = b[0] - a[0], dy = b[1] - a[1];
  return Math.abs(dx) >= Math.abs(dy) ? (dx > 0 ? "left" : "right") : (dy > 0 ? "top" : "bottom");
}
const furProbes = memo(function () {
  const id = "fur-voyager";
  return data("furProbes").map((p) => {
    const stops = p.stops.map((s) => Object.assign({}, s, { t: when(id, s, 0) }));
    const legs = [];
    for (let i = 1; i < stops.length; i++) {
      const a = stops[i - 1], b = stops[i];
      const pts = furArc([a.au, a.lon], [b.au, b.lon], Math.max(6, Math.round(Math.abs(b.lon - a.lon) / 12)));
      legs.push({ pts, box: bbox(pts, 3), d: svgD(pts, 0, 0), t: a.t, dur: b.t - a.t, wipe: furWipe(pts) });
    }
    const all = [].concat(...legs.map((l, i) => i ? l.pts.slice(1) : l.pts));
    const start = all[0];
    return Object.assign({}, p, {
      legs, route: { box: bbox(all, 3), d: svgD(all, 0, 0) },
      tag: { x: r1(start[0] - 4), y: r1(start[1] - 7) },
      seq: seq(enter(stops[0].t, "zoom", 300, sfx("launch-far")), ...legs.map((l) => alongFrom(start, l.t, l.dur, l.pts, { options: { smoothStart: 0, smoothEnd: 0 } }))),
    });
  });
});
// Every leg of both probes as one flat list, each carrying its probe's colour.
const furLegs = memo(function () {
  return [].concat(...furProbes().map((p) => p.legs.map((l) => Object.assign({ color: p.color }, l))));
});
const furRoutes = memo(function () { return furProbes().map((p) => ({ x: p.route.box.x, y: p.route.box.y, w: p.route.box.w, h: p.route.box.h, vb: p.route.box.vb, d: p.route.d, color: p.color })); });
const furLegViews = memo(function () { return furLegs().map((l) => ({ x: l.box.x, y: l.box.y, w: l.box.w, h: l.box.h, vb: l.box.vb, d: l.d, color: l.color, seq: enter(l.t, "wipe", l.dur, { direction: l.wipe }) })); });
const furTags = memo(function () { return furProbes().map((p) => ({ x: p.tag.x, y: p.tag.y, seq: p.seq, color: p.color, name: p.name, legend: p.legend })); });
const furPlanetIcons = memo(function () { return furPlanets().map((p) => ({ x: p.x, y: p.y, w: p.w, h: p.h, vb: p.art.vb, svg: p.art.svg, name: p.name, seq: p.seq })); });
const furPlanetLabels = memo(function () { return furPlanets().map((p) => ({ x: p.lx, y: p.ly, name: p.name, seq: p.labelSeq })); });
// Orbit rings as raw SVG markup (p-for does not run inside <svg> content).
const furOrbitSvg = memo(function () {
  return data("furPlanets").filter((p) => p.au).map((p) =>
    '<circle cx="' + FUR_MAP.cx + '" cy="' + FUR_MAP.cy + '" r="' + r1(FUR_MAP.k * Math.sqrt(p.au)) + '" stroke="#c9bff7" stroke-opacity="0.35" stroke-width="1" fill="none"/>').join("");
});
const furPlanets = memo(function () {
  const id = "fur-voyager";
  return data("furPlanets").filter((p) => p.lon !== undefined).map((p) => {
    const c = furPolar(p.au, p.lon);
    const w = p.ringed ? p.size * 2 : p.size;
    const t = when(id, p, 0);
    return Object.assign({}, p, {
      art: A.planet("fur-" + p.id, p.c[0], p.c[1], p.c[2], !!p.ringed),
      x: r1(c[0] - w / 2), y: r1(c[1] - p.size / 2), w, h: p.size,
      lx: r1(c[0] + p.lx), ly: r1(c[1] + p.ly),
      seq: seq(enter(300 + p.order * 160, "fade-zoom", 500), loop("emphasis-pulse", t, 600, 1, sfx("chirp"))),
      labelSeq: enter(t, "fade", 360),
    });
  });
});
const furEarthOnMap = memo(function () {
  const c = furPolar(1, data("furEarthLon"));
  return { x: r1(c[0] - 5), y: r1(c[1] - 5) };
});

// ---------------------------------------------------------------------------------------------
// III.5 Pale Blue Dot: the 60-frame family portrait as a 10 x 6 contact sheet.
// ---------------------------------------------------------------------------------------------
const furFrames = memo(function () {
  // Six rows of ten tiles; each row is one picture wiped in, so the sheet fills frame by frame.
  const t0 = cue("fur-turn", 1) + 300;
  const cells = [];
  for (let i = 0; i < 10; i++) cells.push('<rect x="' + (i * 29 + 0.5) + '" y="0.5" width="24" height="15" fill="#23264a" stroke="#5b6199" stroke-width="0.75"/>');
  const tiles = cells.join("");
  const out = [];
  for (let r = 0; r < 6; r++) out.push({ y: 304 + r * 21, svg: tiles, seq: enter(t0 + r * 450, "wipe", 450, sfx("shutter", { direction: "left" })) });
  return out;
});

// ---------------------------------------------------------------------------------------------
// III.6 Webb: 18 segments in two full rings around an empty centre. The three outermost
// cells on each side form the wings that folded for launch.
// ---------------------------------------------------------------------------------------------
const FUR_MIRROR = { cx: 200, cy: 196, s: 28 };
const furMirror = memo(function () {
  const { cx, cy, s } = FUR_MIRROR;
  const w = Math.sqrt(3) * s;
  const cells = [];
  for (let q = -2; q <= 2; q++) for (let r = -2; r <= 2; r++) {
    const d = Math.max(Math.abs(q), Math.abs(r), Math.abs(-q - r));
    if (d < 1) continue;
    const x = cx + w * (q + r / 2), y = cy + 1.5 * s * r;
    cells.push({ q, r, d, cx: x, cy: y, wing: x < cx - 1.4 * w ? "left" : x > cx + 1.4 * w ? "right" : "" });
  }
  return { w, cells };
});
function furHexPoints(cx, cy, s) {
  const pts = [];
  for (let i = 0; i < 6; i++) {
    const a = (60 * i - 90) * Math.PI / 180;
    pts.push(r1(cx + s * 0.96 * Math.cos(a)) + "," + r1(cy + s * 0.96 * Math.sin(a)));
  }
  return pts.join(" ");
}
const furSegments = memo(function () {
  const id = "fur-webb";
  const t0 = cue(id, 0) + 1400;
  const m = furMirror();
  return m.cells.filter((c) => !c.wing)
    .sort((a, b) => a.d - b.d || Math.atan2(a.cy - FUR_MIRROR.cy, a.cx - FUR_MIRROR.cx) - Math.atan2(b.cy - FUR_MIRROR.cy, b.cx - FUR_MIRROR.cx))
    .map((c, i) => ({ x: r1(c.cx - m.w / 2), y: r1(c.cy - FUR_MIRROR.s), w: r1(m.w), h: FUR_MIRROR.s * 2, seq: enter(t0 + i * 120, "zoom", 360, sfx("latch-click")) }));
});
// Each wing is one picture so its three segments unfold together from the hinge.
const furWings = memo(function () {
  const id = "fur-webb";
  const m = furMirror();
  const t = cue(id, 2) + 1800;
  return ["left", "right"].map((side, i) => {
    const cells = m.cells.filter((c) => c.wing === side);
    const xs = cells.map((c) => c.cx), ys = cells.map((c) => c.cy);
    const x = Math.floor(Math.min(...xs) - m.w / 2), y = Math.floor(Math.min(...ys) - FUR_MIRROR.s);
    const w = Math.ceil(Math.max(...xs) + m.w / 2) - x, h = Math.ceil(Math.max(...ys) + FUR_MIRROR.s) - y;
    const polys = cells.map((c) => '<polygon points="' + furHexPoints(c.cx - x, c.cy - y, FUR_MIRROR.s) + '" fill="#f2c14e"/>' +
      '<polygon points="' + furHexPoints(c.cx - x, c.cy - y - FUR_MIRROR.s * 0.45, FUR_MIRROR.s * 0.42) + '" fill="#fff3c4" fill-opacity="0.35"/>').join("");
    return { side, x, y, w, h, vb: "0 0 " + w + " " + h, svg: polys, seq: enter(t + i * 500, "stretch", 900, sfx("latch-clank", { direction: side === "left" ? "right" : "left" })) };
  });
});
const furSegmentArt = memo(function () {
  const s = FUR_MIRROR.s, w = Math.sqrt(3) * s;
  return { vb: "0 0 " + r1(w) + " " + 2 * s, svg: '<polygon points="' + furHexPoints(w / 2, s, s) + '" fill="#f2c14e"/><polygon points="' + furHexPoints(w / 2, s * 0.55, s * 0.42) + '" fill="#fff3c4" fill-opacity="0.35"/>' };
});
// Hubble's 2.4 m mirror drawn to the same scale as Webb's 6.5 m (flat to flat across the wings).
const furHubbleDisc = memo(function () {
  const m = furMirror();
  const d = r1(5 * m.w * 2.4 / 6.5);
  return { x: r1(FUR_MIRROR.cx - d / 2), y: r1(FUR_MIRROR.cy - d / 2), d };
});
const furAreaBars = memo(function () {
  const id = "fur-webb";
  const t = cue(id, 2) + 3400;
  const max = 100;
  return data("furAreas").map((a, i) => ({ ...a, w: r1(Math.max(4, max * a.m2 / 25.4)), seq: enter(t + i * 400, "wipe", 700, { direction: "left" }), textSeq: enter(t + i * 400 + 300, "fade", 360) }));
});
