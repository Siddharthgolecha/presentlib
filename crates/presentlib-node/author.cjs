"use strict";

// Copy only data properties. In particular JSON.stringify must never be the
// first place we discover an accessor, non-finite number or missing value.
function numeric(value) {
  if (!Number.isFinite(value) || (Number.isInteger(value) && !Number.isSafeInteger(value)))
    throw new TypeError("Expected finite number within safe precision");
  return value;
}

function copy(value, depth = 0, budget = { remaining: 500000 }) {
  if (depth > 110 || --budget.remaining < 0) throw new RangeError("Input too complex");
  if (typeof value === "number") return numeric(value);
  if (typeof value === "string") {
    if (value.length > 2097152 || /[\uD800-\uDFFF]/u.test(value)) throw new TypeError("Invalid string");
    return value;
  }
  if (typeof value === "boolean" || value === null) return value;
  if (typeof value !== "object") throw new TypeError("Expected JSON data");
  const array = Array.isArray(value);
  const proto = Object.getPrototypeOf(value);
  if (array ? proto !== Array.prototype : proto !== Object.prototype && proto !== null)
    throw new TypeError("Expected plain data");
  const out = array ? [] : {};
  for (const key of Reflect.ownKeys(value)) {
    if (array && key === "length") continue;
    const item = Object.getOwnPropertyDescriptor(value, key);
    if (typeof key !== "string" || !item.enumerable || !("value" in item) ||
        ["__proto__", "constructor", "prototype"].includes(key) || (array && key !== String(out.length)))
      throw new TypeError("Expected own data properties");
    out[key] = copy(item.value, depth + 1, budget);
  }
  if (array && out.length !== value.length) throw new TypeError("Sparse array");
  return out;
}

function descriptors(value) {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new TypeError("Expected record");
  const prototype = Object.getPrototypeOf(value);
  if (prototype !== Object.prototype && prototype !== null) throw new TypeError("Expected plain record");
  const entries = [];
  for (const key of Reflect.ownKeys(value)) {
    const item = Object.getOwnPropertyDescriptor(value, key);
    if (typeof key !== "string" || !item.enumerable || !("value" in item) ||
        ["__proto__", "constructor", "prototype"].includes(key))
      throw new TypeError("Expected own data properties");
    entries.push([key, item.value]);
  }
  return Object.fromEntries(entries);
}

function record(value) {
  return copy(descriptors(value));
}

function list(input, max = 10000) {
  if (Array.isArray(input)) {
    if (input.length > max) throw new RangeError("Collection too large");
    return copy(input);
  }
  // Explicit iterables are trusted application code, consumed exactly once.
  if (typeof input === "string") throw new TypeError("Expected collection");
  const values = [];
  for (const value of input) {
    if (values.length >= max) throw new RangeError("Collection too large");
    values.push(copy(value));
  }
  return values;
}

const length = value => typeof value === "number" ? numeric(value) + "pt" : value;
const duration = value => typeof value === "number" ? numeric(value) + "ms" : value;
const lengths = new Set(["width","height","gap","padding","left","top","radius","font-size","stroke-width","thickness","label-size","gridline-width"]);
const aliases = { size: "font-size", font: "font-family", weight: "font-weight" };
const kebab = name => name.replace(/[A-Z]/g, c => "-" + c.toLowerCase());

