// circuit.js: quantum circuit diagrams as native, editable PowerPoint shapes and connectors.
//
// Shared by the quantum cookbook recipes. Each recipe keeps a byte-identical copy next to its
// deck, because script paths may not contain "..". Edit examples/guide/10-cookbook/quantum-circuit/
// and copy the file out; scripts/check-examples.sh fails when the copies differ.
//
// Load it with the component markup in circuit.html:
//
//   <script src="circuit.js"></script>
//   <link rel="component" href="circuit.html" />
//   <q-circuit spec="{{ BELL }}" x="40" y="96" width="420" height="120" prefix="bell" highlight="1" />
//
// A description is JSON: wire labels from top to bottom, then one array of simultaneous gates per
// column. README.md documents every field. qcircuit.draw() turns a description and a box into
// lists of positioned primitives with stable names, and circuit.html places them. Nothing here
// draws a picture: every gate is a shape, a group of shapes or a connector.

const qcircuit = (() => {
  const ALIASES = {
    CX: "CNOT", CCX: "CNOT", MCX: "CNOT", TOFFOLI: "CNOT",
    CCZ: "CZ", MCZ: "CZ", MEASURE: "M", BARRIER: "BARRIER",
  };
  const r2 = (v) => Math.round(v * 100) / 100;
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  // Layout places shapes on whole points, so every centre and size is snapped here: centres to
  // whole points and sizes to even ones. A connector then meets the centre of the shape it joins.
  const int = Math.round;
  const even = (v) => 2 * Math.round(v / 2);

  function fail(what) {
    throw new Error("circuit.js: " + what);
  }

  // A gate as { kind, qubits, ... } with every qubit index checked.
  function normalise(g, j, n) {
    if (!g || typeof g !== "object") fail(`step ${j}: a gate must be an object`);
    const name = String(g.gate ?? "");
    const canon = ALIASES[name.toUpperCase()] || name.toUpperCase();
    const index = (q, field) => {
      if (!Number.isInteger(q) || q < 0 || q >= n) fail(`step ${j}: ${name} ${field} ${q} is not a qubit 0..${n - 1}`);
      return q;
    };
    const list = (v, field) => (Array.isArray(v) ? v : [v]).map((q) => index(q, field));
    const controlsOf = () => {
      const cs = g.controls != null ? list(g.controls, "controls") : g.control != null ? list(g.control, "control") : [];
      if (!cs.length) fail(`step ${j}: ${name} needs "control" or "controls"`);
      return cs;
    };
    const sorted = (qs) => [...new Set(qs)].sort((a, b) => a - b);
    if (canon === "CNOT") {
      const controls = controlsOf();
      const target = index(g.target, "target");
      if (controls.includes(target)) fail(`step ${j}: ${name} target ${target} is also a control`);
      return { kind: "cnot", tag: "cx", controls, target, qubits: sorted([...controls, target]) };
    }
    if (canon === "CZ") {
      const qs = g.on != null ? list(g.on, "on") : [...controlsOf(), index(g.target, "target")];
      if (sorted(qs).length < 2) fail(`step ${j}: ${name} needs at least two qubits`);
      return { kind: "cz", tag: "cz", qubits: sorted(qs) };
    }
    if (canon === "M") {
      return { kind: "measure", tag: "m", qubits: sorted(list(g.on, "on")) };
    }
    if (canon === "BARRIER") {
      const qs = g.on != null ? list(g.on, "on") : Array.from({ length: n }, (_, q) => q);
      return { kind: "barrier", tag: "barrier", qubits: sorted(qs) };
    }
    if (!name) fail(`step ${j}: a gate needs a "gate" name`);
    if (g.on == null) fail(`step ${j}: ${name} needs "on"`);
    const qs = sorted(list(g.on, "on"));
    return { kind: "box", tag: name.toLowerCase().replace(/[^a-z0-9]+/g, ""), qubits: qs, block: Array.isArray(g.on) && qs.length > 1, label: String(g.label ?? name) };
  }

  function parseSpec(spec) {
    const d = typeof spec === "string" ? JSON.parse(spec) : spec;
    if (!d || !Array.isArray(d.qubits) || !d.qubits.length) fail('a description needs a "qubits" array of wire labels');
    if (!Array.isArray(d.steps)) fail('a description needs a "steps" array of columns');
    return d;
  }

  // Columns to tint: a number, an array, "1,2,3", "" or "none".
  function parseHighlight(h) {
    if (h == null || h === "" || h === "none") return [];
    if (typeof h === "number") return [h];
    if (Array.isArray(h)) return h.map(Number);
    return String(h).split(",").map((s) => s.trim()).filter(Boolean).map(Number);
  }

  // Consecutive highlighted columns share one tint, so Morph slides a single tint along.
  function runs(cols, m) {
    const sorted = [...new Set(cols)].filter((c) => Number.isInteger(c) && c >= 0 && c < m).sort((a, b) => a - b);
    const out = [];
    for (const c of sorted) {
      const last = out[out.length - 1];
      if (last && c === last[1] + 1) last[1] = c;
      else out.push([c, c]);
    }
    return out;
  }

  // Give a group its own frame, the bounds of its pieces, so PowerPoint selects, moves and morphs
  // it by its real outline. Everything in an absolute group is placed relative to the group: shapes,
  // connector ends and polyline points.
  function frame(part) {
    const xs = [], ys = [];
    part.shapes.forEach((s) => { xs.push(s.x, s.x + s.w); ys.push(s.y, s.y + s.h); });
    part.segs.forEach((c) => { xs.push(c.x1, c.x2); ys.push(c.y1, c.y2); });
    part.paths.forEach((c) => c.points.forEach(([x, y]) => { xs.push(x); ys.push(y); }));
    const fx = Math.floor(Math.min(...xs)) - 1, fy = Math.floor(Math.min(...ys)) - 2;
    part.x = fx; part.y = fy;
    part.w = Math.ceil(Math.max(...xs)) + 1 - fx; part.h = Math.ceil(Math.max(...ys)) + 2 - fy;
    part.shapes.forEach((s) => { s.x = r2(s.x - fx); s.y = r2(s.y - fy); });
    part.segs.forEach((c) => { c.x1 = r2(c.x1 - fx); c.y1 = r2(c.y1 - fy); c.x2 = r2(c.x2 - fx); c.y2 = r2(c.y2 - fy); });
    part.paths.forEach((c) => { c.points = c.points.map(([x, y]) => `${r2(x - fx)},${r2(y - fy)}`).join(" "); });
    return part;
  }

  function labelParts(text) {
    const m = /^([^\d_]+)_?(\d+)$/.exec(String(text));
    return m ? { base: m[1], sub: m[2] } : { base: String(text), sub: "" };
  }

  // The plain-language description used as the circuit's alternative text.
  function describe(spec) {
    const d = parseSpec(spec);
    const n = d.qubits.length;
    const q = (i) => d.qubits[i];
    const and = (xs) => (xs.length < 2 ? xs.join("") : xs.slice(0, -1).join(", ") + " and " + xs[xs.length - 1]);
    const controlled = (k, p) => (k === 1 ? `controlled-${p}` : k === 2 ? `controlled-controlled-${p}` : `${k}-controlled ${p}`);
    const steps = d.steps.map((col, j) => {
      // Single-qubit boxes with the same label in one column are read together: "H on q0, q1 and q2".
      const same = new Map(), parts = [];
      col.forEach((g) => {
        const x = normalise(g, j, n);
        if (x.kind === "box" && !x.block) {
          if (!same.has(x.label)) parts.push(same.set(x.label, []).get(x.label));
          same.get(x.label).push(q(x.qubits[0]));
          same.get(x.label).label = x.label;
          return;
        }
        if (x.kind === "cnot") parts.push(`${x.controls.length === 1 ? "CNOT" : controlled(x.controls.length, "X")} from ${and(x.controls.map(q))} to ${q(x.target)}`);
        else if (x.kind === "cz") parts.push(`${x.qubits.length === 2 ? "CZ" : controlled(x.qubits.length - 1, "Z")} on ${and(x.qubits.map(q))}`);
        else if (x.kind === "measure") parts.push(`measure ${and(x.qubits.map(q))}`);
        else if (x.kind === "barrier") parts.push(`barrier on ${and(x.qubits.map(q))}`);
        else parts.push(`${x.label} on ${and(x.qubits.map(q))}`);
      });
      return `${j + 1}: ${parts.map((t) => (Array.isArray(t) ? `${t.label} on ${and(t)}` : t)).join("; ")}`;
    });
    return `Quantum circuit on ${n} qubit${n > 1 ? "s" : ""}, ${and(d.qubits)}, top to bottom. Steps ${steps.join(". ")}.`;
  }

  function layout(p) {
    const d = parseSpec(p.spec);
    const n = d.qubits.length, m = d.steps.length;
    const prefix = String(p.prefix ?? "qc");
    const X = Number(p.x ?? 0), Y = Number(p.y ?? 0), W = Number(p.width ?? 480), H = Number(p.height ?? 40 * n);
    const ink = String(p.ink ?? "text"), paper = String(p.fill ?? "background");
    const tint = String(p.tint ?? "surface"), muted = String(p.muted ?? "muted");
    const columns = d.steps.map((col, j) => {
      if (!Array.isArray(col)) fail(`step ${j} must be an array of gates`);
      const used = new Set();
      return col.map((g) => {
        const x = normalise(g, j, n);
        // A gate occupies every wire its drawing crosses: a measurement only its own wires.
        const lo = x.qubits[0], hi = x.qubits[x.qubits.length - 1];
        const occupied = x.kind === "measure" ? x.qubits : Array.from({ length: hi - lo + 1 }, (_, i) => lo + i);
        for (const q of occupied) {
          if (used.has(q)) fail(`step ${j}: two gates overlap on ${d.qubits[q]}`);
          used.add(q);
        }
        return { ...x, src: g };
      });
    });

    // Vertical space: an optional band above the wires for group labels.
    const groups = Array.isArray(d.groups) ? d.groups : [];
    const band = groups.length ? clamp(H * 0.16, 18, 26) : 0;
    const top = Y + band, rowH = (H - band) / n;
    const wy = (q) => int(top + rowH * (q + 0.5));

    // Horizontal space: labels, a short lead-in, then equal columns.
    const longest = Math.max(...d.qubits.map((s) => labelParts(s).base.length + labelParts(s).sub.length * 0.7));
    const labelSize = r2(clamp(rowH * 0.36, 8, 14));
    const labelW = Number(p.label_width ?? p.labelWidth ?? Math.ceil(longest * labelSize * 0.62 + 6));
    const x0 = X + labelW + 4, x1 = X + W;
    const lead = clamp((x1 - x0) * 0.025, 4, 12);
    const colW = (x1 - x0 - 2 * lead) / Math.max(1, m);
    const cx = (j) => int(x0 + lead + colW * (j + 0.5));
    const g = even(Number(p.gate ?? clamp(Math.min(colW * 0.74, rowH * 0.66), 12, 34)));
    const lw = r2(clamp(g / 26, 0.75, 1.25));
    const textSize = r2(clamp(g * 0.48, 7, 16));
    const dot = even(Math.max(6, g * 0.27));
    const plus = int(g * 0.36);

    const tints = runs(parseHighlight(p.highlight ?? d.highlight), m).map(([a, b], k) => ({
      name: `${prefix}-hl${k}`,
      x: int(cx(a) - colW / 2 + 1.5), y: int(top + 1), w: int(colW * (b - a + 1) - 3), h: int(rowH * n - 2),
      fill: tint,
    }));

    // Where each wire turns classical: after a final measurement.
    const lastUse = Array(n).fill(null);
    columns.forEach((col, j) => col.forEach((x) => {
      if (x.kind !== "barrier") x.qubits.forEach((q) => { lastUse[q] = { j, x }; });
    }));
    const meterW = even(g * 1.15);
    const wires = { name: `${prefix}-wires`, shapes: [], segs: [], paths: [], lw, ink };
    const wireLines = wires.segs;
    d.qubits.forEach((_, q) => {
      const y = r2(wy(q)), last = lastUse[q];
      if (last && last.x.kind === "measure") {
        const from = r2(cx(last.j) + meterW / 2);
        wireLines.push({ id: `${prefix}-w${q}`, x1: r2(x0), y1: y, x2: r2(cx(last.j)), y2: y });
        if (from < x1) {
          wireLines.push({ id: `${prefix}-w${q}c0`, x1: from, y1: r2(y - 1.3), x2: r2(x1), y2: r2(y - 1.3) });
          wireLines.push({ id: `${prefix}-w${q}c1`, x1: from, y1: r2(y + 1.3), x2: r2(x1), y2: r2(y + 1.3) });
        }
      } else {
        wireLines.push({ id: `${prefix}-w${q}`, x1: r2(x0), y1: y, x2: r2(x1), y2: y });
      }
    });

    const labels = d.qubits.map((s, q) => ({
      name: `${prefix}-label${q}`, ...labelParts(s),
      x: int(X), y: int(wy(q) - rowH / 2), w: int(labelW), h: int(rowH), size: labelSize,
    }));

    const boxes = [], parts = [];
    columns.forEach((col, j) => col.forEach((x) => {
      const c = cx(j);
      const name = String(x.src.id ?? `${prefix}-s${j}-${x.tag}${x.qubits.join("")}`);
      const color = String(x.src.color ?? ink);
      if (x.kind === "box") {
        const chars = x.label.length;
        const w = even(clamp(Math.max(g, chars * textSize * 0.62 + 8), g, colW * 0.94));
        const add = (qs, nm) => {
          const yTop = wy(qs[0]) - g / 2, yBot = wy(qs[qs.length - 1]) + g / 2;
          boxes.push({ name: nm, x: c - w / 2, y: yTop, w, h: yBot - yTop, text: x.label, size: textSize,
            fill: String(x.src.fill ?? paper), ink: color, lw });
        };
        if (x.block) add(x.qubits, name);
        else add([x.qubits[0]], name);
        return;
      }
      const part = { name, links: [], shapes: [], segs: [], paths: [], lw, ink: color };
      parts.push(part);
      if (x.kind === "barrier") {
        part.segs.push({ x1: r2(c), y1: r2(wy(x.qubits[0]) - rowH * 0.42), x2: r2(c), y2: r2(wy(x.qubits[x.qubits.length - 1]) + rowH * 0.42), dashed: true, color: String(x.src.color ?? muted) });
        return;
      }
      if (x.kind === "measure") {
        x.qubits.forEach((q) => {
          const y = wy(q), bx = c - meterW / 2, by = y - g / 2;
          part.shapes.push({ id: `${name}-m${q}`, kind: "rect", x: r2(bx), y: r2(by), w: meterW, h: r2(g), fill: paper, line: color });
          const ax = c, ay = by + g * 0.78, rx = meterW * 0.34, ry = g * 0.46;
          const pts = [];
          for (let i = 0; i <= 8; i++) {
            const t = Math.PI * (1 - i / 8);
            pts.push([ax + rx * Math.cos(t), ay - ry * Math.sin(t)]);
          }
          part.paths.push({ points: pts, color });
          part.segs.push({ x1: r2(ax), y1: r2(ay), x2: r2(ax + rx * 0.82), y2: r2(by + g * 0.17), arrow: "end", color });
        });
        return;
      }
      // Controlled gates: a node per qubit, joined top to bottom by attached connectors.
      const nodes = x.qubits.map((q) => {
        const y = wy(q);
        if (x.kind === "cnot" && q === x.target) {
          const id = `${name}-t${q}`;
          part.shapes.push({ id, kind: "ellipse", x: r2(c - plus), y: r2(y - plus), w: r2(2 * plus), h: r2(2 * plus), fill: "none", line: color });
          part.segs.push({ x1: r2(c - plus), y1: r2(y), x2: r2(c + plus), y2: r2(y), color });
          part.segs.push({ x1: r2(c), y1: r2(y - plus), x2: r2(c), y2: r2(y + plus), color });
          return id;
        }
        const id = `${name}-d${q}`;
        part.shapes.push({ id, kind: "ellipse", x: r2(c - dot / 2), y: r2(y - dot / 2), w: dot, h: dot, fill: color, line: "none" });
        return id;
      });
      for (let i = 0; i + 1 < nodes.length; i++) part.links.push({ from: nodes[i], to: nodes[i + 1], color });
    }));

    const braces = groups.map((gr, k) => {
      const a = clamp(Number(gr.from), 0, m - 1), b = clamp(Number(gr.to ?? gr.from), a, m - 1);
      const left = int(cx(a) - colW / 2 + 3), right = int(cx(b) + colW / 2 - 3);
      return {
        name: `${prefix}-group${k}`, label: String(gr.label ?? ""),
        x: r2(left), y: r2(top - 7), w: r2(right - left), h: 6,
        ty: r2(Y), th: r2(Math.max(12, band - 8)), size: r2(clamp(band * 0.48, 8, 11)),
        tx: r2(left - 20), tw: r2(right - left + 40), ink: String(gr.color ?? muted),
      };
    });

    return {
      tints, braces, labels, boxes, parts: parts.map(frame), wires: frame(wires),
      alt: String(p.alt ?? describe(d)),
      geometry: { x: X, y: Y, width: W, height: H, x0, x1, colW, rowH, gate: g, column: cx, wire: wy },
    };
  }

  const cache = new Map();
  // The component calls draw(props) many times; each distinct set of props is laid out once.
  function draw(p) {
    const key = JSON.stringify(p);
    if (!cache.has(key)) cache.set(key, layout(p));
    return cache.get(key);
  }

  // gate() is the normalised reading of one gate, so a simulator can interpret a description
  // exactly as the drawing does: { kind: "box" | "cnot" | "cz" | "measure" | "barrier", qubits, ... }.
  return { draw, layout, describe, parse: parseSpec, gate: normalise };
})();
