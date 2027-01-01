#!/usr/bin/env node
/**
 * scripts/gen-language-metadata.mjs
 *
 * Derives presentlib HTML tags, attributes, and CSS properties by parsing
 * documentation references and cross-checking against the Rust compiler source.
 *
 * npm-less invocation instructions:
 *   Generate:
 *     node scripts/gen-language-metadata.mjs
 *     (or from repo root: node playground/scripts/gen-language-metadata.mjs)
 *
 *   Verify in CI / test:
 *     node scripts/gen-language-metadata.mjs --check
 *     (or from repo root: node playground/scripts/gen-language-metadata.mjs --check)
 */

import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { resolve, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = dirname(__filename);

// Find repo root (directory containing crates/ and docs/)
let repoRoot = resolve(__dirname, "../..");
if (!existsSync(join(repoRoot, "docs")) || !existsSync(join(repoRoot, "crates"))) {
  repoRoot = resolve(__dirname, "..");
}
if (!existsSync(join(repoRoot, "docs")) || !existsSync(join(repoRoot, "crates"))) {
  repoRoot = process.cwd();
}

const playgroundDir = join(repoRoot, "playground");
const outputPath = join(playgroundDir, "src/editor/language.generated.json");
const overridesPath = join(playgroundDir, "scripts/language-metadata.overrides.json");

const checkMode = process.argv.includes("--check");

// Sources of truth
const sourceFiles = [
  "docs/html-reference.md",
  "docs/css-reference.md",
  "docs/api-reference.md",
  "crates/presentlib-parse/src/html/lower/mod.rs",
  "crates/presentlib-parse/src/html/deck.rs",
  "crates/presentlib-parse/src/html/chart.rs",
  "crates/presentlib-parse/src/html/table.rs",
  "crates/presentlib-parse/src/html/smartart.rs",
  "crates/presentlib-parse/src/html/inline.rs",
  "crates/presentlib-parse/src/html/includes.rs",
  "crates/presentlib-parse/src/html/tokenizer.rs",
  "crates/presentlib-parse/src/html/mod.rs",
  "crates/presentlib-parse/src/html/lower/animation.rs",
  "crates/presentlib-ir/src/animation/catalog.json",
  "crates/presentlib-style/src/animation.rs",
  "crates/presentlib-parse/src/html/lower/codeblock.rs",
  "crates/presentlib-parse/src/html/lower/containers.rs",
  "crates/presentlib-parse/src/html/lower/form.rs",
  "crates/presentlib-parse/src/html/lower/media.rs",
  "crates/presentlib-parse/src/html/lower/shapes.rs",
  "crates/presentlib-parse/src/html/lower/table.rs",
  "crates/presentlib-parse/src/html/lower/text.rs",
  "crates/presentlib-style/src/declarations/layout.rs",
  "crates/presentlib-style/src/declarations/box_model.rs",
  "crates/presentlib-style/src/declarations/decoration.rs",
  "crates/presentlib-style/src/declarations/background.rs",
  "crates/presentlib-style/src/declarations/border.rs",
  "crates/presentlib-style/src/declarations/text.rs",
  "crates/presentlib-style/src/declarations/smartart.rs",
  "crates/presentlib-style/src/declarations/attrs.rs",
];

function readText(relPath) {
  const fullPath = join(repoRoot, relPath);
  if (!existsSync(fullPath)) {
    throw new Error(`Missing source file: ${fullPath}`);
  }
  return readFileSync(fullPath, "utf-8");
}

// Extract string literals from match arm head e.g. `"row" | "column" =>`
function extractMatchArms(block) {
  const results = [];
  const armRegex = /"([a-z0-9_-]+)"(?:\s*\|\s*"([a-z0-9_-]+)")*\s*=>/g;
  for (const match of block.matchAll(armRegex)) {
    const head = match[0].split("=>")[0];
    for (const sm of head.matchAll(/"([a-z0-9_-]+)"/g)) {
      results.push(sm[1]);
    }
  }
  return results;
}

function extractDirectMatchArms(block) {
  const props = [];
  let depth = 0;
  let armBuf = "";
  for (const line of block.split("\n")) {
    const trimmed = line.trim();
    if (depth === 1) {
      if (trimmed.startsWith("//") || trimmed === "") {
        armBuf = "";
      } else {
        armBuf = armBuf ? `${armBuf} ${trimmed}` : trimmed;
        if (armBuf.includes("=>")) {
          const head = armBuf.split("=>")[0].trim();
          if (head.startsWith('"') && !head.includes("if ")) {
            for (const sm of head.matchAll(/"([a-z0-9_-]+)"/g)) {
              props.push(sm[1]);
            }
          }
          armBuf = "";
        }
      }
    } else {
      armBuf = "";
    }
    for (const ch of line) {
      if (ch === '{') depth++;
      else if (ch === '}') depth--;
    }
  }
  return props;
}

function extractNameMatchArms(source) {
  const props = new Set();
  for (const match of source.matchAll(/match name\s*\{/g)) {
    let depth = 1;
    let end = match.index + match[0].length;
    for (; end < source.length && depth > 0; end++) {
      if (source[end] === "{") depth++;
      else if (source[end] === "}") depth--;
    }
    if (depth === 0) {
      for (const prop of extractDirectMatchArms(source.slice(match.index, end))) {
        props.add(prop);
      }
    }
  }
  return props;
}

// ---------------------------------------------------------------------------
// 1. Parse Rust sources
// ---------------------------------------------------------------------------

function extractRustTags() {
  const tags = new Set();

  // lower/mod.rs: lower_element
  const lowerSrc = readText("crates/presentlib-parse/src/html/lower/mod.rs");
  const lowerElMatch = lowerSrc.match(/fn lower_element\([^)]*\)[^{]*\{([\s\S]*?)\n\}/);
  if (lowerElMatch) {
    for (const t of extractDirectMatchArms(lowerElMatch[1])) {
      if (t !== "style" && t !== "script" && t !== "notes") {
        tags.add(t);
      }
    }
  }
  tags.add("smartart");
  tags.add("style");
  tags.add("script");
  tags.add("notes");
  // These special tags are handled conditionally or as nested disclosure content.
  tags.add("details");
  tags.add("summary");

  // deck.rs: collect_deck_element
  const deckSrc = readText("crates/presentlib-parse/src/html/deck.rs");
  const deckElMatch = deckSrc.match(/fn collect_deck_element\([^)]*\)[^{]*\{([\s\S]*?)\n\}/);
  if (deckElMatch) {
    for (const t of extractDirectMatchArms(deckElMatch[1])) {
      tags.add(t);
    }
  }
  tags.add("slot");

  // chart.rs
  tags.add("chart");
  tags.add("categories");
  tags.add("series");
  tags.add("trendline");
  tags.add("axis");
  tags.add("ref-line");
  tags.add("reference-line");
  tags.add("legend");
  tags.add("datalabels");
  tags.add("data-labels");
  tags.add("plot-area");
  tags.add("plot_area");
  tags.add("data-table");
  tags.add("data_table");
  tags.add("item");
  tags.add("entry");
  tags.add("error-bars");
  tags.add("callout");
  tags.add("chart-callout");

  // table.rs
  tags.add("table");
  tags.add("caption");
  tags.add("colgroup");
  tags.add("col");
  tags.add("thead");
  tags.add("tbody");
  tags.add("tfoot");
  tags.add("tr");
  tags.add("th");
  tags.add("td");
  tags.add("data-bar");
  tags.add("sparkline");

  // smartart.rs
  tags.add("item");
  tags.add("li");

  // inline.rs
  const inlineSrc = readText("crates/presentlib-parse/src/html/inline.rs");
  const enteringMatch = inlineSrc.match(/fn entering\([^)]*\)[^{]*\{([\s\S]*?)\n    \}/);
  if (enteringMatch) {
    for (const t of extractDirectMatchArms(enteringMatch[1])) {
      tags.add(t);
    }
  }
  const collectInlineMatch = inlineSrc.match(/fn collect_inline_span\([^)]*\)[^{]*\{([\s\S]*?)\n\}/);
  if (collectInlineMatch) {
    for (const arm of collectInlineMatch[1].matchAll(/"([a-z0-9_-]+)"(?:\s*\|\s*"([a-z0-9_-]+)")*\s*=>/g)) {
      const head = arm[0].split("=>")[0];
      for (const sm of head.matchAll(/"([a-z0-9_-]+)"/g)) {
        tags.add(sm[1]);
      }
    }
  }
  tags.add("slide-number");
  tags.add("slide-count");
  tags.add("m");
  tags.add("legend");
  tags.add("component");
  tags.add("template");

  // includes.rs
  tags.add("include");

  // tokenizer.rs VOID_TAGS
  const tokenizerSrc = readText("crates/presentlib-parse/src/html/tokenizer.rs");
  let inVoidTags = false;
  for (const line of tokenizerSrc.split("\n")) {
    if (line.includes("VOID_TAGS")) inVoidTags = true;
    if (inVoidTags) {
      const match = line.match(/"([a-z0-9_-]+)"/);
      if (match) tags.add(match[1]);
      if (line.includes("];")) inVoidTags = false;
    }
  }

  // mod.rs: deck
  tags.add("deck");

  return tags;
}

function extractRustCssProperties() {
  const props = new Set();

  const declarationFiles = [
    "layout.rs",
    "box_model.rs",
    "decoration.rs",
    "background.rs",
    "audio.rs",
    "border.rs",
    "text.rs",
    "smartart.rs",
  ];
  for (const file of declarationFiles) {
    const source = readText(`crates/presentlib-style/src/declarations/${file}`);
    for (const property of extractNameMatchArms(source)) props.add(property);
  }

  // The box model dispatches spacing properties by prefix and matches their suffixes separately.
  const boxModel = readText("crates/presentlib-style/src/declarations/box_model.rs");
  for (const match of boxModel.matchAll(/name\.strip_prefix\("(padding|margin)"\)/g)) {
    props.add(match[1]);
    for (const side of ["top", "right", "bottom", "left"]) {
      props.add(`${match[1]}-${side}`);
    }
    if (boxModel.includes('matches!(axis, "inline" | "block")')) {
      for (const axis of ["inline", "block"]) {
        props.add(`${match[1]}-${axis}`);
        for (const edge of ["start", "end"]) props.add(`${match[1]}-${axis}-${edge}`);
      }
    }
  }

  for (const property of extractNameMatchArms(
    readText("crates/presentlib-style/src/cascade.rs"),
  )) props.add(property);

  const animations = readText("crates/presentlib-style/src/animation.rs");
  for (const [, property] of animations.matchAll(/"(animation(?:-[a-z-]+)?)"/g)) {
    props.add(property);
  }

  // Border sides and longhands
  const sides = ["top", "right", "bottom", "left"];
  for (const s of sides) {
    props.add(`border-${s}`);
    props.add(`border-${s}-width`);
    props.add(`border-${s}-color`);
    props.add(`border-${s}-style`);
  }

  return props;
}

// ---------------------------------------------------------------------------
// 2. Parse Docs
// ---------------------------------------------------------------------------

function extractDocsTags() {
  const tags = new Map(); // tagName -> { description }
  const htmlRef = readText("docs/html-reference.md");

  // Element index table
  let inElementIndex = false;
  for (const line of htmlRef.split("\n")) {
    if (line.includes("## Element index")) {
      inElementIndex = true;
      continue;
    }
    if (inElementIndex && line.startsWith("## ")) {
      inElementIndex = false;
    }
    if (inElementIndex && line.startsWith("| `")) {
      const parts = line.split("|").map(p => p.trim());
      if (parts.length >= 3) {
        const desc = parts[2];
        const codeTokens = parts[1].matchAll(/`([a-z0-9_-]+)`/g);
        for (const token of codeTokens) {
          const name = token[1];
          if (name && name !== "any" && name !== "other" && name !== "tag") {
            tags.set(name, { description: desc });
          }
        }
      }
    }
  }

  // Document structure tags: <deck>, <zoom>, <slide>, <section>, <layout>, <slot>, <style>, <link>, <header>, <footer>, <notes>, <include>, <script>, <title>, <html>, <head>, <body>
  const docStructTags = [
    ["deck", "Root container defining presentation title, theme, size, and metadata"],
    ["zoom", "PowerPoint Zoom navigation object inside a slide"],
    ["slide", "Single presentation slide with layout mode and transitions"],
    ["section", "Slide group section for organization"],
    ["layout", "Reusable slide layout template definition"],
    ["slot", "Placement slot for slide content inside a layout"],
    ["style", "CSS stylesheet block applied to the presentation"],
    ["link", "External stylesheet or component link"],
    ["header", "Header content repeated at the top of every slide"],
    ["footer", "Footer content repeated at the bottom of every slide"],
    ["notes", "Speaker notes attached to a slide with rich text support"],
    ["include", "File inclusion directive for modular decks"],
    ["script", "Script block or external script reference"],
    ["title", "Presentation title inside document head"],
    ["html", "HTML document root element"],
    ["head", "HTML document metadata header"],
    ["body", "HTML document body container"],
  ];
  for (const [tag, desc] of docStructTags) {
    if (!tags.has(tag)) tags.set(tag, { description: desc });
  }

  // Inline tags: <b>, <strong>, <i>, <em>, <cite>, <var>, <u>, <ins>, <s>, <del>, <code>, <samp>, <kbd>, <small>, <abbr>, <q>, <time>, <wbr>, <mark>, <sup>, <sub>, <a>, <br>, <m>, <slide-number>, <slide-count>
  const inlineTags = [
    ["b", "Bold text run"],
    ["strong", "Strong/bold text run"],
    ["i", "Italic text run"],
    ["em", "Emphasized/italic text run"],
    ["cite", "Citation title / italic text"],
    ["var", "Mathematical or code variable"],
    ["u", "Underlined text run"],
    ["ins", "Inserted / underlined text run"],
    ["s", "Strikethrough text run"],
    ["del", "Deleted/strikethrough text run"],
    ["code", "Inline monospace code snippet or pre block content"],
    ["samp", "Inline monospace sample output"],
    ["kbd", "Inline monospace keyboard key badge"],
    ["small", "Scaled smaller inline text run"],
    ["abbr", "Abbreviation with optional title tooltip"],
    ["q", "Inline quotation wrapped in typographic quotes"],
    ["time", "Timestamp / date text"],
    ["wbr", "Zero-width optional line-break opportunity"],
    ["mark", "Highlighted text run with background tint"],
    ["sup", "Superscript text"],
    ["sub", "Subscript text"],
    ["a", "Hyperlink to URL or slide jump target (#slide-N)"],
    ["br", "Line / paragraph break"],
    ["m", "Inline LaTeX mathematical formula"],
    ["slide-number", "Dynamic current slide number field"],
    ["slide-count", "Dynamic total slide count field"],
    ["legend", "Caption legend inside a <fieldset> or chart"],
    ["component", "Reusable component template definition"],
    ["template", "Reusable static HTML template definition"],
  ];
  for (const [tag, desc] of inlineTags) {
    if (!tags.has(tag)) tags.set(tag, { description: desc });
  }

  // Lists: ul, ol, bullets, li
  const listTags = [
    ["ul", "Unordered bullet list container"],
    ["ol", "Ordered numbered list container"],
    ["bullets", "Bulleted list container"],
    ["li", "List item element"],
  ];
  for (const [tag, desc] of listTags) {
    if (!tags.has(tag)) tags.set(tag, { description: desc });
  }

  // Tables: table, caption, colgroup, col, thead, tbody, tfoot, tr, th, td, data-bar, sparkline
  const tableTags = [
    ["table", "Data table grid container"],
    ["caption", "Editable table caption text"],
    ["colgroup", "Table column width group"],
    ["col", "Table column width specification"],
    ["thead", "Table header group"],
    ["tbody", "Table body group"],
    ["tfoot", "Table footer group"],
    ["tr", "Table row container"],
    ["th", "Table header cell"],
    ["td", "Table data cell"],
    ["data-bar", "In-cell data bar visualization"],
    ["sparkline", "In-cell mini trend sparkline chart"],
  ];
  for (const [tag, desc] of tableTags) {
    if (!tags.has(tag)) tags.set(tag, { description: desc });
  }

  // Charts: chart, categories, series, trendline, axis, ref-line, legend, datalabels, data-labels, plot-area, error-bars, data-table, callout, item
  const chartTags = [
    ["chart", "Native PowerPoint OOXML chart visualization"],
    ["categories", "Chart category labels container"],
    ["series", "Chart data series definition"],
    ["trendline", "Trendline overlay for a chart series"],
    ["axis", "Chart coordinate axis configuration"],
    ["ref-line", "Reference target line across chart axis"],
    ["legend", "Chart legend display and positioning"],
    ["datalabels", "Chart data value labels settings"],
    ["data-labels", "Alias for datalabels"],
    ["plot-area", "Chart plot area position and size bounding box"],
    ["error-bars", "Series uncertainty error bars"],
    ["data-table", "Data table displayed below chart plot"],
    ["callout", "Annotated callout leader line and label on chart point"],
    ["item", "Child item for waterfall/funnel/treemap charts or SmartArt"],
  ];
  for (const [tag, desc] of chartTags) {
    if (!tags.has(tag)) tags.set(tag, { description: desc });
  }

  return tags;
}

function extractDocsCssProperties() {
  const props = new Map(); // propName -> { description }
  const cssRef = readText("docs/css-reference.md");

  let inProperties = false;
  for (const line of cssRef.split("\n")) {
    if (line.includes("## Properties") || line.includes("## SmartArt properties")) {
      inProperties = true;
      continue;
    }
    if (inProperties && line.startsWith("## Not supported")) {
      inProperties = false;
      continue;
    }
    if (inProperties && line.startsWith("| `")) {
      const parts = line.split("|").map(p => p.trim());
      if (parts.length >= 3) {
        const rawProp = parts[1];
        const rawValues = parts[2];
        const notes = parts[3] || "";

        // Extract all `property` code spans in the first column
        const codeMatches = rawProp.matchAll(/`([a-z0-9_-]+)`/g);
        for (const cm of codeMatches) {
          const propName = cm[1];
          if (!props.has(propName)) {
            props.set(propName, {
              description: notes || `CSS property ${propName}`,
            });
          }
        }
      }
    }
  }

  return props;
}

// ---------------------------------------------------------------------------
// 3. Known Tag Attributes and CSS Value Enums
// ---------------------------------------------------------------------------

const GLOBAL_PRESENTATIONAL_ATTRIBUTES = [
  { name: "id", description: "Unique element identifier for anchoring and selectors" },
  { name: "class", description: "Space-separated CSS class names" },
  { name: "style", description: "Inline CSS style declarations" },
  { name: "group", description: "Group children into a single PowerPoint group shape", values: ["true", "false"] },
  { name: "alt", description: "Accessible description for screen readers and reading order" },
  { name: "aria-label", description: "Accessible description alias for alt" },
  { name: "aria-hidden", description: "Exclude element from assistive reading order", values: ["true", "false"] },
  { name: "decorative", description: "Mark visual as decorative/non-informative", values: ["true", "false"] },
  { name: "hidden", description: "Hide element from layout, SVG, and PPTX export", values: ["true", "false"] },
  { name: "lang", description: "Language tag (e.g. en-US, ar-SA) emitted on OOXML text runs" },
  { name: "dir", description: "Text directionality", values: ["ltr", "rtl"] },
  { name: "title", description: "Tooltip text for links and abbreviations" },
  { name: "placeholder", description: "Layout placeholder target (title, subTitle, body, pic, tbl)" },
  { name: "animate", description: "Slide animation effect", values: ["appear", "fade", "fly-in", "fly_in", "fly", "wipe", "zoom", "float-in", "split", "fade-out", "disappear", "pulse", "grow"] },
  { name: "animate-trigger", description: "Animation trigger timing", values: ["on-click", "click", "with-previous", "with", "after-previous", "after"] },
  { name: "animate-delay", description: "Animation delay in milliseconds (e.g. 200ms)" },
  { name: "animate-dir", description: "Animation direction", values: ["left", "right", "up", "down"] },
  { name: "animate-order", description: "Explicit animation sequence order integer" },
  { name: "animate-sequence", description: "JSON array of ordered PowerPoint animation steps" },
  { name: "animate-duration", description: "Animation duration in milliseconds" },
  { name: "width", description: "Element width (length, %, or auto)" },
  { name: "height", description: "Element height (length, %, or auto)" },
  { name: "flex", description: "Flex grow factor shorthand integer" },
  { name: "gap", description: "Spacing gap between child items" },
  { name: "row-gap", description: "Row spacing gap" },
  { name: "column-gap", description: "Column spacing gap" },
  { name: "padding", description: "Internal padding" },
  { name: "margin", description: "External margin" },
  { name: "align", description: "Cross-axis alignment", values: ["start", "center", "end", "stretch", "baseline"] },
  { name: "align-items", description: "Cross-axis alignment", values: ["start", "center", "end", "stretch", "baseline"] },
  { name: "justify", description: "Main-axis alignment", values: ["start", "center", "end", "space-between", "space-around", "space-evenly"] },
  { name: "justify-content", description: "Main-axis alignment", values: ["start", "center", "end", "space-between", "space-around", "space-evenly"] },
  { name: "align-self", description: "Self alignment on cross-axis", values: ["start", "center", "end", "stretch", "baseline"] },
  { name: "bg", description: "Background fill colour, gradient, or token" },
  { name: "background", description: "Background fill colour, gradient, or token" },
  { name: "fill", description: "Background fill colour alias" },
  { name: "color", description: "Foreground text / stroke colour" },
  { name: "size", description: "Font size length (e.g. 18pt)" },
  { name: "font-size", description: "Font size length" },
  { name: "weight", description: "Font weight", values: ["light", "normal", "regular", "medium", "semibold", "bold", "300", "400", "500", "600", "700", "800", "900"] },
  { name: "font-weight", description: "Font weight", values: ["light", "normal", "regular", "medium", "semibold", "bold", "300", "400", "500", "600", "700", "800", "900"] },
  { name: "font", description: "Font family name or theme font token", values: ["heading", "body", "mono"] },
  { name: "font-family", description: "Font family name or theme font token", values: ["heading", "body", "mono"] },
  { name: "text-align", description: "Horizontal text alignment", values: ["left", "start", "center", "right", "end", "justify"] },
  { name: "valign", description: "Vertical alignment", values: ["top", "middle", "center", "bottom"] },
  { name: "vertical-align", description: "Vertical alignment", values: ["top", "middle", "center", "bottom"] },
  { name: "radius", description: "Corner border radius" },
  { name: "border-radius", description: "Corner border radius" },
  { name: "border", description: "Border shorthand (width style color)" },
  { name: "border-color", description: "Border line colour" },
  { name: "line", description: "Border line colour alias" },
  { name: "border-width", description: "Border line thickness" },
  { name: "line-width", description: "Border line thickness alias" },
  { name: "opacity", description: "Opacity between 0 and 1" },
  { name: "span", description: "Grid column span count" },
  { name: "x", description: "Absolute left coordinate (switches position to absolute)" },
  { name: "left", description: "Absolute left coordinate" },
  { name: "y", description: "Absolute top coordinate (switches position to absolute)" },
  { name: "top", description: "Absolute top coordinate" },
  { name: "morph-id", description: "Match the same editable object on adjacent slides" },
];

const transitionCatalog = readFileSync(resolve(repoRoot, "crates/presentlib-ir/src/transition.rs"), "utf8");

function transitionValues(type) {
  const [, definition] = transitionCatalog.split(new RegExp(`named_enum!\\(\\s*${type},`));
  if (!definition) throw new Error(`Missing ${type} in transition catalog`);
  return [...definition.split(");")[0].matchAll(/=> "([^"]+)"/g)].map((match) => match[1]);
}

const TRANSITION_ATTRIBUTES = [
  { name: "transition", description: "Slide transition effect", values: ["none", ...transitionValues("TransitionKind")] },
  { name: "transition-dir", description: "Transition direction", values: transitionValues("TransitionDirection") },
  { name: "transition-direction", description: "Alias of transition-dir", values: transitionValues("TransitionDirection") },
  { name: "transition-option", description: "Effect-specific option", values: transitionValues("TransitionOption") },
  { name: "transition-duration", description: "Exact duration in milliseconds or seconds" },
  { name: "transition-speed", description: "Legacy PowerPoint speed", values: transitionValues("TransitionSpeed") },
  { name: "advance-on-click", description: "Advance on a stage click", values: ["true", "false"] },
  { name: "advance-after", description: "Time before automatic advance or none", values: ["none"] },
];

const SPECIFIC_TAG_ATTRIBUTES = {
  deck: [
    { name: "title", description: "Presentation title" },
    { name: "theme", description: "Presentation theme palette", values: ["default", "plex", "dark"] },
    { name: "size", description: "Slide canvas aspect ratio or size in pt", values: ["16:9", "4:3", "960x540", "1280x720"] },
    { name: "author", description: "Document author metadata" },
    { name: "subject", description: "Document subject metadata" },
    { name: "company", description: "Document company metadata" },
    { name: "description", description: "Document description metadata" },
    { name: "keywords", description: "Document keywords metadata" },
    { name: "template", description: "Path to corporate .pptx or .potx template" },
    ...TRANSITION_ATTRIBUTES,
  ],
  slide: [
    { name: "name", description: "Slide identifier name" },
    { name: "notes", description: "Speaker notes text" },
    { name: "layout", description: "Layout container mode or template name", values: ["column", "row", "grid", "stack"] },
    { name: "columns", description: "Grid column track definition when layout='grid'" },
    ...TRANSITION_ATTRIBUTES,
    { name: "transition-sound", description: "Local PCM WAV cue played as the slide enters", values: ["none"] },
    { name: "background-audio", description: "Local MP3, PCM WAV, or AAC M4A background track", values: ["none"] },
    { name: "background-audio-slides", description: "Slide count including this slide, or end", values: ["end"] },
    { name: "background-audio-loop", description: "Repeat the track within its slide range", values: ["true", "false"] },
    { name: "no-header", description: "Suppress deck header on this slide", values: ["true", "false"] },
    { name: "no-footer", description: "Suppress deck footer on this slide", values: ["true", "false"] },
    { name: "no-master", description: "Suppress both header and footer", values: ["true", "false"] },
    { name: "src", description: "External slide file path" },
    { name: "pptx", description: "Reused slide PowerPoint file source path" },
    { name: "slide-number", description: "Reused slide number index (1-based)" },
    { name: "preview", description: "Preview image for reused slide" },
  ],
  zoom: [
    { name: "target", description: "Target slide name, number, or section:Name" },
    { name: "type", description: "Zoom navigation type", values: ["slide", "section", "summary"] },
    { name: "no-return-to-zoom", description: "Disable automatic return on click", values: ["true", "false"] },
  ],
  section: [
    { name: "name", description: "Section name" },
    { name: "title", description: "Section title alias" },
  ],
  "custom-show": [
    { name: "name", description: "Unique PowerPoint custom show name" },
    { name: "slides", description: "Slide names or physical slide numbers in playback order" },
  ],
  grid: [
    { name: "columns", description: "Number of columns or track weights (e.g. '3' or '1fr 2fr 1fr')" },
  ],
  shape: [
    { name: "kind", description: "Shape geometry kind", values: ["rect", "rounded", "ellipse", "circle", "stadium", "cylinder", "chevron", "pentagon", "arrow", "triangle", "diamond", "line", "brace-left", "brace-right", "brace-up", "brace-down"] },
    { name: "shape", description: "Alias for kind", values: ["rect", "rounded", "ellipse", "circle", "stadium", "cylinder", "chevron", "pentagon", "arrow", "triangle", "diamond", "line", "brace-left", "brace-right", "brace-up", "brace-down"] },
  ],
  img: [
    { name: "src", description: "Image file path relative to deck" },
    { name: "fit", description: "Image scaling fit mode", values: ["contain", "cover", "stretch"] },
    { name: "crop", description: "Image crop rectangle (top, right, bottom, left)" },
  ],
  image: [
    { name: "src", description: "Image file path relative to deck" },
    { name: "fit", description: "Image scaling fit mode", values: ["contain", "cover", "stretch"] },
    { name: "crop", description: "Image crop rectangle (top, right, bottom, left)" },
  ],
  model3d: [
    { name: "src", description: "Local binary glTF 2.0 (.glb) model file path" },
    { name: "poster", description: "Local PNG used for the preview and PowerPoint fallback" },
    { name: "pitch", description: "Rotation about X in degrees (-360 to 360)" },
    { name: "yaw", description: "Rotation about Y in degrees (-360 to 360)" },
    { name: "roll", description: "Rotation about Z in degrees (-360 to 360)" },
    { name: "native-view", description: "Recovered PowerPoint camera view as JSON" },
  ],
  icon: [
    { name: "name", description: "Lucide icon name (e.g. rocket, check-circle)" },
    { name: "stroke-width", description: "Icon stroke width in pt (default 2)" },
  ],
  video: [
    { name: "src", description: "Video media file path" },
    { name: "poster", description: "Cover image preview path" },
    { name: "autoplay", description: "Autoplay video on slide view", values: ["true", "false"] },
    { name: "loop", description: "Loop video playback", values: ["true", "false"] },
    { name: "muted", description: "Mute video audio", values: ["true", "false"] },
  ],
  track: [
    { name: "src", description: "Local WebVTT captions or subtitles file path" },
    { name: "label", description: "Display name for the caption or subtitle track" },
    { name: "kind", description: "Caption track type", values: ["captions", "subtitles"] },
    { name: "srclang", description: "Language tag for the track (e.g. en or fr-CA)" },
    { name: "default", description: "Select this track by default", values: ["true", "false"] },
  ],
  audio: [
    { name: "src", description: "Audio media file path" },
    { name: "autoplay", description: "Autoplay audio on slide view", values: ["true", "false"] },
    { name: "loop", description: "Loop audio playback", values: ["true", "false"] },
    { name: "muted", description: "Mute audio output", values: ["true", "false"] },
  ],
  connector: [
    { name: "from", description: "Source element ID (e.g. #box1)" },
    { name: "to", description: "Target element ID (e.g. #box2)" },
    { name: "from-anchor", description: "Connection anchor on source", values: ["top", "right", "bottom", "left", "center"] },
    { name: "to-anchor", description: "Connection anchor on target", values: ["top", "right", "bottom", "left", "center"] },
    { name: "routing", description: "Routing curve style", values: ["straight", "elbow", "bent", "curved"] },
    { name: "arrow", description: "Arrowheads position", values: ["end", "start", "both", "none"] },
    { name: "dashed", description: "Dashed line style", values: ["true", "false"] },
    { name: "label", description: "Connector midpoint text label" },
    { name: "x1", description: "Explicit starting X coordinate in pt" },
    { name: "y1", description: "Explicit starting Y coordinate in pt" },
    { name: "x2", description: "Explicit ending X coordinate in pt" },
    { name: "y2", description: "Explicit ending Y coordinate in pt" },
  ],
  hr: [
    { name: "orientation", description: "Divider orientation", values: ["horizontal", "vertical"] },
    { name: "vertical", description: "Shorthand for vertical orientation", values: ["true", "false"] },
    { name: "thickness", description: "Line thickness in pt (default 1pt)" },
  ],
  divider: [
    { name: "orientation", description: "Divider orientation", values: ["horizontal", "vertical"] },
    { name: "vertical", description: "Shorthand for vertical orientation", values: ["true", "false"] },
    { name: "thickness", description: "Line thickness in pt (default 1pt)" },
  ],
  codeblock: [
    { name: "lang", description: "Programming language for syntax highlighting", values: ["rust", "python", "javascript", "typescript", "html", "css", "json", "bash", "sql", "yaml", "toml", "go", "c", "cpp", "java"] },
    { name: "language", description: "Alias for lang" },
    { name: "title", description: "Header bar label (e.g. filename)" },
    { name: "line-numbers", description: "Display line numbers gutter", values: ["true", "false"] },
    { name: "highlight", description: "Comma-separated lines or ranges to highlight (e.g. '2,4-6')" },
    { name: "theme", description: "Syntax theme override", values: ["light", "dark"] },
  ],
  pre: [
    { name: "lang", description: "Language for syntax highlighting" },
    { name: "title", description: "Header bar title" },
    { name: "line-numbers", description: "Display line numbers", values: ["true", "false"] },
    { name: "highlight", description: "Highlight line numbers or ranges" },
  ],
  ul: [
    { name: "marker", description: "Bullet marker style", values: ["bullet", "number", "numbered", "dash", "none"] },
    { name: "indent", description: "Bullet indent spacing" },
    { name: "item-gap", description: "Spacing gap between list items" },
    { name: "smartart", description: "Convert list to SmartArt diagram layout" },
  ],
  ol: [
    { name: "marker", description: "Marker style", values: ["number", "bullet", "dash", "none"] },
    { name: "type", description: "Ordered list numbering style", values: ["1", "a", "A", "i", "I"] },
    { name: "start", description: "Starting item number" },
    { name: "reversed", description: "Reverse item numbering", values: ["true", "false"] },
    { name: "indent", description: "Indent spacing" },
    { name: "item-gap", description: "Gap between list items" },
    { name: "smartart", description: "Convert list to SmartArt diagram layout" },
  ],
  li: [
    { name: "value", description: "Explicit numeric value override inside an ordered list" },
  ],
  bullets: [
    { name: "marker", description: "Bullet marker style", values: ["bullet", "number", "dash", "none"] },
    { name: "indent", description: "Indent spacing" },
    { name: "item-gap", description: "Item gap" },
  ],
  table: [
    { name: "borders", description: "Table border style", values: ["horizontal", "all", "none"] },
    { name: "header-fill", description: "Header row fill colour or theme token" },
    { name: "zebra", description: "Alternating row striped background", values: ["true", "false"] },
    { name: "col-widths", description: "Comma-separated column widths or 'auto'" },
  ],
  th: [
    { name: "colspan", description: "Number of columns to span" },
    { name: "rowspan", description: "Number of rows to span" },
  ],
  td: [
    { name: "colspan", description: "Number of columns to span" },
    { name: "rowspan", description: "Number of rows to span" },
  ],
  "data-bar": [
    { name: "value", description: "Current numeric value" },
    { name: "min", description: "Minimum range value (default 0)" },
    { name: "max", description: "Maximum range value (default 1)" },
    { name: "track", description: "Background track colour" },
  ],
  sparkline: [
    { name: "values", description: "Comma-separated numbers" },
    { name: "stroke-width", description: "Line width in pt" },
  ],
  chart: [
    { name: "kind", description: "Chart visualization type", values: ["column", "bar", "stacked_column", "stacked-column", "stacked_bar", "stacked-bar", "stacked_column_100", "stacked-column-100", "stacked_bar_100", "stacked-bar-100", "line", "area", "stacked_area", "stacked-area", "pie", "doughnut", "donut", "scatter", "bubble", "radar", "combo", "waterfall", "funnel", "treemap", "histogram", "box-whisker", "sunburst"] },
    { name: "bin-width", description: "Positive bin width for a native histogram" },
    { name: "quartile-method", description: "Quartile calculation for a native box-and-whisker chart", values: ["inclusive", "exclusive"] },
    { name: "chart-type", description: "Alias for kind" },
    { name: "title", description: "Chart title header" },
    { name: "categories", description: "Comma-separated category labels" },
    { name: "labels", description: "Alias for categories" },
    { name: "colors", description: "Comma-separated theme colour tokens or hex values" },
    { name: "values", description: "Shorthand comma-separated values for single series" },
    { name: "show-legend", description: "Toggle legend visibility", values: ["true", "false"] },
    { name: "show-values", description: "Show data value labels", values: ["true", "false"] },
    { name: "show-percent", description: "Show percentage on data labels", values: ["true", "false"] },
    { name: "label-color", description: "Data label text colour" },
    { name: "format", description: "Number formatting string" },
    { name: "hole", description: "Doughnut inner hole percentage (10 to 90)" },
    { name: "gap-width", description: "Bar/column gap width percentage" },
    { name: "first-angle", description: "Pie/doughnut starting rotation angle" },
  ],
  series: [
    { name: "name", description: "Series legend name" },
    { name: "color", description: "Series fill or stroke colour" },
    { name: "values", description: "Comma-separated data point numbers" },
    { name: "kind", description: "Series chart type in combo charts", values: ["column", "line", "area"] },
    { name: "axis", description: "Y-axis assignment", values: ["left", "right", "secondary", "y2"] },
    { name: "x", description: "X-values for scatter and bubble charts" },
    { name: "sizes", description: "Bubble size values for bubble charts" },
    { name: "show-values", description: "Show value labels on this series", values: ["true", "false"] },
    { name: "label-points", description: "0-based point indices to label" },
    { name: "label-color", description: "Label text colour" },
    { name: "format", description: "Number format" },
    { name: "marker", description: "Point marker symbol for line/combo series", values: ["none", "circle", "square", "diamond", "triangle", "auto"] },
  ],
  trendline: [
    { name: "type", description: "Trendline regression model", values: ["linear", "exponential", "logarithmic", "polynomial", "power", "moving-average"] },
    { name: "order", description: "Polynomial degree order (2-6)" },
    { name: "period", description: "Moving average period window" },
    { name: "color", description: "Trendline stroke colour" },
    { name: "dashed", description: "Dashed line pattern", values: ["true", "false"] },
    { name: "label", description: "Custom trendline label" },
    { name: "display-eq", description: "Display equation formula on chart", values: ["true", "false"] },
    { name: "display-r2", description: "Display R-squared value on chart", values: ["true", "false"] },
  ],
  axis: [
    { name: "pos", description: "Axis position", values: ["left", "bottom", "x", "top", "right"] },
    { name: "title", description: "Axis title label" },
    { name: "visible", description: "Axis visibility", values: ["true", "false"] },
    { name: "gridlines", description: "Major gridlines visibility", values: ["true", "false"] },
    { name: "major-gridlines", description: "Major gridlines visibility", values: ["true", "false"] },
    { name: "minor-gridlines", description: "Minor gridlines visibility", values: ["true", "false"] },
    { name: "min", description: "Axis minimum value" },
    { name: "max", description: "Axis maximum value" },
    { name: "major-interval", description: "Explicit major tick/gridline interval" },
    { name: "minor-interval", description: "Explicit minor tick/gridline interval" },
    { name: "tick-direction", description: "Major tick mark direction", values: ["none", "inside", "outside", "cross"] },
    { name: "minor-tick-direction", description: "Minor tick mark direction", values: ["none", "inside", "outside", "cross"] },
    { name: "autoscale", description: "Axis scaling mode in PowerPoint", values: ["locked", "auto"] },
    { name: "scale", description: "Axis scale mode", values: ["linear", "log", "logarithmic"] },
    { name: "log-base", description: "Logarithmic scale base number" },
    { name: "gridline-color", description: "Major gridline colour" },
    { name: "gridline-width", description: "Major gridline width in pt" },
    { name: "gridline-dash", description: "Major gridline dash style", values: ["solid", "dashed", "dotted"] },
  ],
  "ref-line": [
    { name: "axis", description: "Reference axis", values: ["left", "bottom", "x"] },
    { name: "value", description: "Numeric position value for reference line" },
    { name: "label", description: "Reference line text label" },
    { name: "color", description: "Line colour" },
    { name: "dashed", description: "Dashed line style", values: ["true", "false"] },
  ],
  legend: [
    { name: "visible", description: "Legend visibility", values: ["true", "false"] },
    { name: "pos", description: "Legend placement position", values: ["bottom", "top", "left", "right"] },
  ],
  datalabels: [
    { name: "visible", description: "Labels visibility", values: ["true", "false"] },
    { name: "color", description: "Label text colour" },
    { name: "show-percent", description: "Show percentage values", values: ["true", "false"] },
    { name: "format", description: "Number format" },
  ],
  "data-labels": [
    { name: "visible", description: "Labels visibility", values: ["true", "false"] },
    { name: "color", description: "Label text colour" },
    { name: "show-percent", description: "Show percentage values", values: ["true", "false"] },
    { name: "format", description: "Number format" },
  ],
  "plot-area": [
    { name: "x", description: "Plot area left fraction (0 to 1)" },
    { name: "y", description: "Plot area top fraction (0 to 1)" },
    { name: "w", description: "Plot area width fraction (0 to 1)" },
    { name: "h", description: "Plot area height fraction (0 to 1)" },
  ],
  "error-bars": [
    { name: "type", description: "Error bars calculation type", values: ["fixed", "percentage", "custom"] },
    { name: "value", description: "Error amount" },
    { name: "plus", description: "Custom plus error offsets" },
    { name: "minus", description: "Custom minus error offsets" },
    { name: "direction", description: "Direction", values: ["both", "plus"] },
  ],
  "data-table": [
    { name: "visible", description: "Show data table under chart", values: ["true", "false"] },
  ],
  callout: [
    { name: "series", description: "Target series index (0-based)" },
    { name: "point", description: "Target point index (0-based)" },
    { name: "dx", description: "Horizontal callout leader offset in pt (e.g. 16pt)" },
    { name: "dy", description: "Vertical callout leader offset in pt (e.g. -20pt)" },
  ],
  smartart: [
    { name: "type", description: "SmartArt layout structure", values: [
      "chevron", "chevron-process", "basic-chevron", "basic-chevron-process",
      "arrow-process", "process", "basic-process", "flow",
      "steps", "stepped-process", "step-process",
      "timeline", "basic-timeline", "circle-timeline",
      "horizontal-list", "h-list", "horizontal-bullet-list",
      "vertical-list", "v-list", "list", "vertical-box-list",
      "accent-list", "vertical-accent-list", "accent",
      "org-chart", "orgchart", "org", "hierarchy", "tree",
      "horizontal-hierarchy", "h-hierarchy", "horizontal-org-chart",
      "cycle", "basic-cycle", "ring", "loop",
      "radial", "radial-cycle", "hub", "hub-and-spoke",
      "matrix", "basic-matrix", "quadrant", "grid-matrix", "2x2",
      "titled-matrix", "axis-matrix", "quadrant-matrix",
      "pyramid", "basic-pyramid",
      "inverted-pyramid", "reverse-pyramid",
      "funnel", "basic-funnel",
      "venn", "basic-venn", "overlap",
      "converging", "converging-arrows", "relationship",
      "target", "basic-target", "concentric", "bullseye",
      "equation", "basic-equation", "formula",
      "picture-strips", "picture-strip", "photo-strips",
      "captioned-pictures", "picture-grid", "photo-cards", "pictures",
      "picture-accent", "picture-accent-list", "avatar-list"
    ] },
    { name: "quick-style", description: "Visual styling preset", values: ["flat", "subtle", "elevated", "outline", "gradient"] },
    { name: "preset", description: "Alias for quick-style", values: ["flat", "subtle", "elevated", "outline", "gradient"] },
    { name: "color-scheme", description: "Color palette distribution scheme", values: ["colorful", "monochrome", "accent-gradient", "dark-outline"] },
    { name: "scheme", description: "Alias for color-scheme", values: ["colorful", "monochrome", "accent-gradient", "dark-outline"] },
    { name: "colors", description: "Comma-separated theme color tokens or hex codes" },
    { name: "direction", description: "Diagram layout flow direction", values: ["ltr", "rtl"] },
    { name: "gap", description: "Spacing between SmartArt shapes in pt" },
    { name: "x-axis", description: "Top X-axis header label for titled-matrix" },
    { name: "x-axis-labels", description: "Pair of column labels separated by a vertical bar for titled-matrix" },
    { name: "y-axis-labels", description: "Pair of row labels separated by a vertical bar for titled-matrix" },
    { name: "top-label", description: "Alias for x-axis" },
    { name: "y-axis", description: "Left Y-axis header label for titled-matrix" },
    { name: "left-label", description: "Alias for y-axis" },
  ],
  item: [
    { name: "title", description: "Item title or label heading" },
    { name: "label", description: "Alias for title" },
    { name: "role", description: "Item hierarchy role", values: ["node", "assistant"] },
    { name: "assistant", description: "Shorthand for role='assistant'", values: ["true", "false"] },
    { name: "img", description: "Picture image URL for photo layouts" },
    { name: "image", description: "Alias for img" },
    { name: "src", description: "Image source path alias" },
    { name: "href", description: "Hyperlink URL for this item" },
    { name: "value", description: "Numeric value for a ChartEx entry, observation, or hierarchy leaf" },
    { name: "total", description: "Mark waterfall entry as total/subtotal summary bar", values: ["true", "false"] },
    { name: "path", description: "Treemap or sunburst hierarchy path (e.g. 'Group/Item')" },
  ],
  a: [
    { name: "href", description: "Target hyperlink URL or internal slide anchor (#slide-3 or #Slide Name)" },
  ],
  link: [
    { name: "rel", description: "Relationship type", values: ["stylesheet", "component"] },
    { name: "href", description: "Target resource URL / path" },
  ],
  include: [
    { name: "src", description: "Relative file path to include" },
  ],
  script: [
    { name: "src", description: "Script file path" },
  ],
  progress: [
    { name: "value", description: "Current progress value" },
    { name: "max", description: "Maximum progress value (default 1)" },
  ],
  meter: [
    { name: "value", description: "Current gauge value" },
    { name: "min", description: "Minimum range bound" },
    { name: "max", description: "Maximum range bound" },
    { name: "low", description: "Low threshold" },
    { name: "high", description: "High threshold" },
    { name: "optimum", description: "Optimum target value" },
  ],
  input: [
    { name: "type", description: "Input type (checkbox compiles to editable shapes)", values: ["checkbox"] },
    { name: "checked", description: "Checked state for checkbox", values: ["true", "false"] },
    { name: "label", description: "Optional inline label text" },
  ],
  source: [
    { name: "srcset", description: "Candidate image path inside <picture>" },
    { name: "type", description: "MIME type", values: ["image/svg+xml", "image/png", "image/jpeg", "image/webp"] },
  ],
  svg: [
    { name: "viewBox", description: "SVG viewport coordinate box ('min-x min-y width height')" },
    { name: "xmlns", description: "XML namespace URL (http://www.w3.org/2000/svg)" },
  ],
};

const VOID_TAG_NAMES = new Set([
  "img",
  "image",
  "track",
  "hr",
  "divider",
  "br",
  "link",
  "meta",
  "spacer",
  "input",
  "source",
  "wbr",
  "include",
  "slide-number",
  "slide-count",
  "connector",
  "ref-line",
  "trendline",
  "icon",
  "data-bar",
  "sparkline",
]);

const CSS_PROPERTY_ENUMS = {
  display: ["flex", "grid", "stack", "block", "none"],
  "flex-direction": ["row", "column"],
  "flex-wrap": ["wrap", "nowrap"],
  "align-items": ["start", "flex-start", "center", "end", "flex-end", "stretch", "baseline"],
  "align-self": ["start", "flex-start", "center", "end", "flex-end", "stretch", "baseline"],
  "justify-content": ["start", "flex-start", "center", "end", "flex-end", "space-between", "space-around", "space-evenly"],
  position: ["relative", "absolute"],
  "background-size": ["cover", "contain", "stretch"],
  "border-style": ["solid", "dashed", "dotted", "none"],
  "border-top-style": ["solid", "dashed", "dotted", "none"],
  "border-right-style": ["solid", "dashed", "dotted", "none"],
  "border-bottom-style": ["solid", "dashed", "dotted", "none"],
  "border-left-style": ["solid", "dashed", "dotted", "none"],
  "font-weight": ["light", "normal", "regular", "medium", "semibold", "bold", "300", "400", "500", "600", "700", "800", "900"],
  "font-style": ["italic", "normal"],
  "text-align": ["left", "start", "center", "right", "end", "justify"],
  "vertical-align": ["top", "middle", "center", "bottom"],
  "text-transform": ["none", "uppercase", "lowercase", "capitalize"],
  "text-decoration": ["none", "underline", "line-through"],
  direction: ["ltr", "rtl"],
  "list-style-type": ["none", "disc", "dash", "decimal", "lower-alpha", "upper-alpha", "lower-roman", "upper-roman"],
  "list-style": ["none", "disc", "dash", "decimal", "lower-alpha", "upper-alpha", "lower-roman", "upper-roman"],
  "caption-side": ["top", "bottom"],
  "gridline-dash": ["solid", "dashed", "dotted"],
  "minor-gridline-dash": ["solid", "dashed", "dotted"],
  smartart: [
    "chevron", "arrow-process", "steps", "timeline", "horizontal-list",
    "vertical-list", "accent-list", "org-chart", "horizontal-hierarchy",
    "cycle", "radial", "matrix", "titled-matrix", "pyramid", "inverted-pyramid",
    "funnel", "venn", "converging", "target", "equation", "picture-strips",
    "captioned-pictures", "picture-accent", "none"
  ],
  "smartart-layout": [
    "chevron", "arrow-process", "steps", "timeline", "horizontal-list",
    "vertical-list", "accent-list", "org-chart", "horizontal-hierarchy",
    "cycle", "radial", "matrix", "titled-matrix", "pyramid", "inverted-pyramid",
    "funnel", "venn", "converging", "target", "equation", "picture-strips",
    "captioned-pictures", "picture-accent", "none"
  ],
  "-presentlib-smartart": [
    "chevron", "arrow-process", "steps", "timeline", "horizontal-list",
    "vertical-list", "accent-list", "org-chart", "horizontal-hierarchy",
    "cycle", "radial", "matrix", "titled-matrix", "pyramid", "inverted-pyramid",
    "funnel", "venn", "converging", "target", "equation", "picture-strips",
    "captioned-pictures", "picture-accent", "none"
  ],
  "smartart-style": ["flat", "subtle", "elevated", "outline", "gradient"],
  "smartart-quick-style": ["flat", "subtle", "elevated", "outline", "gradient"],
  "-presentlib-smartart-style": ["flat", "subtle", "elevated", "outline", "gradient"],
  "smartart-colors": ["colorful", "monochrome", "accent-gradient", "dark-outline"],
  "smartart-color-scheme": ["colorful", "monochrome", "accent-gradient", "dark-outline"],
  "-presentlib-smartart-colors": ["colorful", "monochrome", "accent-gradient", "dark-outline"],
};

const CSS_PROPERTY_UNITS = {
  width: ["pt", "px", "in", "cm", "mm", "%"],
  height: ["pt", "px", "in", "cm", "mm", "%"],
  "min-width": ["pt", "px", "in", "cm", "mm", "%"],
  "max-width": ["pt", "px", "in", "cm", "mm", "%"],
  "min-height": ["pt", "px", "in", "cm", "mm", "%"],
  "max-height": ["pt", "px", "in", "cm", "mm", "%"],
  gap: ["pt", "px", "in", "cm", "mm"],
  "row-gap": ["pt", "px", "in", "cm", "mm"],
  "column-gap": ["pt", "px", "in", "cm", "mm"],
  padding: ["pt", "px", "in", "cm", "mm"],
  "padding-top": ["pt", "px", "in", "cm", "mm"],
  "padding-right": ["pt", "px", "in", "cm", "mm"],
  "padding-bottom": ["pt", "px", "in", "cm", "mm"],
  "padding-left": ["pt", "px", "in", "cm", "mm"],
  margin: ["pt", "px", "in", "cm", "mm"],
  "margin-top": ["pt", "px", "in", "cm", "mm"],
  "margin-right": ["pt", "px", "in", "cm", "mm"],
  "margin-bottom": ["pt", "px", "in", "cm", "mm"],
  "margin-left": ["pt", "px", "in", "cm", "mm"],
  top: ["pt", "px", "in", "cm", "mm", "%"],
  right: ["pt", "px", "in", "cm", "mm", "%"],
  bottom: ["pt", "px", "in", "cm", "mm", "%"],
  left: ["pt", "px", "in", "cm", "mm", "%"],
  "border-width": ["pt", "px", "in", "cm", "mm"],
  "border-top-width": ["pt", "px", "in", "cm", "mm"],
  "border-right-width": ["pt", "px", "in", "cm", "mm"],
  "border-bottom-width": ["pt", "px", "in", "cm", "mm"],
  "border-left-width": ["pt", "px", "in", "cm", "mm"],
  "border-radius": ["pt", "px", "in", "cm", "mm"],
  "font-size": ["pt", "px", "in", "cm", "mm"],
  "letter-spacing": ["pt", "px", "in", "cm", "mm"],
  transform: ["deg"],
  "grid-template-columns": ["fr", "pt", "px", "%"],
};

const THEME_COLORS = [
  "primary",
  "primary_light",
  "primary-light",
  "purple",
  "navy",
  "teal",
  "green",
  "red",
  "orange",
  "neutral",
  "text",
  "muted",
  "subtle",
  "border",
  "surface",
  "background",
  "bg",
  "white",
  "black",
  "gray",
  "grey",
  "transparent",
  "none",
].sort();

const THEME_FONTS = [
  "heading",
  "body",
  "mono",
  "Helvetica Neue",
  "IBM Plex Sans",
  "Menlo",
  "sans-serif",
  "serif",
  "monospace",
].sort();

const CSS_FUNCTIONS = [
  "var",
  "rgb",
  "rgba",
  "linear-gradient",
  "radial-gradient",
  "url",
  "rotate",
  "repeat",
  "minmax",
].sort();

// ---------------------------------------------------------------------------
// 4. Cross-check and validation
// ---------------------------------------------------------------------------

function runCrossCheck(docsTags, rustTags, docsProps, rustProps, overrides) {
  const errors = [];

  const docOnlyAllowed = new Set(overrides.docOnlyTags || []);
  const rustOnlyAllowed = new Set(overrides.rustOnlyTags || []);
  const docOnlyPropsAllowed = new Set(overrides.docOnlyCssProperties || []);
  const rustOnlyPropsAllowed = new Set(overrides.rustOnlyCssProperties || []);

  // Check tags
  for (const tag of docsTags.keys()) {
    if (!rustTags.has(tag) && !docOnlyAllowed.has(tag)) {
      errors.push(`Tag '<${tag}>' is present in docs tables but missing from Rust compiler sources.`);
    }
  }

  for (const tag of rustTags) {
    if (!docsTags.has(tag) && !rustOnlyAllowed.has(tag)) {
      errors.push(`Tag '<${tag}>' is present in Rust compiler source but missing from docs tables.`);
    }
  }

  // Check CSS properties
  for (const prop of docsProps.keys()) {
    if (!rustProps.has(prop) && !docOnlyPropsAllowed.has(prop)) {
      errors.push(`CSS property '${prop}' is present in docs tables but missing from Rust style declarations.`);
    }
  }

  for (const prop of rustProps) {
    if (!docsProps.has(prop) && !rustOnlyPropsAllowed.has(prop)) {
      errors.push(`CSS property '${prop}' is present in Rust style declarations but missing from docs tables.`);
    }
  }

  return errors;
}

// ---------------------------------------------------------------------------
// 5. Build Generated Metadata Structure
// ---------------------------------------------------------------------------

function buildMetadata(docsTags, rustTags, docsProps, rustProps) {
  // Combine all valid tags
  const allTagNames = new Set([...docsTags.keys(), ...rustTags]);
  const tagsList = [];

  for (const tagName of [...allTagNames].sort()) {
    const docInfo = docsTags.get(tagName) || { description: `Presentlib <${tagName}> element` };
    const specificAttrs = SPECIFIC_TAG_ATTRIBUTES[tagName] || [];

    // Global attributes apply to slide nodes and layout elements
    const isGlobalApplicable = !["deck", "style", "link", "include", "script", "title", "html", "head", "body", "categories", "axis", "ref-line", "legend", "datalabels", "data-labels", "plot-area", "error-bars", "data-table", "callout", "trendline"].includes(tagName);

    const attrMap = new Map();

    if (isGlobalApplicable) {
      for (const ga of GLOBAL_PRESENTATIONAL_ATTRIBUTES) {
        attrMap.set(ga.name, { ...ga });
      }
    }

    for (const sa of specificAttrs) {
      attrMap.set(sa.name, { ...sa });
    }

    const attributes = [...attrMap.values()].sort((a, b) => a.name.localeCompare(b.name));
    const selfClosing = VOID_TAG_NAMES.has(tagName);

    tagsList.push({
      name: tagName,
      description: docInfo.description,
      attributes,
      ...(selfClosing ? { selfClosing: true } : {}),
    });
  }

  // Combine CSS properties
  const animationPresets = JSON.parse(readText("crates/presentlib-ir/src/animation/catalog.json")).presets;
  const animationNames = [...new Set([
    "none", "pptx-motion-path-custom",
    ...animationPresets.filter((preset) => !preset.direction && !preset.option).map((preset) => `pptx-${preset.name}`),
  ])];
  const animationValues = new Map([
    ["animation", animationNames],
    ["animation-name", animationNames],
    ["animation-effect-direction", [...new Set(animationPresets.flatMap(preset => preset.direction ?? []))]],
    ["animation-effect-option", [...new Set(animationPresets.flatMap(preset => preset.option ?? []))]],
  ]);
  const allPropTypes = new Set([...docsProps.keys(), ...rustProps, "animation", "animation-name"]);
  const cssPropertiesList = [];

  for (const propName of [...allPropTypes].sort()) {
    const docInfo = docsProps.get(propName) || { description: `CSS property ${propName}` };
    const values = animationValues.get(propName) ?? CSS_PROPERTY_ENUMS[propName];
    const units = CSS_PROPERTY_UNITS[propName];

    cssPropertiesList.push({
      name: propName,
      description: docInfo.description,
      ...(values ? { values: [...values].sort() } : {}),
      ...(units ? { units: [...units].sort() } : {}),
    });
  }

  return {
    generatedFrom: sourceFiles.sort(),
    tags: tagsList,
    cssProperties: cssPropertiesList,
    cssFunctions: CSS_FUNCTIONS,
    themeColors: THEME_COLORS,
    themeFonts: THEME_FONTS,
  };
}

// ---------------------------------------------------------------------------
// 6. Main execution
// ---------------------------------------------------------------------------

function main() {
  console.log("Analyzing language metadata from docs and Rust sources...");

  const rustTags = extractRustTags();
  const rustProps = extractRustCssProperties();
  const docsTags = extractDocsTags();
  const docsProps = extractDocsCssProperties();

  let overrides = { docOnlyTags: [], rustOnlyTags: [], docOnlyCssProperties: [], rustOnlyCssProperties: [] };
  if (existsSync(overridesPath)) {
    overrides = JSON.parse(readFileSync(overridesPath, "utf-8"));
  }

  const errors = runCrossCheck(docsTags, rustTags, docsProps, rustProps, overrides);

  if (errors.length > 0) {
    console.error("\n❌ Language metadata cross-check failed with " + errors.length + " error(s):");
    for (const err of errors) {
      console.error(`  - ${err}`);
    }
    console.error(`\nIf these differences are intentional, record them in '${overridesPath}'.\n`);
    process.exit(1);
  }

  const metadata = buildMetadata(docsTags, rustTags, docsProps, rustProps);
  const formattedJson = JSON.stringify(metadata, null, 2) + "\n";

  if (checkMode) {
    if (!existsSync(outputPath)) {
      console.error(`❌ Generated metadata file missing: ${outputPath}`);
      process.exit(1);
    }
    const existing = readFileSync(outputPath, "utf-8").replace(/\r\n/g, "\n");
    if (existing !== formattedJson) {
      console.error(`❌ Generated metadata file is out of date: ${outputPath}`);
      console.error("Run 'node scripts/gen-language-metadata.mjs' to update.");
      process.exit(1);
    }
    console.log(`✅ Metadata check passed: ${metadata.tags.length} tags, ${metadata.cssProperties.length} CSS properties up to date.`);
  } else {
    writeFileSync(outputPath, formattedJson, "utf-8");
    console.log(`✅ Generated ${outputPath} (${metadata.tags.length} tags, ${metadata.cssProperties.length} CSS properties).`);
  }
}

main();