function attributes(options) {
  const { id, attrs = {}, animation, frame, margin, bold, italic, underline, ...fields } = record(options);
  if (frame) Object.assign(fields, record(frame));
  if (fields.left != null || fields.top != null) fields.position ??= "absolute";
  if (bold != null) fields.weight = bold ? "bold" : "normal";
  const styles = [];
  if (fields.style) styles.push(fields.style);
  if (margin != null) styles.push("margin:" + length(margin));
  if (italic != null) styles.push("font-style:" + (italic ? "italic" : "normal"));
  if (underline != null) styles.push("text-decoration:" + (underline ? "underline" : "none"));
  if (styles.length) fields.style = styles.join(";");
  if (animation) {
    fields.animate = animation.kind;
    for (const [key, value] of Object.entries(animation)) {
      if (key === "kind") continue;
      fields[key === "direction" ? "animateDir" : "animate" + key[0].toUpperCase() + key.slice(1)] =
        key === "delay" || key === "duration" ? duration(value) : value;
    }
  }
  for (const [name, value] of Object.entries(fields)) {
    const key = Object.hasOwn(aliases, name) ? aliases[name] : kebab(name);
    if (!["number", "boolean", "string"].includes(typeof value)) throw new TypeError("Invalid " + name);
    attrs[key] = String(lengths.has(key) ? length(value) : value);
  }
  return attrs;
}

function element(kind, options = {}, children = [], body) {
  const opts = record(options);
  const node = { kind, attrs: attributes(opts) };
  if (opts.id !== undefined) node.id = opts.id;
  if (children.length) node.children = copy(children);
  if (body !== undefined) {
    if (typeof body !== "string") throw new TypeError("Expected literal text");
    node.text = copy(body);
  }
  return node;
}

const leaf = kind => (body, options) => element(kind, options, [], body);
const group = kind => (options, ...children) => element(kind, options, children);
const text = leaf("p"), h1 = leaf("h1"), h2 = leaf("h2");
const card = group("card"), column = group("column"), row = group("row");
const image = (src, options = {}) => element("img", { ...record(options), src });
const shape = (shape, options = {}) => element("shape", { ...record(options), shape });
const connector = (from, to, options = {}) => element("connector", { ...record(options), from, to });
const bullets = (items, options) => element("ul", options, list(items).map(leafItem));
function leafItem(item) { return element("li", {}, [], item); }

function chart(input, options = {}, ...children) {
  const raw = descriptors(input);
  const categories = list(raw.categories);
  const series = descriptorsArray(raw.series).map(value => {
    const { values, ...rest } = descriptors(value);
    return { ...record(rest), values: list(values) };
  });
  const {legend, dataLabels, axes = [], refLines = [], dataTable, ...opts} = record(options);
  for (const axis of axes) children.push(element("axis", axis));
  for (const line of refLines) children.push(element("ref-line", line));
  if (dataTable !== undefined) children.push(element("data-table", {visible:dataTable}));
  if (typeof legend === "boolean") opts.showLegend = legend;
  else if (legend !== undefined) children.push(element("legend", {attrs: {pos: legend}}));
  if (typeof dataLabels === "boolean") opts.showValues = dataLabels;
  else if (dataLabels !== undefined) children.push(element("datalabels", record(dataLabels)));
  const node = element("chart", { kind: "column", ...opts }, children);
  if (!Array.isArray(categories) || !categories.length || categories.length > 10000 ||
      !Array.isArray(series) || !series.length || series.length > 256)
    throw new RangeError("Expected 1–10000 categories and 1–256 series");
  for (const label of categories) if (typeof label !== "string") throw new TypeError("Expected category string");
  for (const item of series) {
    if (!Array.isArray(item.values) || item.values.length !== categories.length)
      throw new RangeError("Series length differs from categories");
    item.values.forEach(numeric);
    if (typeof item.name !== "string" || !item.name.trim()) throw new TypeError("Expected series name");
    for (const trend of item.trendlines || []) {
      for (const [key, wire] of [["displayEq", "display_eq"], ["displayR2", "display_r2"]]) {
        if (!Object.hasOwn(trend, key)) continue;
        if (Object.hasOwn(trend, wire)) throw new TypeError("Duplicate " + wire);
        trend[wire] = trend[key];
        delete trend[key];
      }
    }
    for (const [key, wire] of [["showValues","show_values"],["errorBars","error_bars"]]) {
      if (Object.hasOwn(item, key)) {
        if (Object.hasOwn(item, wire)) throw new TypeError("Duplicate " + wire);
        item[wire] = item[key];
        delete item[key];
      }
    }
  }
  node.chart_data = { categories, series };
  return node;
}

