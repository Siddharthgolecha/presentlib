// presentlib.motion: build-time helpers that write `animate-sequence` steps.
//
// Every step runs With Previous at an absolute delay from the start of the slide, so a slide's
// automatic effects form one block that PowerPoint and the browser player time the same way,
// and `end()` can say how long the slide needs. Times are milliseconds; geometry is slide points.
globalThis.__presentlib_motion = (() => {
  const PX_PER_PT = 4 / 3;
  const EXITS = { "float-in": "float-out" };
  const round1 = (n) => Math.round(n * 10) / 10;
  const px = (pt) => round1(Number(pt) * PX_PER_PT);
  const time = (value, what) => {
    const n = Math.round(Number(value));
    if (!Number.isFinite(n) || n < 0) {
      throw new RangeError(what + " must be a non-negative number of milliseconds");
    }
    return n;
  };
  const points = (list, what) => {
    if (!Array.isArray(list) || list.length < 2) {
      throw new TypeError(what + " needs at least two [x, y] points");
    }
    return list.map((p) => [Number(p[0]), Number(p[1])]);
  };

  // Cache a pure function by its arguments. Template expressions call the same helper many
  // times per slide, and deck scripts run under a time budget.
  function memo(fn) {
    const cache = new Map();
    return function () {
      const key = JSON.stringify(Array.prototype.slice.call(arguments));
      if (!cache.has(key)) cache.set(key, fn.apply(this, arguments));
      return cache.get(key);
    };
  }

  // One step: `effect` is a full preset name such as "entrance-fade" or "emphasis-pulse".
  function fx(effect, atMs, durationMs, extra) {
    if (typeof effect !== "string" || effect === "") {
      throw new TypeError("fx() needs an effect name such as \"entrance-fade\"");
    }
    return Object.assign(
      { effect, trigger: "with-previous", delayMs: time(atMs, "at"), durationMs: time(durationMs, "duration") },
      extra || {},
    );
  }

  const enter = (atMs, kind = "fade", durationMs = 500, extra) => [fx("entrance-" + kind, atMs, durationMs, extra)];
  const leave = (atMs, kind = "fade", durationMs = 500, extra) =>
    [fx("exit-" + (EXITS[kind] || kind), atMs, durationMs, extra)];
  const emphasis = (kind, atMs, durationMs = 500, extra) => [fx("emphasis-" + kind, atMs, durationMs, extra)];

  // Enter at `inMs` and start leaving at `outMs`, with the same effect both ways.
  function life(inMs, outMs, kind = "fade", durationMs = 500, extra) {
    if (time(outMs, "out") < time(inMs, "in") + time(durationMs, "duration")) {
      throw new RangeError("life(): the exit at " + outMs + "ms starts before the entrance ends");
    }
    return enter(inMs, kind, durationMs, extra).concat(leave(outMs, kind, durationMs, extra));
  }

  // Repeat an effect `times` times, or until "slide-end" or "next-click".
  function loop(effect, atMs, durationMs, times, extra) {
    const iterations = typeof times === "string" ? times : Number(times);
    if (typeof iterations === "number" && !(iterations > 0)) {
      throw new RangeError("loop() needs a positive repeat count, \"slide-end\" or \"next-click\"");
    }
    return [fx(effect, atMs, durationMs, Object.assign({ iterations }, extra || {}))];
  }

  // Slow push-in on a photograph: grow to `amount` percent over the whole duration.
  const kenburns = (atMs, durationMs, amount = 108, extra) =>
    [fx("emphasis-grow-shrink", atMs, durationMs, Object.assign({ options: { amount } }, extra || {}))];

  // Catmull-Rom spline through the points, as cubic Bezier segments [c1, c2, end].
  function smooth(list, closed = false) {
    const p = points(list, "smooth()");
    const n = p.length;
    const get = (i) => (closed ? p[(i + n) % n] : p[Math.max(0, Math.min(n - 1, i))]);
    const segments = [];
    for (let i = 0; i < (closed ? n : n - 1); i++) {
      const p0 = get(i - 1), p1 = get(i), p2 = get(i + 1), p3 = get(i + 2);
      segments.push([
        [p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6],
        [p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6],
        [p2[0], p2[1]],
      ]);
    }
    return segments;
  }

  function pathData(list, closed, curve, map) {
    const p = points(list, "a path");
    const head = "M " + map(p[0]);
    const body = curve
      ? smooth(p, closed).map((s) => " C " + s.map(map).join(" ")).join("")
      : p.slice(1).map((q) => " L " + map(q)).join("");
    return head + body + (closed ? " Z" : "");
  }

  // Path data for an <svg> whose viewBox origin is `origin` in slide points (1 unit = 1 pt).
  function svgPath(list, { origin = [0, 0], closed = false, curve = true } = {}) {
    return pathData(list, closed, curve, (q) => round1(q[0] - origin[0]) + " " + round1(q[1] - origin[1]));
  }

  // A motion path through slide points, relative to the first point and in slide pixels, so
  // an object centred on the first point travels exactly along the drawn line.
  function motionPath(list, { closed = false, curve = true } = {}) {
    const o = points(list, "motionPath()")[0];
    return pathData(list, closed, curve, (q) => px(q[0] - o[0]) + " " + px(q[1] - o[1])).replace(/ Z$/, "");
  }

  const glide = (atMs, durationMs, dxPt, dyPt, extra) =>
    [fx("motion-path-custom", atMs, durationMs, Object.assign({ path: "M 0 0 L " + px(dxPt) + " " + px(dyPt) }, extra || {}))];
  const along = (atMs, durationMs, list, extra) =>
    [fx("motion-path-custom", atMs, durationMs, Object.assign({ path: motionPath(list) }, extra || {}))];

  // Points on an ellipse, starting at `startDeg` (0 is 3 o'clock, angles run clockwise).
  function ellipse(cx, cy, rx, ry, { startDeg = 0, steps = 24, turns = 1 } = {}) {
    const out = [];
    for (let i = 0; i <= steps; i++) {
      const a = ((startDeg + (360 * turns * i) / steps) * Math.PI) / 180;
      out.push([cx + rx * Math.cos(a), cy + ry * Math.sin(a)]);
    }
    return out;
  }

  // Flatten steps and lists of steps into one sequence. Falsy items are skipped, so
  // `seq(a, show && b)` works.
  const seq = (...parts) => parts.flat(Infinity).filter(Boolean);
  const shift = (list, ms) => seq(list).map((s) => Object.assign({}, s, { delayMs: (s.delayMs || 0) + time(ms, "shift") }));

  // When the last finite step ends. Use it for `advance-after`, which counts from the end of
  // the incoming transition and cuts off anything still running. Plain numbers count as times,
  // so `end(steps, narration.endMs)` also waits for the last caption to be read.
  function end(...parts) {
    return parts.flat(Infinity).filter((s) => s || s === 0).reduce((last, s) => {
      if (typeof s === "number") return Math.max(last, time(s, "end"));
      const count = s.iterations === undefined ? 1 : s.iterations;
      if (typeof count !== "number" || s.repeatUntil) return last;
      const reverse = s.options && s.options.autoReverse ? 2 : 1;
      return Math.max(last, Math.round((s.delayMs || 0) + (s.durationMs || 0) * count * reverse));
    }, 0);
  }

  // Reading time for narration at `wpm` words a minute, plus `padMs`, never under `minMs`.
  function readMs(text, { wpm = 200, minMs = 3000, padMs = 1100 } = {}) {
    const words = String(text).trim().split(/\s+/).filter(Boolean).length;
    return Math.max(minMs, Math.round((words * 60000) / wpm) + padMs);
  }

  // Time a list of captions back to back from `leadMs`. Each item has `start`, `end` and a
  // `seq` that fades it in and, except the last, out again before the next one.
  // `linger[i]` holds caption i longer. The result's `endMs` is when the last one finishes.
  function track(captions, { leadMs = 900, linger = [], fadeMs = 320, wpm, minMs, padMs } = {}) {
    if (!Array.isArray(captions) || captions.length === 0) throw new TypeError("track() needs a list of captions");
    let t = time(leadMs, "lead");
    const items = captions.map((text, index) => {
      const start = t;
      t += readMs(text, { wpm, minMs, padMs }) + (linger[index] || 0);
      const last = index === captions.length - 1;
      const steps = last ? enter(start, "fade", fadeMs) : seq(enter(start, "fade", fadeMs), leave(t - fadeMs, "fade", fadeMs - 60));
      return { text, index, start, end: t, seq: steps };
    });
    return { items, endMs: t, cue: (i) => items[i].start };
  }

  return Object.freeze({
    memo, fx, enter, leave, emphasis, life, loop, kenburns, glide, along, seq, shift, end,
    readMs, track, smooth, svgPath, motionPath, ellipse, px,
  });
})();
