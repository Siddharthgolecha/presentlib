// Allow-list SVG sanitiser. DOM-free: a small tokenising parser plus a re-serialiser, so it runs in
// workers, node and browsers. Input is treated as hostile; output is built ONLY from allow-listed
// element names, allow-listed attribute names and validated, re-escaped attribute values. Nothing from
// the input is copied through verbatim, which makes parser-differential (mXSS) tricks moot: the browser
// is only ever shown markup this module constructed. See README.md for the exact guarantees and for what
// this module deliberately does not protect against.

import { base64ToBytes, bytesToBase64 } from "./encoding";
import {
  MAX_SVG_RENDERED_ELEMENTS,
  checkSvgReferenceBudget,
  type SvgReferenceTarget,
} from "./svg-budget";

export interface SanitizeResult {
  svg: string;
  /** Human-readable, de-duplicated with counts, e.g. `<script> element removed (×2)`. */
  removed: string[];
}

export interface SanitizeOptions {
  /**
   * Prefix applied to every kept `id` and to every same-document reference to it (`url(#x)`,
   * `href="#x"` except on `<a>`). Use a distinct prefix per slide when several SVGs share one HTML
   * document so ids cannot collide.
   */
  idPrefix?: string;
}

/** Inputs larger than this (UTF-16 code units) are rejected outright. */
export const MAX_SVG_INPUT = 8 * 1024 * 1024;
const MAX_DEPTH = 256;
const MAX_ELEMENTS = MAX_SVG_RENDERED_ELEMENTS;
const MAX_ATTRS_PARSED = 512;
const MAX_ATTRS_KEPT = 128;
const MAX_VALUE_LEN = 1024 * 1024;
const MAX_NESTED_SVG_PAYLOAD = 2 * 1024 * 1024;
const MAX_USE = 1024;
const LOCAL_URL_REFERENCE = /url\(\s*(['"]?)#([^\s'"()\\]*)\1\s*\)/gi;

const SVG_NS = "http://www.w3.org/2000/svg";
const XLINK_NS = "http://www.w3.org/1999/xlink";

const EMPTY_SVG = `<svg xmlns="${SVG_NS}" width="1" height="1" viewBox="0 0 1 1"></svg>`;

function canonMap(names: string[]): Map<string, string> {
  return new Map(names.map((n) => [n.toLowerCase(), n]));
}

const FE = [
  "feBlend",
  "feColorMatrix",
  "feComponentTransfer",
  "feComposite",
  "feConvolveMatrix",
  "feDiffuseLighting",
  "feDisplacementMap",
  "feDistantLight",
  "feDropShadow",
  "feFlood",
  "feFuncA",
  "feFuncB",
  "feFuncG",
  "feFuncR",
  "feGaussianBlur",
  "feMerge",
  "feMergeNode",
  "feMorphology",
  "feOffset",
  "fePointLight",
  "feSpecularLighting",
  "feSpotLight",
  "feTile",
  "feTurbulence",
]; // feImage is deliberately absent: it can fetch hrefs.

const ELEMENTS = canonMap([
  "svg",
  "g",
  "defs",
  "rect",
  "circle",
  "ellipse",
  "line",
  "polyline",
  "polygon",
  "path",
  "text",
  "tspan",
  "image",
  "a",
  "title",
  "desc",
  "clipPath",
  "mask",
  "linearGradient",
  "radialGradient",
  "stop",
  "pattern",
  "marker",
  "symbol",
  "use",
  "filter",
  ...FE,
]);

/** CSS-ish presentation properties: valid as attributes and (with value checks) inside `style`. */
const PRESENTATION = [
  "alignment-baseline",
  "baseline-shift",
  "clip",
  "clip-path",
  "clip-rule",
  "color",
  "color-interpolation",
  "color-interpolation-filters",
  "direction",
  "display",
  "dominant-baseline",
  "fill",
  "fill-opacity",
  "fill-rule",
  "filter",
  "flood-color",
  "flood-opacity",
  "font-family",
  "font-size",
  "font-size-adjust",
  "font-stretch",
  "font-style",
  "font-variant",
  "font-weight",
  "image-rendering",
  "isolation",
  "letter-spacing",
  "lighting-color",
  "marker-start",
  "marker-mid",
  "marker-end",
  "mask",
  "mask-type",
  "mix-blend-mode",
  "opacity",
  "overflow",
  "paint-order",
  "pointer-events",
  "shape-rendering",
  "stop-color",
  "stop-opacity",
  "stroke",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "stroke-opacity",
  "stroke-width",
  "text-anchor",
  "text-decoration",
  "text-rendering",
  "transform",
  "transform-origin",
  "unicode-bidi",
  "vector-effect",
  "visibility",
  "white-space",
  "word-spacing",
  "writing-mode",
];
const CSS_PROPS = new Set(PRESENTATION);

const GEOMETRY = [
  "x",
  "y",
  "x1",
  "x2",
  "y1",
  "y2",
  "cx",
  "cy",
  "r",
  "rx",
  "ry",
  "fx",
  "fy",
  "fr",
  "width",
  "height",
  "d",
  "points",
  "pathLength",
  "viewBox",
  "preserveAspectRatio",
  "dx",
  "dy",
  "rotate",
  "textLength",
  "lengthAdjust",
  "refX",
  "refY",
  "markerWidth",
  "markerHeight",
  "markerUnits",
  "orient",
  "offset",
  "gradientUnits",
  "gradientTransform",
  "spreadMethod",
  "patternUnits",
  "patternContentUnits",
  "patternTransform",
  "clipPathUnits",
  "maskUnits",
  "maskContentUnits",
  "filterUnits",
  "primitiveUnits",
  "stdDeviation",
  "in",
  "in2",
  "result",
  "mode",
  "type",
  "values",
  "operator",
  "k1",
  "k2",
  "k3",
  "k4",
  "radius",
  "scale",
  "xChannelSelector",
  "yChannelSelector",
  "baseFrequency",
  "numOctaves",
  "seed",
  "stitchTiles",
  "surfaceScale",
  "diffuseConstant",
  "specularConstant",
  "specularExponent",
  "kernelMatrix",
  "order",
  "divisor",
  "bias",
  "targetX",
  "targetY",
  "edgeMode",
  "kernelUnitLength",
  "preserveAlpha",
  "tableValues",
  "slope",
  "intercept",
  "amplitude",
  "exponent",
  "azimuth",
  "elevation",
  "z",
  "pointsAtX",
  "pointsAtY",
  "pointsAtZ",
  "limitingConeAngle",
];

const OTHER_ATTRS = [
  "id",
  "href",
  "xlink:href",
  "xml:space",
  "xmlns",
  "xmlns:xlink",
  "style",
  "role",
  "aria-hidden",
  "aria-label",
];

const ATTRS = canonMap([...PRESENTATION, ...GEOMETRY, ...OTHER_ATTRS]);

/** Function names that may appear in attribute values. `url(` is handled separately (`#id` only). */
const SAFE_FUNCTIONS = new Set([
  "rgb",
  "rgba",
  "hsl",
  "hsla",
  "hwb",
  "lab",
  "lch",
  "oklab",
  "oklch",
  "color",
  "matrix",
  "translate",
  "translatex",
  "translatey",
  "scale",
  "scalex",
  "scaley",
  "rotate",
  "skewx",
  "skewy",
  "calc",
  "min",
  "max",
  "clamp",
  "blur",
  "brightness",
  "contrast",
  "drop-shadow",
  "grayscale",
  "hue-rotate",
  "invert",
  "opacity",
  "saturate",
  "sepia",
]);

const TEXT_CHILDREN = new Set(["tspan", "a", "title", "desc"]);

/* ------------------------------------------------------------------------------------------------ */
/* Small string helpers                                                                              */
/* ------------------------------------------------------------------------------------------------ */

// eslint-disable-next-line no-control-regex
const CONTROL_RE = /[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f\ufffe\uffff]/g;
const XML_ESC: Record<string, string> = { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" };

function escapeXml(s: string): string {
  return s.replace(/[&<>"']/g, (c) => XML_ESC[c]!);
}

function codePointToString(cp: number): string {
  if (cp === 0 || cp > 0x10ffff || (cp >= 0xd800 && cp <= 0xdfff)) {
    return "\ufffd";
  }
  return String.fromCodePoint(cp);
}

const NAMED_ENTITIES = new Map<string, string>([
  ["amp", "&"],
  ["lt", "<"],
  ["gt", ">"],
  ["quot", '"'],
  ["apos", "'"],
]);

/** Decode numeric references and the five XML entities. Any other `&name;` stays literal text. */
function decodeEntities(s: string): string {
  if (s.indexOf("&") < 0) {
    return s;
  }
  return s.replace(
    /&(?:#[xX]([0-9a-fA-F]{1,8})|#([0-9]{1,10})|([A-Za-z][A-Za-z0-9]{1,8}));?/g,
    (m: string, hex: string | undefined, dec: string | undefined, name: string | undefined) => {
      if (name !== undefined) {
        return m.endsWith(";") ? (NAMED_ENTITIES.get(name) ?? m) : m;
      }
      return codePointToString(hex !== undefined ? parseInt(hex, 16) : parseInt(dec!, 10));
    },
  );
}

function clean(s: string): string {
  return s.replace(CONTROL_RE, "");
}

function stripCssComments(s: string): string {
  return s.replace(/\/\*[\s\S]*?(?:\*\/|$)/g, "");
}

function isWs(c: number): boolean {
  return c === 32 || c === 9 || c === 10 || c === 13 || c === 12;
}

/** Trim ASCII whitespace and C0 controls (what URL parsers strip) in linear time. */
function trimUrl(s: string): string {
  let a = 0;
  let b = s.length;
  while (a < b && s.charCodeAt(a) <= 32) {
    a++;
  }
  while (b > a && s.charCodeAt(b - 1) <= 32) {
    b--;
  }
  return s.slice(a, b);
}

function displayName(s: string): string {
  return s.slice(0, 32).replace(/[^A-Za-z0-9:_.-]/g, "?");
}

/** Names of every `name(` in `s`, found in linear time. */
function functionNames(s: string): string[] {
  const names: string[] = [];
  let at = s.indexOf("(");
  while (at >= 0) {
    let e = at;
    while (e > 0 && isWs(s.charCodeAt(e - 1))) {
      e--;
    }
    let b = e;
    while (b > 0 && /[A-Za-z0-9_-]/.test(s.charAt(b - 1))) {
      b--;
    }
    names.push(s.slice(b, e));
    at = s.indexOf("(", at + 1);
  }
  return names;
}

function decodedFragmentTarget(value: string): string | null {
  if (!value.startsWith("#") || value.length === 1) return null;
  try {
    return decodeURIComponent(value.slice(1)) || null;
  } catch {
    return null;
  }
}

function isReferenceIdentifier(value: string): boolean {
  return /^[A-Za-z0-9_.:-]+$/.test(value);
}

function normalizeCssUrlTargets(value: string): string {
  return value.replace(LOCAL_URL_REFERENCE, (match: string, _quote: string, rawId: string) => {
    const target = decodedFragmentTarget(`#${rawId}`);
    return target && isReferenceIdentifier(target) ? `url(#${target})` : match;
  });
}

function cssUrlTargets(value: string): string[] {
  const targets: string[] = [];
  for (const match of value.matchAll(LOCAL_URL_REFERENCE)) {
    const target = decodedFragmentTarget(`#${match[2] ?? ""}`);
    if (target) targets.push(target);
  }
  return targets;
}

/* ------------------------------------------------------------------------------------------------ */
/* Value validation                                                                                  */
/* ------------------------------------------------------------------------------------------------ */

/**
 * Generic check for every attribute value that is not an href: no script schemes, no `data:`, no
 * `scheme://`, `url()` only as `url(#id)`, and only known-harmless functions. Checked after CSS
 * comment/escape normalisation so `u\72l(` and `url/**\/(` cannot hide anything.
 */
function valueIsSafe(value: string): boolean {
  if (value.length > MAX_VALUE_LEN || value.indexOf("/*") >= 0 || value.indexOf("\\") >= 0) {
    return false;
  }
  const v = value;
  // eslint-disable-next-line no-control-regex
  const compact = v.replace(/[\s\u0000-\u0020]+/g, "").toLowerCase();
  if (
    /javascript:|vbscript:|livescript:|data:|expression\(|@import|-moz-binding|behavior:|:\/\//.test(compact) ||
    compact.startsWith("//")
  ) {
    return false;
  }
  const withoutRefs = v.replace(/url\(\s*(['"]?)#[^\s'"()\\]*\1\s*\)/gi, "");
  for (const name of functionNames(withoutRefs)) {
    if (!SAFE_FUNCTIONS.has(name.toLowerCase())) {
      return false; // includes any remaining `url(`
    }
  }
  return true;
}

function filterStyle(value: string): string {
  const out: string[] = [];
  for (const decl of stripCssComments(value).split(";")) {
    const idx = decl.indexOf(":");
    if (idx < 0) {
      continue;
    }
    const prop = decl.slice(0, idx).trim().toLowerCase();
    let val = decl
      .slice(idx + 1)
      .replace(/!\s*important\s*$/i, "")
      .trim();
    if (!CSS_PROPS.has(prop) || val === "" || /[{}<>@\\]/.test(val) || /url\s*\(/i.test(val) || !valueIsSafe(val)) {
      continue;
    }
    val = val.replace(/\s+/g, " ");
    out.push(`${prop}:${val}`);
  }
  return out.join(";");
}

const FRAGMENT_RE = /^#[A-Za-z0-9_.:%-]*$/;
const RASTER_DATA_RE = /^data:image\/(?:png|jpeg|jpg|gif|webp);base64,[A-Za-z0-9+/]*={0,2}$/i;
const SVG_DATA_RE = /^data:image\/svg\+xml(?:;charset=[A-Za-z0-9-]+)?(;base64)?,([\s\S]*)$/i;

interface Internal extends SanitizeResult {
  empty: boolean;
}

/* ------------------------------------------------------------------------------------------------ */
/* Tokeniser                                                                                         */
/* ------------------------------------------------------------------------------------------------ */

interface Frame {
  name: string;
  lower: string;
  textCtx: boolean;
  hasId: boolean;
  isRoot: boolean;
  id: string | null;
  subtreeElements: number;
  referenceStart: number;
}

interface ParsedTag {
  name: string;
  attrs: [string, string][];
  extraAttrs: number;
  selfClosing: boolean;
  end: number;
  broken: boolean;
}

function parseStartTag(s: string, start: number): ParsedTag {
  const n = s.length;
  let p = start + 1;
  const nameStart = p;
  while (p < n) {
    const c = s.charCodeAt(p);
    if (isWs(c) || c === 47 || c === 62) {
      break;
    }
    p++;
  }
  const name = s.slice(nameStart, p);
  const attrs: [string, string][] = [];
  let extraAttrs = 0;
  let selfClosing = false;
  for (;;) {
    while (p < n && isWs(s.charCodeAt(p))) {
      p++;
    }
    if (p >= n) {
      return { name, attrs, extraAttrs, selfClosing, end: n, broken: true };
    }
    const c = s.charCodeAt(p);
    if (c === 62) {
      p++;
      break;
    }
    if (c === 47) {
      if (s.charCodeAt(p + 1) === 62) {
        selfClosing = true;
        p += 2;
        break;
      }
      p++;
      continue;
    }
    const as = p;
    p++; // the first character always belongs to the name (even `=`), which guarantees progress
    while (p < n) {
      const d = s.charCodeAt(p);
      if (isWs(d) || d === 61 || d === 62 || d === 47) {
        break;
      }
      p++;
    }
    const attrName = s.slice(as, p);
    while (p < n && isWs(s.charCodeAt(p))) {
      p++;
    }
    let value = "";
    if (s.charCodeAt(p) === 61) {
      p++;
      while (p < n && isWs(s.charCodeAt(p))) {
        p++;
      }
      const q = s.charCodeAt(p);
      if (q === 34 || q === 39) {
        const close = s.indexOf(q === 34 ? '"' : "'", p + 1);
        if (close < 0) {
          return { name, attrs, extraAttrs, selfClosing, end: n, broken: true };
        }
        value = s.slice(p + 1, close);
        p = close + 1;
      } else {
        const vs = p;
        while (p < n && !isWs(s.charCodeAt(p)) && s.charCodeAt(p) !== 62) {
          p++;
        }
        value = s.slice(vs, p);
      }
    }
    if (attrs.length < MAX_ATTRS_PARSED) {
      attrs.push([attrName, value]);
    } else {
      extraAttrs++;
    }
  }
  return { name, attrs, extraAttrs, selfClosing, end: p, broken: false };
}

/* ------------------------------------------------------------------------------------------------ */
/* Core                                                                                              */
/* ------------------------------------------------------------------------------------------------ */

type Note = (msg: string, count?: number) => void;

function sanitizeInternal(input: unknown, options: SanitizeOptions, nesting: number): Internal {
  const removed = new Map<string, number>();
  const note: Note = (msg, count = 1) => {
    removed.set(msg, (removed.get(msg) ?? 0) + count);
  };
  const finish = (svg: string, empty: boolean): Internal => ({
    svg,
    empty,
    removed: [...removed].map(([m, c]) => (c > 1 ? `${m} (×${c})` : m)),
  });

  if (typeof input !== "string") {
    note("input is not a string; replaced with an empty SVG");
    return finish(EMPTY_SVG, true);
  }
  if (input.length > MAX_SVG_INPUT) {
    note("input larger than 8 MiB rejected; replaced with an empty SVG");
    return finish(EMPTY_SVG, true);
  }

  const prefix = (options.idPrefix ?? "").replace(/[^A-Za-z0-9_-]/g, "");
  const s = input;
  const n = s.length;
  const out: string[] = [];
  const stack: Frame[] = [];
  let rootSlot = -1; // index in `out` that holds the root's default xmlns attribute
  let rootHasXlinkNs = false;
  let usedXlink = false;
  let rootClosed = false;
  let elementCount = 0;
  let renderedElements = 0;
  let useCount = 0;
  let truncated = false;
  let skipName = "";
  let skipDepth = 0;
  const idTargets = new Map<string, SvgReferenceTarget>();
  const references: string[] = [];
  const seenIds = new Set<string>();

  const recordIdTarget = (id: string | null, elements: number, referenceStart: number): void => {
    if (!id) return;
    idTargets.set(id, {
      elements,
      referenceStart,
      referenceEnd: references.length,
    });
  };

  const closeFrame = (): void => {
    const frame = stack.pop()!;
    recordIdTarget(frame.id, frame.subtreeElements, frame.referenceStart);
    const parent = stack[stack.length - 1];
    if (parent) {
      parent.subtreeElements += frame.subtreeElements;
    }
  };

  const sanitizeAttrs = (
    elem: string,
    attrs: [string, string][],
    isRoot: boolean,
  ): { text: string; hasXmlns: boolean; hasId: boolean; id: string | null; referenceStart: number } => {
    let text = "";
    let kept = 0;
    let hasXmlns = false;
    let hasId = false;
    let id: string | null = null;
    let hrefTarget: string | null = null;
    let xlinkHrefTarget: string | null = null;
    const referenceStart = references.length;
    const seen = new Set<string>();
    for (const [rawName, rawValue] of attrs) {
      const lname = rawName.toLowerCase();
      const label = displayName(rawName);
      if (seen.has(lname)) {
        note(`duplicate ${label} attribute removed`);
        continue;
      }
      seen.add(lname);
      if (lname.startsWith("on")) {
        note(`${label} attribute removed (event handler)`);
        continue;
      }
      let name = ATTRS.get(lname);
      const isData = name === undefined && /^data-[a-z0-9_.-]{1,64}$/.test(lname);
      if (name === undefined && !isData) {
        note(`${label} attribute removed (not allowed)`);
        continue;
      }
      if (isData) {
        name = lname;
      }
      if (kept >= MAX_ATTRS_KEPT) {
        note(`attribute removed from <${elem}> (too many attributes)`);
        continue;
      }
      const decoded = clean(decodeEntities(rawValue));
      let value: string | null = decoded;

      if (isData) {
        if (decoded.length > 1024) {
          value = null;
          note(`${label} attribute removed (too long)`);
        }
      } else {
        switch (name) {
          case "href":
          case "xlink:href": {
            value = sanitizeHref(elem, rawValue, nesting, note);
            if (value === null) {
              note(`${name} attribute removed from <${elem}> (external or unsafe URL)`);
            } else {
              if (name === "xlink:href") {
                usedXlink = true;
              }
              if (prefix && elem !== "a" && value.startsWith("#")) {
                value = `#${prefix}${value.slice(1)}`;
              }
              const target = decodedFragmentTarget(value);
              if (target && isReferenceIdentifier(target)) {
                // Emit a plain same-document fragment so browsers and the playback scene filter
                // agree on the ID represented by percent-encoded hrefs.
                value = `#${target}`;
              }
              if (elem !== "a") {
                if (name === "href") {
                  hrefTarget = target;
                } else {
                  xlinkHrefTarget = target;
                }
              }
            }
            break;
          }
          case "xmlns":
            value = decoded === SVG_NS ? decoded : null;
            if (value === null) {
              note("xmlns attribute removed (unknown namespace)");
            } else {
              hasXmlns = true;
            }
            break;
          case "xmlns:xlink":
            value = decoded === XLINK_NS ? decoded : null;
            if (value === null) {
              note("xmlns:xlink attribute removed (unknown namespace)");
            } else if (isRoot) {
              rootHasXlinkNs = true;
            }
            break;
          case "xml:space":
            if (decoded !== "preserve" && decoded !== "default") {
              value = null;
              note(`xml:space attribute removed from <${elem}> (invalid value)`);
            }
            break;
          case "id":
            if (!/^[A-Za-z_][A-Za-z0-9_.:-]{0,127}$/.test(decoded)) {
              value = null;
              note(`id attribute removed from <${elem}> (invalid value)`);
            } else if (seenIds.has(decoded)) {
              value = null;
              note("duplicate id attribute removed");
            } else {
              seenIds.add(decoded);
              hasId = true;
              id = prefix ? prefix + decoded : decoded;
              if (prefix) {
                value = prefix + decoded;
              }
            }
            break;
          case "role":
            if (!/^[A-Za-z-]{1,32}$/.test(decoded)) {
              value = null;
              note(`role attribute removed from <${elem}> (invalid value)`);
            }
            break;
          case "aria-hidden":
            if (decoded !== "true" && decoded !== "false") {
              value = null;
              note(`aria-hidden attribute removed from <${elem}> (invalid value)`);
            }
            break;
          case "aria-label":
            if (decoded.length > 2048) {
              value = null;
              note(`aria-label attribute removed from <${elem}> (too long)`);
            }
            break;
          case "style": {
            const f = filterStyle(decoded);
            if (f !== decoded.trim() && decoded.trim() !== "") {
              note(`style attribute on <${elem}> filtered`);
            }
            value = f === "" ? null : f;
            break;
          }
          default:
            if (!valueIsSafe(decoded)) {
              value = null;
              note(`${name} attribute removed from <${elem}> (unsafe value)`);
            } else if (prefix) {
              value = decoded.replace(/url\(\s*(['"]?)#/gi, (_m, q: string) => `url(${q}#${prefix}`);
            }
            if (value !== null) {
              value = normalizeCssUrlTargets(value);
              for (const target of cssUrlTargets(value)) references.push(target);
            }
        }
      }
      if (value === null) {
        continue;
      }
      kept++;
      text += ` ${name}="${escapeXml(value)}"`;
    }
    if (elem !== "a") {
      // Count both representations so older engines using xlink:href remain within the same bound.
      if (hrefTarget) references.push(hrefTarget);
      if (xlinkHrefTarget && xlinkHrefTarget !== hrefTarget) references.push(xlinkHrefTarget);
    }
    return { text, hasXmlns, hasId, id, referenceStart };
  };

  const onText = (raw: string): void => {
    if (skipDepth > 0) {
      return;
    }
    const top = stack[stack.length - 1];
    const text = clean(decodeEntities(raw));
    if (text === "") {
      return;
    }
    if (/^[ \t\n\r]*$/.test(text)) {
      if (top) {
        out.push(text);
      }
      return;
    }
    if (top && (top.textCtx || top.lower === "title" || top.lower === "desc")) {
      out.push(escapeXml(text));
    } else {
      note("text outside a text element removed");
    }
  };

  const onStart = (tag: ParsedTag): void => {
    const lower = tag.name.toLowerCase();
    if (skipDepth > 0) {
      if (lower === skipName && !tag.selfClosing) {
        skipDepth++;
      }
      return;
    }
    if (++elementCount > MAX_ELEMENTS) {
      truncated = true;
      return;
    }
    const canon = ELEMENTS.get(lower);
    const label = `<${displayName(tag.name)}>`;
    const drop = (why: string): void => {
      note(`${label} element removed${why}`);
      if (!tag.selfClosing) {
        skipName = lower;
        skipDepth = 1;
      }
    };
    if (canon === undefined) {
      drop(lower === "script" || lower === "foreignobject" ? "" : " (not allowed)");
      return;
    }
    if (rootClosed) {
      drop(" (content after the root element)");
      return;
    }
    const parent = stack[stack.length - 1];
    if (parent === undefined && canon !== "svg") {
      drop(" (not the root element)");
      return;
    }
    if (parent !== undefined) {
      if (parent.lower === "title" || parent.lower === "desc") {
        drop(" (title and desc hold text only)");
        return;
      }
      if (parent.textCtx && !TEXT_CHILDREN.has(lower)) {
        drop(" (not allowed inside text)");
        return;
      }
      if (!parent.textCtx && lower === "tspan") {
        drop(" (tspan outside text)");
        return;
      }
    }
    if (stack.length >= MAX_DEPTH) {
      drop(" (nested too deeply)");
      return;
    }
    if (canon === "use") {
      if (++useCount > MAX_USE) {
        drop(" (document use limit exceeded)");
        return;
      }
    }
    const isRoot = parent === undefined;
    const { text, hasXmlns, hasId, id, referenceStart } = sanitizeAttrs(canon, tag.attrs, isRoot);
    if (tag.extraAttrs > 0) {
      note(`attribute removed from <${canon}> (too many attributes)`, tag.extraAttrs);
    }
    if (isRoot) {
      out.push("<svg");
      rootSlot = out.length;
      out.push(hasXmlns ? "" : ` xmlns="${SVG_NS}"`);
      out.push(text + (tag.selfClosing ? "/>" : ">"));
    } else {
      out.push(`<${canon}${text}${tag.selfClosing ? "/>" : ">"}`);
    }
    renderedElements++;
    if (tag.selfClosing) {
      recordIdTarget(id, 1, referenceStart);
      const parent = stack[stack.length - 1];
      if (parent) {
        parent.subtreeElements++;
      }
      if (isRoot) {
        rootClosed = true;
      }
      return;
    }
    stack.push({
      name: canon,
      lower,
      textCtx: lower === "text" || (parent?.textCtx === true && (lower === "tspan" || lower === "a")),
      hasId,
      isRoot,
      id,
      subtreeElements: 1,
      referenceStart,
    });
  };

  const onEnd = (rawName: string): void => {
    const lower = rawName.toLowerCase();
    if (skipDepth > 0) {
      if (lower === skipName && --skipDepth === 0) {
        skipName = "";
      }
      return;
    }
    for (let k = stack.length - 1; k >= 0; k--) {
      if (stack[k]!.lower === lower) {
        while (stack.length > k) {
          out.push(`</${stack[stack.length - 1]!.name}>`);
          closeFrame();
        }
        if (stack.length === 0) {
          rootClosed = true;
        }
        return;
      }
    }
    note(`stray </${displayName(rawName)}> end tag ignored`);
  };

  let i = 0;
  while (i < n && !truncated) {
    const lt = s.indexOf("<", i);
    if (lt !== i) {
      const end = lt < 0 ? n : lt;
      onText(s.slice(i, end));
      i = end;
      continue;
    }
    const c1 = s.charCodeAt(i + 1);
    if (c1 === 33) {
      if (s.startsWith("<!--", i)) {
        const e = s.indexOf("-->", i + 4);
        note("comment removed");
        i = e < 0 ? n : e + 3;
      } else if (s.startsWith("<![CDATA[", i)) {
        const e = s.indexOf("]]>", i + 9);
        note("CDATA section removed");
        i = e < 0 ? n : e + 3;
      } else {
        const e = s.indexOf(">", i + 2);
        note("DOCTYPE or declaration removed");
        i = e < 0 ? n : e + 1;
      }
    } else if (c1 === 63) {
      const e = s.indexOf(">", i + 2);
      note("processing instruction removed");
      i = e < 0 ? n : e + 1;
    } else if (c1 === 47) {
      let p = i + 2;
      const ns = p;
      while (p < n) {
        const c = s.charCodeAt(p);
        if (isWs(c) || c === 47 || c === 62) {
          break;
        }
        p++;
      }
      const e = s.indexOf(">", p);
      if (/[A-Za-z]/.test(s.charAt(ns))) {
        onEnd(s.slice(ns, p));
      }
      i = e < 0 ? n : e + 1;
    } else if ((c1 >= 65 && c1 <= 90) || (c1 >= 97 && c1 <= 122)) {
      const tag = parseStartTag(s, i);
      if (tag.broken) {
        note("unterminated tag removed");
      } else {
        onStart(tag);
      }
      i = tag.end;
    } else {
      onText("<");
      i++;
    }
  }

  if (truncated) {
    note("input truncated: too many elements");
  }
  while (stack.length > 0) {
    out.push(`</${stack[stack.length - 1]!.name}>`);
    closeFrame();
  }
  if (rootSlot < 0) {
    note("no <svg> root element found; replaced with an empty SVG");
    return finish(EMPTY_SVG, true);
  }
  const referenceBudget = checkSvgReferenceBudget(renderedElements, references, idTargets);
  if (referenceBudget === "cycle") {
    note("local SVG reference graph contains a cycle; replaced with an empty SVG");
    return finish(EMPTY_SVG, true);
  }
  if (referenceBudget === "over-budget") {
    note("SVG local-reference budget exceeds 300,000 estimated elements; replaced with an empty SVG");
    return finish(EMPTY_SVG, true);
  }
  if (usedXlink && !rootHasXlinkNs) {
    out[rootSlot] = `${out[rootSlot]} xmlns:xlink="${XLINK_NS}"`;
  }
  return finish(out.join("") + (s.endsWith("\n") ? "\n" : ""), false);
}

/**
 * Validate an href. Returns the value to emit, or null. Allowed: `#fragment` everywhere; on `<image>`
 * also base64 raster data URIs and `data:image/svg+xml` (re-sanitised, one level deep).
 */
function sanitizeHref(elem: string, raw: string, nesting: number, note: Note): string | null {
  if (raw.length > MAX_SVG_INPUT) {
    return null;
  }
  const v = trimUrl(clean(decodeEntities(raw))).replace(/[\t\n\r]/g, "");
  if (FRAGMENT_RE.test(v)) {
    return v;
  }
  if (elem !== "image" || !v.slice(0, 11).toLowerCase().startsWith("data:image/")) {
    return null;
  }
  if (RASTER_DATA_RE.test(v)) {
    return v;
  }
  const m = SVG_DATA_RE.exec(v);
  if (!m || nesting >= 1) {
    return null;
  }
  const payload = m[2]!;
  if (payload.length > MAX_NESTED_SVG_PAYLOAD * 2 || typeof TextDecoder === "undefined") {
    return null;
  }
  let text: string;
  try {
    if (m[1]) {
      const bytes = base64ToBytes(payload);
      if (!bytes) {
        return null;
      }
      text = new TextDecoder("utf-8", { fatal: false }).decode(bytes);
    } else {
      text = decodeURIComponent(payload);
    }
  } catch {
    return null;
  }
  const inner = sanitizeInternal(text, {}, nesting + 1);
  if (inner.empty) {
    return null;
  }
  for (const msg of inner.removed) {
    note(`embedded SVG image: ${msg}`);
  }
  return `data:image/svg+xml;base64,${bytesToBase64(new TextEncoder().encode(inner.svg))}`;
}

/**
 * Sanitise an SVG document string. Never throws. The returned `svg` is always a single well-formed
 * `<svg>` element (an empty one when the input is unusable).
 */
export function sanitizeSvg(svg: string, options: SanitizeOptions = {}): SanitizeResult {
  const { svg: out, removed } = sanitizeInternal(svg, options, 0);
  return { svg: out, removed };
}

/**
 * Blob URL (`image/svg+xml`) of the sanitised markup. Browser-only: returns "" when Blob or
 * URL.createObjectURL are unavailable. The caller owns the URL and should `URL.revokeObjectURL` it.
 */
export function svgToObjectUrl(svg: string): string {
  if (typeof URL === "undefined" || typeof URL.createObjectURL !== "function" || typeof Blob === "undefined") {
    return "";
  }
  try {
    return URL.createObjectURL(new Blob([sanitizeSvg(svg).svg], { type: "image/svg+xml" }));
  } catch {
    return "";
  }
}
