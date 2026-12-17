// Escape Velocity: build-time helpers for the film deck.
// Everything here runs once in presentlib's QuickJS sandbox while the deck compiles.
// The exported .pptx contains only native shapes, text, pictures and PowerPoint timing.

// One data file per chapter keeps scenes independent; they merge here in screening order.
const CHAPTER_FILES = ["00-prologue", "01-race", "02-orbit", "03-further", "04-return", "05-finale"];
export const FILM = { chapters: {}, beats: [], data: {}, sources: {}, credits: [] };
CHAPTER_FILES.forEach((name) => {
  const part = loadJSON("data/" + name + ".json");
  FILM.chapters[part.chapter.key] = part.chapter.label;
  part.beats.forEach((b) => FILM.beats.push(Object.assign({ chapter: part.chapter.key }, b)));
  Object.assign(FILM.data, part.data);
  Object.assign(FILM.sources, part.sources);
  (part.credits || []).forEach((c) => FILM.credits.push(Object.assign({ chapter: part.chapter.key }, c)));
});
export const TOTAL = FILM.beats.length;

// presentlib.motion supplies the generic pieces: steps, sequences, smooth paths and memo().
// Deck scripts have a wall-clock budget, and template expressions call the same helpers many
// times per slide, so memo() caches each pure helper by its arguments.
const M = presentlib.motion;
const memo = M.memo;

const BEATS = {};
FILM.beats.forEach((b, i) => { BEATS[b.id] = Object.assign({ index: i + 1 }, b); });

function beat(id) {
  const b = BEATS[id];
  if (!b) throw new Error("no beat named " + id + " in data/*.json");
  return b;
}
function pad2(n) { return String(n).padStart(2, "0"); }
function beatNo(id) { return pad2(beat(id).index) + " / " + pad2(TOTAL); }
function data(key) {
  const v = FILM.data[key];
  if (v === undefined) throw new Error("no data." + key + " in data/*.json");
  return v;
}

// ---------------------------------------------------------------------------------------------
// Units. Slide geometry is authored in points; PowerPoint motion paths use slide CSS pixels.
// ---------------------------------------------------------------------------------------------
const PX = 4 / 3;
function px(pt) { return Math.round(pt * PX * 10) / 10; }
function r1(n) { return Math.round(n * 10) / 10; }

// ---------------------------------------------------------------------------------------------
// Timeline. Every effect runs With Previous at an absolute delay from the slide start, so a
// scene is one automatic block that PowerPoint and the browser player time identically.
// ---------------------------------------------------------------------------------------------
function fx(effect, at, durationMs, extra) { return M.fx(effect, Math.max(0, at), durationMs, extra); }
const EXIT = { "float-in": "float-out", "fly": "fly", "fade": "fade", "zoom": "zoom", "wipe": "wipe", "fade-zoom": "fade-zoom", "rise-up": "fade", "peek": "peek", "stretch": "fade", "expand": "fade", "basic-zoom": "basic-zoom", "split": "split", "appear": "appear", "glide": "glide", "ascend": "fade" };
function enter(at, kind, dur, extra) { return [fx("entrance-" + (kind || "fade"), at, dur || defaultDur(kind), extra)]; }
function leave(at, kind, dur, extra) { return [fx("exit-" + (EXIT[kind] || kind || "fade"), at, dur || 360, extra)]; }
function life(at, out, kind, extra) { return enter(at, kind, undefined, extra).concat(leave(out, kind === "fly" ? "fade" : kind)); }
function defaultDur(kind) {
  return { "float-in": 520, fly: 620, wipe: 700, zoom: 460, "fade-zoom": 520, "rise-up": 700, stretch: 520, expand: 600, appear: 1, peek: 520, "basic-zoom": 520, split: 520 }[kind] || 420;
}
function loop(effect, at, dur, times, extra) { return [fx(effect, at, dur, Object.assign({ iterations: times }, extra || {}))]; }
// Motion along points authored in slide pt, relative to the object's centre.
function glide(at, dur, dxPt, dyPt, extra) {
  return [fx("motion-path-custom", at, dur, Object.assign({ path: "M 0 0 L " + px(dxPt) + " " + px(dyPt) }, extra || {}))];
}
function along(at, dur, points, extra) {
  return [fx("motion-path-custom", at, dur, Object.assign({ path: motionD(points) }, extra || {}))];
}
// Slow push-in on a photo plate for the whole scene (amount = final size in percent).
function kenburns(id, amount, delay) { return [fx("emphasis-grow-shrink", delay || 0, sceneMs(id) - (delay || 0), { options: { amount: amount || 108 } })]; }
const seq = M.seq;
const at = M.shift;