function icon(name, options = {}) {
  if (typeof name !== "string" || !name.trim()) throw new TypeError("Expected icon name");
  const { size, ...rest } = record(options);
  const dimensions = size === undefined ? {} : {width: size, height: size};
  return element("icon", { ...dimensions, ...rest, name });
}

function extendedChart(kind, items, options = {}) {
  const children = list(items).map(item => {
    const {label, value, ...rest} = record(item);
    if (typeof label !== "string") throw new TypeError("Expected item label");
    return element("item", {label, value:numeric(value), ...rest});
  });
  if (!children.length) throw new RangeError("Expected chart items");
  return element("chart", {...record(options), kind}, children);
}

function descriptorsArray(array) {
  if (!Array.isArray(array) || array.length > 256) throw new TypeError("Expected up to 256 series");
  return Array.from({length:array.length}, (_, i) => Object.getOwnPropertyDescriptor(array, i)?.value);
}

function chartFromRecords(records, category, keys) {
  const rows = list(records);
  const names = list(keys, 256);
  const categories = rows.map(r => r[category]);
  if (!rows.length || !names.length || categories.some(c => typeof c !== "string"))
    throw new TypeError("Expected records with string labels and numeric columns");
  return { categories, series: names.map(name => ({ name, values: rows.map(r => numeric(r[name])) })) };
}

function table(rows, options = {}) {
  const { headers, footer, widths, ...opts } = record(options);
  const body = list(rows);
  if (!body.length || !Array.isArray(body[0])) throw new RangeError("Expected table rows");
  const children = [];
  if (widths) children.push(element("colgroup", {}, widths.map(width => element("col", {width}))));
  function makeRow(cells, kind) {
    if (!Array.isArray(cells) || !cells.length) throw new TypeError("Expected cells");
    return element("tr", {}, cells.map(cell => {
      if (typeof cell === "number" || typeof cell === "string") return element(kind, {}, [], String(cell));
      const { text, ...style } = record(cell);
      if (typeof text !== "string") throw new TypeError("Expected cell text");
      return element(kind, style, [], text);
    }));
  }
  if (headers) children.push(element("thead", {}, [makeRow(headers, "th")]));
  children.push(element("tbody", {}, body.map(cells => makeRow(cells, "td"))));
  if (footer) children.push(element("tfoot", {}, [makeRow(footer, "td")]));
  return element("table", opts, children);
}

function tableFromRecords(records, keys, options = {}) {
  const headers = list(keys);
  return table(list(records).map(row => headers.map(key => row[key])), {headers, ...record(options)});
}

const preset = kind => (options = {}) => ({...record(options), kind});
const Transition = { fade: preset("fade"), push: preset("push"), wipe: preset("wipe"), zoom: preset("zoom") };
const Animation = { fade: preset("fade"), flyIn: preset("fly-in"), appear: preset("appear"), zoom: preset("zoom") };

function motion(transition, slide) {
  if (typeof transition === "string") return { transition };
  if (!transition) return {};
  const result = {transition: transition.kind};
  if (transition.duration != null) result.transition_duration = duration(transition.duration);
  if (slide) {
    if (transition.direction != null) result.transition_dir = transition.direction;
    if (transition.advanceAfter != null) result.advance_after = duration(transition.advanceAfter);
    if (transition.advanceOnClick != null) result.advance_on_click = transition.advanceOnClick;
  }
  return result;
}

function checkId(ids, id) {
  if (typeof id !== "string" || !/^[a-zA-Z0-9_-]+$/.test(id) || ids.has(id))
    throw new TypeError("Invalid or duplicate ID: " + id);
  ids.add(id);
}

