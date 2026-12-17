// presentlib.sankey: build-time layout for Sankey flow diagrams drawn with native objects.
//
// A diagram is nodes in columns and links between them. sankey() returns a bar per node and a
// ribbon per link, ready for p-for templates: shapes for the bars and one <svg> picture per
// ribbon, framed to that ribbon. Unless `pour` is false, it also writes a timeline in which the
// flow pours from left to right. Every node appears as a faint rail, each column's ribbons grow
// out of their sources one after another, and a node fills as its first ribbon arrives.
// Geometry is slide points and times are milliseconds. Evaluated after motion.js.
globalThis.__presentlib_sankey = ((motion) => {
  const { enter } = motion;
  const r1 = (n) => Math.round(n * 10) / 10;
  const POUR = { at: 450, column: 480, stagger: 70, ms: 600, lead: 120, ease: 60, rails: 150, railStep: 60, fill: 250 };

  const fail = (message) => { throw new RangeError("sankey(): " + message); };
  const finite = (value, what) => {
    const n = Number(value);
    if (!Number.isFinite(n)) fail(what + " must be a finite number");
    return n;
  };

  // The ribbon between two vertical spans: a pair of cubic curves that leave and arrive level.
  function ribbonPath(x0, a0, a1, x1, b0, b1) {
    const m = r1((x0 + x1) / 2);
    return `M${r1(x0)} ${r1(a0)}C${m} ${r1(a0)} ${m} ${r1(b0)} ${r1(x1)} ${r1(b0)}`
      + `L${r1(x1)} ${r1(b1)}C${m} ${r1(b1)} ${m} ${r1(a1)} ${r1(x0)} ${r1(a1)}Z`;
  }

  function sankey(spec) {
    if (!spec || typeof spec !== "object" || !Array.isArray(spec.nodes) || !Array.isArray(spec.links)) {
      throw new TypeError("sankey() needs { nodes: [...], links: [...] }");
    }
    const {
      top = 0, gap = 6, nodeWidth = 10, minHeight = 1.2, color = "#8f969e", opacity = 0.35, rail = "#ece8e2",
    } = spec;
    const pour = spec.pour === false ? null : Object.assign({}, POUR, spec.pour === true ? {} : spec.pour);

    // Nodes and links, checked.
    const byId = new Map();
    spec.nodes.forEach((node, index) => {
      if (!node || typeof node.id !== "string" || node.id === "") fail("node " + index + " needs a string id");
      if (byId.has(node.id)) fail('node "' + node.id + '" is listed twice');
      byId.set(node.id, { spec: node, index, inflow: [], outflow: [] });
    });
    const links = spec.links.map((link, index) => {
      const from = byId.get(link && link.from), to = byId.get(link && link.to);
      if (!from) fail("link " + index + ' comes from unknown node "' + (link && link.from) + '"');
      if (!to) fail("link " + index + ' goes to unknown node "' + link.to + '"');
      const value = finite(link.value, "link " + index + " value");
      if (value < 0) fail("link " + index + " has a negative value");
      const out = { spec: link, index, from, to, value };
      from.outflow.push(out);
      to.inflow.push(out);
      return out;
    });

    // Columns: as given, or one past the furthest source.
    const visiting = new Set();
    const columnOf = (n) => {
      if (n.column !== undefined) return n.column;
      if (n.spec.column !== undefined) {
        n.column = finite(n.spec.column, 'node "' + n.spec.id + '" column');
        if (n.column < 0 || !Number.isInteger(n.column)) fail('node "' + n.spec.id + '" column must be a whole number from 0');
        return n.column;
      }
      if (visiting.has(n)) fail('the links into "' + n.spec.id + '" form a loop');
      visiting.add(n);
      n.column = n.inflow.reduce((c, l) => Math.max(c, columnOf(l.from) + 1), 0);
      visiting.delete(n);
      return n.column;
    };
    const nodes = [...byId.values()];
    nodes.forEach(columnOf);
    links.forEach((l) => {
      if (l.to.column <= l.from.column) fail('link "' + l.from.spec.id + '" to "' + l.to.spec.id + '" must go to a later column');
    });
    const columnCount = nodes.reduce((c, n) => Math.max(c, n.column + 1), 0);

    // Column positions: an explicit list, or spread across `x` .. `x + width`.
    let xs;
    if (Array.isArray(spec.columns)) {
      if (spec.columns.length < columnCount) fail("columns lists " + spec.columns.length + " positions for " + columnCount + " columns");
      xs = spec.columns.map((x, i) => finite(x, "columns[" + i + "]"));
    } else if (spec.x !== undefined && spec.width !== undefined) {
      const x = finite(spec.x, "x"), w = finite(spec.width, "width");
      xs = Array.from({ length: columnCount }, (_, i) => columnCount > 1 ? x + i * (w - nodeWidth) / (columnCount - 1) : x);
    } else {
      fail("needs columns: [x, ...] or x and width");
    }

    // Values: the larger of what comes in and what goes out, unless the node sets its own.
    const sum = (list) => list.reduce((s, l) => s + l.value, 0);
    nodes.forEach((n) => {
      n.value = n.spec.value !== undefined ? finite(n.spec.value, 'node "' + n.spec.id + '" value') : Math.max(sum(n.inflow), sum(n.outflow));
    });
    const columns = Array.from({ length: columnCount }, (_, c) => nodes.filter((n) => n.column === c));

    // Scale: as given, or the largest that fits the fullest column into `height`.
    let scale = spec.scale;
    if (scale === undefined) {
      if (spec.height === undefined) fail("needs scale or height");
      const height = finite(spec.height, "height");
      scale = Math.min(...columns.filter((c) => c.length).map((c) => {
        const gaps = c.slice(1).reduce((s, n) => s + (n.spec.gap ?? gap), 0);
        const total = c.reduce((s, n) => s + n.value, 0);
        return total > 0 ? (height - gaps) / total : Infinity;
      }));
      if (!Number.isFinite(scale) || scale <= 0) fail("height leaves no room for the nodes");
    }
    scale = finite(scale, "scale");

    // Positions: down each column, or level with an earlier node plus `gap`.
    const placed = new Set();
    columns.forEach((column, c) => {
      let bottom = null;
      column.forEach((n) => {
        const s = n.spec;
        let y;
        if (s.y !== undefined) {
          y = finite(s.y, 'node "' + s.id + '" y');
        } else if (s.align !== undefined) {
          const anchor = byId.get(s.align);
          if (!anchor || !placed.has(anchor)) fail('node "' + s.id + '" aligns with "' + s.align + '", which must be placed before it');
          y = anchor.y + (s.gap ?? 0);
        } else {
          y = bottom === null ? finite(top, "top") : bottom + (s.gap ?? gap);
        }
        n.x = xs[c];
        n.y = y;
        n.h = Math.max(n.value * scale, minHeight);
        bottom = y + n.h;
        placed.add(n);
      });
    });

    // Ribbons: each node's links stack from its top in the order they are listed.
    const outAt = new Map(nodes.map((n) => [n, n.y])), inAt = new Map(nodes.map((n) => [n, n.y]));
    const perColumn = [];
    const arrive = new Map();
    let done = 0;
    const ribbons = links.filter((l) => l.value > 0).map((l) => {
      const h = l.value * scale;
      const a0 = outAt.get(l.from), b0 = inAt.get(l.to);
      outAt.set(l.from, a0 + h);
      inAt.set(l.to, b0 + h);
      const x0 = l.from.x + nodeWidth, x1 = l.to.x;
      const fill = l.spec.color ?? l.from.spec.color ?? color;
      const alpha = l.spec.opacity ?? opacity;
      const d = ribbonPath(x0, a0, a0 + h, x1, b0, b0 + h);
      const y = r1(Math.min(a0, b0));
      const out = {
        from: l.from.spec.id, to: l.to.spec.id, value: l.value, color: fill, opacity: alpha,
        x: r1(x0), y, w: r1(x1 - x0), h: r1(Math.max(a0, b0) + h - y), d,
        svg: `<path d="${d}" fill="${fill}" fill-opacity="${alpha}"/>`, seq: [],
      };
      if (pour) {
        const stage = l.from.column;
        perColumn[stage] = (perColumn[stage] || 0) + 1;
        const at = pour.at + pour.column * stage + pour.stagger * (perColumn[stage] - 1);
        arrive.set(l.to, Math.min(arrive.get(l.to) ?? Infinity, at + pour.ms - pour.lead));
        done = Math.max(done, at + pour.ms);
        out.at = at;
        out.seq = enter(at, "wipe", pour.ms, Object.assign({ direction: "left" }, pour.ease ? { options: { smoothEnd: pour.ease } } : {}));
      }
      return out;
    });

    const result = nodes.map((n) => {
      const out = Object.assign({}, n.spec, {
        id: n.spec.id, column: n.column, value: n.value, color: n.spec.color ?? color, railColor: rail,
        x: r1(n.x), y: r1(n.y), w: nodeWidth, h: r1(n.h), mid: r1(n.y + n.h / 2), seq: [], railSeq: [],
      });
      if (pour) {
        const filled = arrive.get(n);
        out.at = filled ?? pour.rails;
        out.railSeq = enter(pour.rails + pour.railStep * n.column, "fade", 300);
        out.seq = filled === undefined ? enter(pour.rails, "fade", 300) : enter(filled, "wipe", pour.fill, { direction: "top" });
        done = Math.max(done, filled === undefined ? pour.rails + 300 : filled + pour.fill);
      }
      return out;
    });
    const find = new Map(result.map((n) => [n.id, n]));
    const node = (id) => {
      const n = find.get(id);
      if (!n) fail('no node "' + id + '"');
      return n;
    };
    return {
      nodes: result, ribbons, columns: xs.slice(0, columnCount).map(r1), scale, done,
      node, at: (id) => node(id).at ?? 0,
    };
  }

  return Object.freeze(sankey);
})(globalThis.__presentlib_motion);
