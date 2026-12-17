import { neutral, sceneElement, svgElement } from "./object-effects.mjs";

const SNAPSHOT_BYTES = 8 * 1024 * 1024;
const MAX_BUILD_STEPS = 4096;
const MAX_PAINT_TARGETS = 16384;
const BUILD_MARKERS = new Map([
  ["series", "series"],
  ["series-element", "series"],
  ["category", "category"],
  ["category-element", "category"],
  ["word", "word"],
  ["character", "character"],
  ["level", "diagram-level"],
  ["branch", "diagram-branch"],
  ["one-by-one", "diagram-item"],
  ["level-one-by-one", "diagram-item"],
]);
let nextClipId = 0;

export class ObjectScene {
  constructor(svg, targetBounds) {
    this.root = sceneElement(svg);
    this.root.classList.add("pl-object-scene");
    this.targets = new Map([...this.root.querySelectorAll("g[data-pl-target]")].map((node) =>
      [Number(node.getAttribute("data-pl-target")), node]));
    this.defs = this.root.querySelector("defs") ?? this.root.insertBefore(svgElement("defs"), this.root.firstChild);
    this.targetBounds = targetBounds;
    this.units = new Map();
    this.builds = new WeakMap();
    this.buildSteps = 0;
    this.paintTargets = 0;
  }

  unitsFor(effect) {
    if (this.builds.has(effect)) return this.builds.get(effect);
    const target = this.targets.get(effect.target);
    if (!target) return [];
    const units = buildParts(target, effect).map((group) => group.map((node) => {
      if (++this.buildSteps > MAX_BUILD_STEPS) {
        throw new Error("Animation exceeds the playback build limit");
      }
      if (!this.units.has(node)) {
        const paint = paintTargets(node);
        this.paintTargets += paint.fill.length + paint.text.length + 1;
        if (this.paintTargets > MAX_PAINT_TARGETS) {
          throw new Error("Animation exceeds the playback paint limit");
        }
        this.units.set(node, {
          node,
          target,
          bounds: this.targetBounds[effect.target],
          paint,
          originals: new Map(),
          clip: null,
        });
      }
      return this.units.get(node);
    }));
    this.builds.set(effect, units);
    return units;
  }

  measure() {
    for (const unit of this.units.values()) {
      if (unit.node !== unit.target) {
        unit.bounds = readBox(unit.node, this.root, unit.bounds);
      }
    }
  }

  restore(states) {
    for (const unit of this.units.values()) this.apply(unit, states.get(unit) ?? neutral());
  }

  apply(unit, state) {
    const {node} = unit;
    const {x, y, sx, sy, rotation, shear, hidden, opacity} = state;
    if (![x, y, sx, sy, rotation, shear, opacity].every(Number.isFinite)) return;
    const transformed = x || y || rotation || shear || sx !== 1 || sy !== 1;
    let parent = null;
    if (transformed || state.clip !== null) {
      try {
        parent = toSlide(this.root, node.parentElement);
      } catch {
        // Detached artwork is already expressed in slide coordinates.
      }
    }
    if (transformed) {
      const box = state.pivot ?? unit.bounds;
      const cx = box.x + box.width / 2;
      const cy = box.y + box.height / 2;
      let matrix = new DOMMatrix().translate(cx + x, cy + y).rotate(rotation);
      if (shear) matrix = matrix.skewX(shear);
      matrix = matrix.scale(Math.max(0.001, sx), Math.max(0.001, sy)).translate(-cx, -cy);
      if (parent) matrix = parent.inverse().multiply(matrix).multiply(parent);
      node.setAttribute("transform", matrixValue(matrix));
    } else {
      node.removeAttribute("transform");
    }
    if (opacity !== 1) node.setAttribute("opacity", String(Math.max(0, Math.min(1, opacity))));
    else node.removeAttribute("opacity");
    if (hidden) {
      node.setAttribute("visibility", "hidden");
      node.setAttribute("aria-hidden", "true");
    } else {
      node.removeAttribute("visibility");
      node.removeAttribute("aria-hidden");
    }
    this.applyClip(unit, state.clip, parent);
    applyPaint(unit, state.paint);
  }