function visit(nodes, fn, depth = 1) {
  if (depth > 48) throw new RangeError("Too many nested elements");
  for (const node of nodes) {
    if (!node || typeof node.kind !== "string") throw new TypeError("Expected authored element");
    fn(node);
    if (node.children) visit(node.children, fn, depth + 1);
  }
}

class DeckBase {
  #doc;
  #ids = new Set();
  #serial = 0;

  constructor(title, options = {}) {
    const {theme, transition, stylesheet = "", ...rest} = record(options);
    this.#doc = { version: 1, title: copy(title), ...rest, ...motion(transition, false), slides: [] };
    let css = "";
    if (typeof theme === "string") this.#doc.theme = theme;
    else if (theme) {
      const tokens = Object.entries(theme).map(([key, val]) => "--" + key + ":" + val + ";");
      css = ":root{" + tokens.join("") + "}";
      if (theme.primary) css += "h1,h2,h3{color:var(--primary)}";
      if (theme.background) css += "slide{background:var(--background)}";
    }
    this.#doc.stylesheet = css + stylesheet;
  }

  static fromJSON(document) {
    const data = copy(typeof document === "string" ? JSON.parse(document) : document);
    if (data.version !== 1 || !Array.isArray(data.slides)) throw new TypeError("Expected v1 document");
    const deck = new this(data.title);
    for (const slide of data.slides) {
      checkId(deck.#ids, slide.id);
      visit(slide.children, node => checkId(deck.#ids, node.id));
    }
    deck.#doc = data;
    return deck;
  }

  toJSON() { return copy(this.#doc); }
  snapshot() { return this.toJSON(); }
  slide(id) {
    const slide = this.#doc.slides.find(s => s.id === id);
    if (!slide) throw new Error("Unknown slide: " + id);
    return this.#handle(slide);
  }

  addSlide(id, options = {}) {
    const {transition, background, padding, gap, attrs = {}, ...rest} = record(options);
    if (background != null) attrs.background = background;
    if (padding != null) attrs.padding = length(padding);
    if (gap != null) attrs.gap = length(gap);
    const slide = {...rest, id, attrs, ...motion(transition, true), children: []};
    checkId(this.#ids, id);
    this.#doc.slides.push(slide);
    return this.#handle(slide);
  }

  removeSlide(id) {
    const index = this.#doc.slides.findIndex(s => s.id === id);
    if (index < 0) throw new Error("Unknown slide");
    const [slide] = this.#doc.slides.splice(index, 1);
    this.#ids.delete(id);
    visit(slide.children, node => this.#ids.delete(node.id));
    return this;
  }

  moveSlide(id, index) {
    move(this.#doc.slides, id, index);
    return this;
  }

  #handle(slide) {
    const current = () => {
      if (!this.#doc.slides.includes(slide)) throw new Error("Stale slide");
      return slide.children;
    };
    const insert = (index, ...nodes) => {
      const children = current();
      if (!Number.isInteger(index) || index < 0 || index > children.length) throw new RangeError("Invalid index");
      const owned = copy(nodes);
      const pending = new Set();
      let serial = this.#serial;
      visit(owned, node => {
        if (node.id === undefined) {
          do { node.id = "auto-" + ++serial; } while (pending.has(node.id) || this.#ids.has(node.id));
        }
        if (this.#ids.has(node.id)) throw new Error("Duplicate ID: " + node.id);
        checkId(pending, node.id);
      });
      children.splice(index, 0, ...owned);
      this.#serial = serial;
      for (const id of pending) this.#ids.add(id);
      return handle;
    };
    const handle = {
      id: slide.id,
      add: (...nodes) => insert(current().length, ...nodes),
      insert,
      snapshot: () => { current(); return copy(slide); },
      get: id => copy(find(current(), id)),
      update: (id, options) => {
        const node = find(current(), id);
        const {text, ...opts} = record(options);
        if (text !== undefined && typeof text !== "string") throw new TypeError("Expected text");
        const attrs = attributes(opts);
        node.attrs = {...node.attrs, ...attrs};
        if (text !== undefined) node.text = text;
        return handle;
      },
      remove: id => {
        const children = current();
        const index = children.findIndex(n => n.id === id);
        if (index < 0) throw new Error("Unknown child");
        visit(children.splice(index, 1), node => this.#ids.delete(node.id));
        return handle;
      },
      move: (id, index) => { move(current(), id, index); return handle; },
    };
    return Object.freeze(handle);
  }

  toBinaryRequest(options = {}) {
    return binaryRequest({version: 1, outputs: ["pptx"], ...descriptors(options),
      input: {type: "document", document: this.#doc}}, true);
  }

  toRequest(options = {}) {
    const { request, assets } = this.toBinaryRequest(options);
    request.assets = Object.fromEntries(Object.entries(assets).map(([key, bytes]) => [key, encode(bytes)]));
    return request;
  }
}

function find(nodes, id) {
  let result;
  visit(nodes, node => { if (node.id === id) result = node; });
  if (!result) throw new Error("Unknown element: " + id);
  return result;
}

function move(items, id, index) {
  const current = items.findIndex(item => item.id === id);
  if (current < 0 || !Number.isInteger(index) || index < 0 || index >= items.length)
    throw new RangeError("Invalid move");
  items.splice(index, 0, items.splice(current, 1)[0]);
}

function binaryRequest(input, rich = false) {
  const { assets = {}, ...data } = descriptors(input);
  const request = copy(data);
  if (rich) request.require = [...new Set(["rich-document", "structured-chart-data", ...(request.require || [])])];
  const owned = Object.create(null);
  let total = 0;
  for (const [key, bytes] of Object.entries(descriptors(assets))) {
    if (typeof key !== "string" || /[:\\]/.test(key) || key.split("/").some(p => !p || p === "." || p === ".."))
      throw new TypeError("Invalid asset path");
    if (!(bytes instanceof Uint8Array || bytes instanceof ArrayBuffer)) throw new TypeError("Expected binary asset");
    total += bytes.byteLength;
    if (total > 8388608) throw new RangeError("Asset budget exceeded");
    owned[key] = bytes instanceof ArrayBuffer ? new Uint8Array(bytes.slice(0)) : new Uint8Array(bytes);
  }
  return { request, assets: owned };
}

function encode(bytes) {
  const alphabet = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  let out = "";
  for (let i = 0; i < bytes.length; i += 3) {
    const n = (bytes[i] << 16) | (bytes[i+1] << 8) | bytes[i+2];
    out += alphabet[n >> 18] + alphabet[(n >> 12) & 63] +
      (i+1 < bytes.length ? alphabet[(n >> 6) & 63] : "=") +
      (i+2 < bytes.length ? alphabet[n & 63] : "=");
  }
  return out;
}

const kpiCard = (label, value, options = {}) => card(options, text(label, {size:11}), text(value, {size:24, bold:true}));
const callout = (title, body, options = {}) => card(options, text(title, {bold:true}), text(body));
const comparison = (left, right, options = {}) => row(options, left, right);
const section = (title, subtitle, options = {}) => column(options, h2(title), text(subtitle));

module.exports = {
  DeckBase, binaryRequest, element, h1, h2, text, run:leaf("span"), richText:group("p"), bullets,
  row, column, grid:group("grid"), stack:group("stack"), card, box:group("box"),
  shape, image, connector, math:leaf("math"), codeBlock:leaf("codeblock"),
  diagram:leaf("diagram"), smartArt:(options, ...items) => element("smartart", options,
    items.map(item => typeof item === "string" ? leafItem(item) : item)), chart, table, chartFromRecords,
  tableFromRecords, Animation, Transition, kpiCard, callout, comparison, section, extendedChart,
  svg:leaf("svg"), icon,
};