// Captions are the narration track in the lower letterbox bar. Hold time follows reading speed.
const WPM = 200;
function readMs(text) { return Math.max(3000, Math.round(text.split(/\s+/).length * 60000 / WPM) + 1100); }
const track = memo(function (id) {
  const b = beat(id);
  let t = b.lead === undefined ? 900 : b.lead;
  return b.captions.map((text, i) => {
    const start = t;
    t += readMs(text) + ((b.linger && b.linger[i]) || 0);
    return { text, start, end: t, i };
  });
});
function cue(id, i) { return track(id)[i].start; }
const sceneMs = memo(function (id) {
  const tr = track(id);
  return tr[tr.length - 1].end + (beat(id).tail || 400);
});
const captions = memo(function (id) {
  const tr = track(id);
  return tr.map((c, i) => Object.assign({}, c, {
    seq: i === tr.length - 1 ? enter(c.start, "fade", 320) : seq(enter(c.start, "fade", 320), leave(c.end - 280, "fade", 260)),
  }));
});
// Stats for a beat's data rail, revealed one after another from `from` ms.
// An item may pin its reveal to a caption with "at": [captionIndex, offsetMs].
function when(id, item, fallback) {
  return item.at ? cue(id, item.at[0]) + (item.at[1] || 0) : fallback;
}
// The Statue of Liberty to scale: a cut-out photograph of the statue on its pedestal, standing on the
// ground line. It is 73.2 m from the pedestal's base to the torch (NPS: 46.05 m statue + 27.13 m
// pedestal); the 19.8 m foundation that makes 93 m is left out. Sizes are metres; k is pt per metre.
const LIBERTY = { src: "assets/race-liberty.png", px: [259, 760], h: 73.2 };
const liberty = memo(function (k, cx, ground) {
  const L = LIBERTY, w = r1(((L.h * L.px[0]) / L.px[1]) * k), h = r1(L.h * k);
  const photo = { src: L.src, x: r1(cx - w / 2), y: r1(ground - h), w, h };
  return { photo, cx, x: photo.x, y: photo.y, w, h };
});
const stats = memo(function (id, from, step) {
  const list = beat(id).stats || [];
  const t0 = from === undefined ? cue(id, 0) + 600 : from;
  return list.map((s, i) => Object.assign({}, s, { seq: enter(when(id, s, t0 + i * (step || 320)), "float-in", 480) }));
});
// Numbered hotspots keyed to labels.
const hots = memo(function (id, from, step) {
  const list = beat(id).hots || [];
  const t0 = from === undefined ? cue(id, 0) : from;
  return list.map((h, i) => {
    const t = when(id, h, t0 + i * (step || 520));
    return Object.assign({ n: i + 1 }, h, { seq: enter(t, "zoom", 360), keySeq: enter(t + 120, "fade", 360) });
  });
});

// ---------------------------------------------------------------------------------------------
// Seeded randomness and generated artwork
// ---------------------------------------------------------------------------------------------
function rng(seed) {
  let s = seed >>> 0;
  return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
}
const starSvg = memo(function (seed, n, w, h, bright) {
  const r = rng(seed);
  const b = bright || 0.35;
  const out = [];
  for (let i = 0; i < n; i++) {
    const big = r() < 0.08;
    out.push('<circle cx="' + r1(r() * w) + '" cy="' + r1(r() * h) + '" r="' + (big ? 1.4 + r() * 0.8 : 0.35 + r() * 0.8).toFixed(2) +
      '" fill="#ffffff" fill-opacity="' + (b + r() * (1 - b)).toFixed(2) + '"/>');
  }
  return out.join("");
});
// A few brighter stars as separate shapes so they can twinkle individually.
// Each twinkle repeats only as often as fits before `untilMs` (the scene length), so the stars
// never hold a short scene open past its narration.
const twinkles = memo(function (seed, n, box, untilMs) {
  const r = rng(seed);
  const out = [];
  for (let i = 0; i < n; i++) {
    const size = 3 + r() * 3;
    const at = 200 + r() * 1800, dur = 900 + r() * 900;
    const times = untilMs ? Math.max(1, Math.min(6, Math.floor((untilMs - 300 - at) / (2 * dur)))) : 6;
    out.push({
      x: r1(box.x + r() * box.w), y: r1(box.y + r() * box.h), size: r1(size),
      seq: loop("emphasis-transparency", at, dur, times, { options: { amount: 85, autoReverse: true } }),
    });
  }
  return out;
});
// Deep-field galaxies: spirals and ellipticals with seeded hue, size and tilt.
const galaxies = memo(function (seed, n, w, h) {
  const r = rng(seed);
  const hues = ["#fde68a", "#fca5a5", "#bfdbfe", "#fed7aa", "#e9d5ff", "#ffffff", "#fbcfe8"];
  const out = [];
  for (let i = 0; i < n; i++) {
    const s = 4 + Math.pow(r(), 3) * 46;
    out.push({
      x: r1(r() * (w - s)), y: r1(r() * (h - s * 0.6)), w: r1(s), h: r1(s * (0.35 + r() * 0.55)),
      fill: hues[Math.floor(r() * hues.length)], rot: Math.round(r() * 180 - 90), core: r() < 0.5,
      seq: enter(400 + i * 22 + r() * 400, "fade", 700),
    });
  }
  return out;
});
// Points around a circle (dial ticks, orbit markers).
const ring = memo(function (n, cx, cy, radius, startDeg) {
  const out = [];
  for (let i = 0; i < n; i++) {
    const a = ((startDeg || -90) + (360 * i) / n) * Math.PI / 180;
    out.push({ i, x: r1(cx + radius * Math.cos(a)), y: r1(cy + radius * Math.sin(a)) });
  }
  return out;
});

