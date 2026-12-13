/**
 * playground/src/editor/completion.ts
 *
 * CodeMirror 6 autocompletion source built from language.generated.json.
 *
 * Provides intelligent completions for:
 * - HTML tag names after `<`
 * - HTML attribute names inside open tags
 * - HTML attribute values (enumerations, theme colors, theme fonts)
 * - CSS properties (in .css files, <style> blocks, and inline style="")
 * - CSS property values, theme color/font tokens, and CSS functions
 */

import { Completion, CompletionContext, CompletionResult } from "@codemirror/autocomplete";
import languageData from "./language.generated.json";

export interface TagAttribute {
  name: string;
  description?: string;
  values?: string[];
}

export interface TagMetadata {
  name: string;
  description: string;
  attributes: TagAttribute[];
  selfClosing?: boolean;
}

export interface CssPropertyMetadata {
  name: string;
  description?: string;
  values?: string[];
  units?: string[];
}

export interface LanguageMetadata {
  generatedFrom: string[];
  tags: TagMetadata[];
  cssProperties: CssPropertyMetadata[];
  cssFunctions: string[];
  themeColors: string[];
  themeFonts: string[];
}

const metadata = languageData as LanguageMetadata;

// Index metadata for fast lookup
const tagMap = new Map<string, TagMetadata>();
for (const tag of metadata.tags) {
  tagMap.set(tag.name.toLowerCase(), tag);
}

const cssPropMap = new Map<string, CssPropertyMetadata>();
for (const prop of metadata.cssProperties) {
  cssPropMap.set(prop.name.toLowerCase(), prop);
}

// Pre-built tag completions
const TAG_COMPLETIONS: Completion[] = metadata.tags.map((t) => ({
  label: t.name,
  type: "type",
  detail: t.description,
  info: t.description,
  boost: ["slide", "row", "col", "column", "grid", "box", "stack", "shape", "text", "p", "h1", "h2", "chart", "table", "smartart"].includes(t.name)
    ? 2
    : 0,
}));

// Pre-built CSS property completions
const CSS_PROP_COMPLETIONS: Completion[] = metadata.cssProperties.map((p) => ({
  label: p.name,
  type: "property",
  detail: p.description || "CSS property",
  info: p.values ? `Allowed values: ${p.values.join(", ")}` : p.description,
  apply: `${p.name}: `,
}));

// Pre-built theme color completions
const THEME_COLOR_COMPLETIONS: Completion[] = metadata.themeColors.map((c) => ({
  label: c,
  type: "constant",
  detail: "theme color token",
  boost: 1,
}));

// Pre-built theme font completions
const THEME_FONT_COMPLETIONS: Completion[] = metadata.themeFonts.map((f) => ({
  label: f.includes(" ") ? `"${f}"` : f,
  type: "variable",
  detail: "font family",
  boost: 1,
}));

// Pre-built CSS functions
const CSS_FUNCTION_COMPLETIONS: Completion[] = metadata.cssFunctions.map((fn) => ({
  label: `${fn}()`,
  type: "function",
  detail: "CSS function",
  apply: `${fn}(`,
}));

/**
 * Checks if the position in HTML is inside a `<style>` block.
 */
function isInsideStyleBlock(textBefore: string): boolean {
  const lastOpenStyle = textBefore.lastIndexOf("<style");
  const lastCloseStyle = textBefore.lastIndexOf("</style>");
  return lastOpenStyle > lastCloseStyle;
}

/**
 * Checks if the position is inside an inline `style="..."` attribute.
 */