  applyClip(unit, pathData, parent) {
    if (pathData === null) {
      unit.node.removeAttribute("clip-path");
      return;
    }
    if (unit.clip === null) {
      const clip = svgElement("clipPath");
      clip.id = "pl-animated-clip-" + (++nextClipId);
      const path = svgElement("path");
      clip.append(path);
      this.defs.append(clip);
      unit.clip = {id: clip.id, path};
    }
    const {id, path} = unit.clip;
    path.setAttribute("d", pathData);
    if (parent) path.setAttribute("transform", matrixValue(parent.inverse()));
    else path.removeAttribute("transform");
    unit.node.setAttribute("clip-path", "url(#" + id + ")");
  }
}

function buildParts(target, effect) {
  if (effect.authored.background === true) {
    const background = target.querySelector("[data-pl-text-background]");
    return background ? [[background]] : [];
  }
  if (effect.paragraph !== null && effect.paragraph !== undefined) {
    const parts = [...target.querySelectorAll('[data-pl-paragraph="' + effect.paragraph + '"]')];
    return parts.length ? [parts] : [[target]];
  }
  const mode = effect.authored.build;
  const marker = BUILD_MARKERS.get(mode);
  if (!marker) return [[target]];
  const attribute = "data-pl-" + marker;
  const groups = new Map();
  for (const node of target.querySelectorAll("[" + attribute + "]")) {
    const key = buildKey(node, mode, node.getAttribute(attribute));
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(node);
  }
  return groups.size
    ? [...groups].sort(([left], [right]) => left.localeCompare(right, undefined, {numeric: true}))
      .map(([, nodes]) => nodes)
    : [[target]];
}

function buildKey(node, mode, value) {
  switch (mode) {
    case "series-element": return value + ":" + (node.getAttribute("data-pl-category") ?? "0");
    case "category-element": return value + ":" + node.getAttribute("data-pl-series");
    case "level-one-by-one": return node.getAttribute("data-pl-diagram-level") + ":" + value;
    default: return value;
  }
}

function paintTargets(node) {
  const shapes = [...node.querySelectorAll("rect,circle,ellipse,line,polyline,polygon,path")];
  const text = [...node.querySelectorAll("text,tspan")];
  return {
    fill: shapes, stroke: shapes, text, fontFamily: text, fontWeight: text, fontSize: text,
    fontStyle: text, textDecoration: text, filter: [node],
  };
}

function applyPaint(unit, paint) {
  for (const [channel, targets] of Object.entries(unit.paint)) {
    const value = paint[channel];
    const property = channel === "text" ? "fill" : channel;
    const key = property.replace(/[A-Z]/g, (letter) => "-" + letter.toLowerCase());
    for (const node of targets) {
      let originals = unit.originals.get(node);
      if (value !== undefined) {
        if (!originals) {
          originals = {};
          unit.originals.set(node, originals);
        }
        if (!Object.hasOwn(originals, key)) {
          originals[key] = [node.style.getPropertyValue(key), getComputedStyle(node).getPropertyValue(key)];
        }
        const applied = paintValue(property, value, originals[key][1], paint[channel + "Mix"]);
        node.style.setProperty(key, applied);
      } else if (originals?.[key]) {
        if (originals[key][0]) node.style.setProperty(key, originals[key][0]);
        else node.style.removeProperty(key);
      }
    }
  }
}

function paintValue(property, value, previous, mix) {
  if (property === "fontSize" && typeof value === "number") return (parseFloat(previous) * value) + "px";
  if (mix < 1 && previous && previous !== "none") {
    return "color-mix(in srgb, " + previous + " " + (100 * (1 - mix)) + "%, " + value + ")";
  }
  return typeof value === "number" ? String(value) : value ?? "";
}