// ---------------------------------------------------------------------------------------------
// Paths. One list of points (slide pt) feeds both the drawn trajectory and the motion path, so
// the craft always flies exactly along the line the viewer sees.
// ---------------------------------------------------------------------------------------------
// Catmull-Rom spline through the points, as cubic Bezier segments.
const catmull = M.smooth;
// SVG path data for an <svg> whose viewBox origin sits at (ox, oy) in slide pt (1 unit = 1 pt).
function svgD(points, ox, oy, closed) { return M.svgPath(points, { origin: [ox || 0, oy || 0], closed: !!closed }); }
// PowerPoint motion path relative to the first point, in slide px.
function motionD(points, closed) { return M.motionPath(points, { closed: !!closed }); }
function ellipsePts(cx, cy, rx, ry, startDeg, n, turns) {
  return M.ellipse(cx, cy, rx, ry, { startDeg: startDeg || 0, steps: n || 24, turns: turns || 1 });
}
// Earth-Moon free-return figure eight: out over the top, around the far side, home underneath.
function freeReturnPts(ex, ey, mx, my, mr) {
  const k = (mx - ex);
  return [
    [ex + 18, ey - 30], [ex + k * 0.22, ey - 58], [ex + k * 0.5, ey - 34], [ex + k * 0.74, my + 20],
    [mx - mr * 0.2, my + mr + 14], [mx + mr + 18, my + mr * 0.2], [mx + mr * 0.2, my - mr - 16],
    [mx - mr - 10, my - 6], [ex + k * 0.5, ey + 30], [ex + k * 0.2, ey + 52], [ex + 20, ey + 30],
  ];
}
// Bounding box of a point list (slide pt) for an <svg> whose viewBox uses slide coordinates.
function bbox(points, pad) {
  const p = pad === undefined ? 4 : pad;
  const xs = points.map((q) => q[0]), ys = points.map((q) => q[1]);
  const x = Math.max(0, Math.floor(Math.min(...xs) - p)), y = Math.max(40, Math.floor(Math.min(...ys) - p));
  const w = Math.min(960, Math.ceil(Math.max(...xs) + p)) - x, h = Math.min(500, Math.ceil(Math.max(...ys) + p)) - y;
  return { x, y, w, h, vb: x + " " + y + " " + w + " " + h };
}
function point(points, i) { return { x: r1(points[i][0]), y: r1(points[i][1]) }; }

// ---------------------------------------------------------------------------------------------
// Scene geometry
// ---------------------------------------------------------------------------------------------
// Newton's cannon: Earth centred at (330, 322) with a 127 pt radius; the cannon sits at (324, 148).
const shots = memo(function () {
  const id = "cannon";
  const L = [324, 148];
  const fall = [L, [286, 143], [252, 158], [232, 196], [227, 248]];
  const orbit = ellipsePts(330, 322, 174, 174, -90, 32, -1);
  const escape = [L, [224, 152], [146, 178], [88, 216], [44, 262], [14, 318]];
  const escapeFlight = escape.concat([[-40, 400], [-90, 470]]);
  const make = (n, pts, flight, color, dash, t, dur, wipe, label, text, speed, explain, exit) => ({
    n, color, dash, t, dur, wipe, text, speed, explain, exit,
    box: bbox(pts, 4), d: svgD(pts, 0, 0), motion: flight, start: { x: L[0], y: L[1] }, label,
  });
  return [
    make(1, fall, fall, "#fca5a5", "6 5", cue(id, 1) + 300, 1400, "right", { x: 150, y: 188 }, "5 km/s", "5 km/s", "gravity curves the shot back into the ground", false),
    make(2, orbit, orbit, "#7dd3fc", "0", cue(id, 2) + 1600, 4200, "right", { x: 60, y: 314 }, "7.9 km/s", "7.9 km/s", "the ground curves away as fast as the ball falls, so it never lands", false),
    make(3, escape, escapeFlight, "#fde68a", "0", cue(id, 4) + 300, 2200, "right", { x: 86, y: 156 }, "11.2 km/s", "11.2 km/s", "gravity slows the ball but can never turn it back", true),
  ];
});
// Sputnik's orbit to scale around a 40 pt Earth: radius 6,371 km, perigee 215 km, apogee 939 km.
const scaleOrbit = memo(function () {
  const R = 40, cx = 602, cy = 306;
  const rp = R * (6371 + 215) / 6371, ra = R * (6371 + 939) / 6371;
  const a = (rp + ra) / 2, c = (ra - rp) / 2, b = Math.sqrt(a * a - c * c);
  const pts = ellipsePts(cx - c, cy, a, b, 0, 36, 1);
  return { box: bbox(pts, 3), d: svgD(pts, 0, 0, true), motion: motionD(pts, true), start: { x: r1(pts[0][0]), y: r1(pts[0][1]) } };
});