function isInsideInlineStyle(textBefore: string): boolean {
  const styleMatch = textBefore.match(/style\s*=\s*["']([^"']*)$/i);
  return Boolean(styleMatch);
}

/**
 * Find the current enclosing HTML tag name if we are inside `<tag attr...`
 */
function getEnclosingTag(textBefore: string): { tagName: string; tagStart: number } | null {
  const lastOpen = textBefore.lastIndexOf("<");
  const lastClose = textBefore.lastIndexOf(">");
  if (lastOpen === -1 || lastOpen < lastClose) {
    return null;
  }
  const slice = textBefore.slice(lastOpen);
  const match = slice.match(/^<\s*([a-z0-9_-]+)/i);
  if (match && match[1]) {
    return { tagName: match[1].toLowerCase(), tagStart: lastOpen };
  }
  return null;
}

/**
 * Find the current attribute name if we are inside `attr="value`
 */
function getEnclosingAttribute(textBefore: string): { attrName: string; quotePos: number } | null {
  const match = textBefore.match(/([a-z0-9_-]+)\s*=\s*(["'])([^"']*)$/i);
  if (match && match[1] && match[2]) {
    return {
      attrName: match[1].toLowerCase(),
      quotePos: textBefore.lastIndexOf(match[2]),
    };
  }
  return null;
}

/**
 * Find the current CSS property name if we are after `prop: ...`
 */
function getEnclosingCssProperty(textBefore: string): string | null {
  // Look back to last ';' or '{' or '"' (for inline style)
  const declMatch = textBefore.match(/(?:[{;"']|^)\s*([a-z0-9_-]+)\s*:\s*([^;}]*)$/i);
  if (declMatch && declMatch[1]) {
    return declMatch[1].toLowerCase();
  }
  return null;
}

/**
 * Main completion source function for presentlib HTML and CSS.
 */
export function presentlibCompletionSource(
  context: CompletionContext,
  mode: "html" | "css"
): CompletionResult | null {
  const doc = context.state.doc;
  const pos = context.pos;
  const line = doc.lineAt(pos);
  const lineTextBefore = line.text.slice(0, pos - line.from);

  // Look at context window before cursor
  const windowStart = Math.max(0, pos - 2000);
  const textBefore = doc.sliceString(windowStart, pos);

  // -------------------------------------------------------------------------
  // 1. Pure CSS file mode OR inside <style> block
  // -------------------------------------------------------------------------
  const inCssContext = mode === "css" || isInsideStyleBlock(textBefore) || isInsideInlineStyle(textBefore);

  if (inCssContext) {
    // Check if we are completing a CSS property value (after `property:`)
    const cssProp = getEnclosingCssProperty(textBefore);
    if (cssProp) {
      const match = context.matchBefore(/[a-z0-9_#"-]*/i);
      if (!match && !context.explicit) return null;

      const completions: Completion[] = [];
      const propMeta = cssPropMap.get(cssProp);

      if (propMeta && propMeta.values) {
        for (const val of propMeta.values) {
          completions.push({
            label: val,
            type: "enum",
            detail: `${cssProp} value`,
            boost: 2,
          });
        }
      }

      const isColorProp = ["color", "background", "background-color", "border-color", "box-shadow", "header-fill", "fill", "bg", "line"].includes(cssProp) || cssProp.endsWith("-color");
      if (isColorProp) {
        completions.push(...THEME_COLOR_COMPLETIONS);
      }

      const isFontProp = ["font", "font-family"].includes(cssProp);
      if (isFontProp) {
        completions.push(...THEME_FONT_COMPLETIONS);
      }

      completions.push(...CSS_FUNCTION_COMPLETIONS);

      return {
        from: match ? match.from : pos,
        options: completions,
        validFor: /^[a-z0-9_#"-]*$/i,
      };
    }

    // Otherwise, we are completing a CSS property name
    const match = context.matchBefore(/[a-z0-9_-]*/i);
    if (!match && !context.explicit) return null;

    return {
      from: match ? match.from : pos,
      options: CSS_PROP_COMPLETIONS,
      validFor: /^[a-z0-9_-]*$/i,
    };
  }

  // -------------------------------------------------------------------------
  // 2. HTML context
  // -------------------------------------------------------------------------

  // Check if we are typing after `<` or `</` (Tag name completion)
  const tagOpenMatch = lineTextBefore.match(/<\/?([a-z0-9_-]*)$/i);
  if (tagOpenMatch) {
    const query = tagOpenMatch[1] || "";
    const from = pos - query.length;
    return {
      from,
      options: TAG_COMPLETIONS,
      validFor: /^[a-z0-9_-]*$/i,
    };
  }

  // Check if we are inside `<tag attr="value"` (Attribute value completion)
  const enclosingAttr = getEnclosingAttribute(textBefore);
  if (enclosingAttr) {
    const tagInfo = getEnclosingTag(textBefore);
    const tagName = tagInfo ? tagInfo.tagName : "";
    const attrName = enclosingAttr.attrName;

    const match = context.matchBefore(/[a-z0-9_#.-]*/i);
    const completions: Completion[] = [];

    // Find allowed values for this attribute
    const tagMeta = tagMap.get(tagName);
    const attrMeta = tagMeta?.attributes.find((a) => a.name.toLowerCase() === attrName);

    if (attrMeta && attrMeta.values) {
      for (const v of attrMeta.values) {
        completions.push({
          label: v,
          type: "enum",
          detail: `${attrName} value`,
          boost: 2,
        });
      }
    }

    // Color attributes
    const isColorAttr = ["color", "bg", "background", "fill", "border-color", "line", "header-fill", "track", "label-color"].includes(attrName) || attrName.endsWith("-color");
    if (isColorAttr) {
      completions.push(...THEME_COLOR_COMPLETIONS);
    }

    // Font attributes
    const isFontAttr = ["font", "font-family"].includes(attrName);
    if (isFontAttr) {
      completions.push(...THEME_FONT_COMPLETIONS);
    }

    if (completions.length > 0) {
      return {
        from: match ? match.from : pos,
        options: completions,
        validFor: /^[a-z0-9_#.-]*$/i,
      };
    }
  }

  // Check if we are inside `<tag ...` (Attribute name completion)
  const enclosingTag = getEnclosingTag(textBefore);
  if (enclosingTag) {
    const match = context.matchBefore(/[a-z0-9_-]*/i);
    if (!match && !context.explicit) return null;

    const tagMeta = tagMap.get(enclosingTag.tagName);
    const attributes = tagMeta ? tagMeta.attributes : (tagMap.get("box")?.attributes || []);

    const options: Completion[] = attributes.map((a) => ({
      label: a.name,
      type: "property",
      detail: a.description || "attribute",
      info: a.values ? `Values: ${a.values.join(", ")}` : a.description,
      apply: `${a.name}=""`,
    }));

    return {
      from: match ? match.from : pos,
      options,
      validFor: /^[a-z0-9_-]*$/i,
    };
  }

  return null;
}

/**
 * Creates CodeMirror autocompletion extension configured with presentlib metadata.
 */
export function presentlibCompletion(mode: "html" | "css") {
  return (context: CompletionContext) => presentlibCompletionSource(context, mode);
}