function matrixValue({a, b, c, d, e, f}) {
  return "matrix(" + [a, b, c, d, e, f].join(" ") + ")";
}

function toSlide(root, node) {
  const rootMatrix = root.getCTM();
  const localMatrix = node.getCTM();
  if (!rootMatrix || !localMatrix) return null;
  const {a,b,c,d,e,f} = rootMatrix.inverse().multiply(localMatrix);
  return new DOMMatrix([a,b,c,d,e,f]);
}

function transformBox(box, matrix) {
  if (!matrix) return box;
  const {x,y,width,height} = box;
  const points = [
    new DOMPoint(x,y),new DOMPoint(x+width,y),
    new DOMPoint(x,y+height),new DOMPoint(x+width,y+height),
  ].map((point) => point.matrixTransform(matrix));
  const left = Math.min(...points.map((point) => point.x));
  const top = Math.min(...points.map((point) => point.y));
  return {x:left,y:top,width:Math.max(...points.map((point) => point.x))-left,
    height:Math.max(...points.map((point) => point.y))-top};
}

function readBox(node, root, fallback) {
  try {
    return transformBox(node.getBBox(),toSlide(root,node));
  } catch {
    return fallback;
  }
}

function stripMedia(root) {
  root.querySelectorAll(".pl-object-media").forEach((node) => node.remove());
  return root;
}

function isolated(root, target) {
  const layer = root.cloneNode(false);
  for (const def of root.children) {
    if (def.localName === "defs") layer.append(def.cloneNode(true));
  }
  let content = target.cloneNode(true);
  for (let parent = target.parentElement; parent && parent !== root; parent = parent.parentElement) {
    const wrapper = parent.cloneNode(false);
    wrapper.append(content);
    content = wrapper;
  }
  layer.append(content);
  return stripMedia(layer);
}

function visible(root, node) {
  for (let current = node; current && current !== root; current = current.parentElement) {
    if (current.hasAttribute("visibility") && current.getAttribute("visibility") === "hidden") return false;
  }
  return true;
}

// Retain named Morph objects when capturing the rendered scene for a transition.
export function snapshotArtwork(root, morph, mode) {
  const serializer = new XMLSerializer();
  let size = 0;
  const svg = (node) => {
    const source = serializer.serializeToString(node);
    // JS stores UTF-16. Charge bytes for both code units and non-ASCII input.
    size += new TextEncoder().encode(source).byteLength;
    if (size > SNAPSHOT_BYTES) throw new Error("Animated transition artwork exceeds the playback byte limit");
    return source;
  };
  const scene = stripMedia(root.cloneNode(true));
  const artwork = {svg:svg(scene),background:null,foreground:null,objects:[]};
  if (mode === "foreground") {
    const base = scene.cloneNode(true);
    for (const node of [...base.children]) {
      if (node.localName !== "defs" && !node.hasAttribute("data-pl-background")) node.remove();
    }
    scene.querySelector("[data-pl-background]")?.remove();
    artwork.background = svg(base);
    artwork.foreground = svg(scene);
  } else if (mode === "morph" && morph.length) {
    for (const target of root.querySelectorAll("[data-pl-morph]")) {
      const object = morph[Number(target.getAttribute("data-pl-morph"))];
      if (!object || !visible(root,target)) continue;
      const matrix = toSlide(root,target);
      artwork.objects.push({
        id:object.id,
        bounds:transformBox(object.bounds,matrix),
        clusters:object.clusters.map((cluster) => ({...cluster,bounds:transformBox(cluster.bounds,matrix)})),
        svg:svg(isolated(root,target)),
      });
    }
    scene.querySelectorAll("[data-pl-morph]").forEach((node) => node.remove());
    artwork.background = svg(scene);
  }
  return artwork;
}
