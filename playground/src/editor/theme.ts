/**
 * playground/src/editor/theme.ts
 *
 * Light and dark CodeMirror themes for the presentlib playground editor.
 * Uses the presentlib palette (ink #172D38, teal #159A91, mint #48D0BF, canvas #F7F9F8, slate #64748B).
 * Supports CSS variables so the UI shell can control them.
 * Respects prefers-reduced-motion for cursor blinking.
 */

import { EditorView } from "@codemirror/view";
import { Extension } from "@codemirror/state";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

export const FONT_FAMILY =
  "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace";

/** Base editor styles shared across themes. */
const baseTheme = EditorView.theme({
  "&": {
    height: "100%",
    fontSize: "13.5px",
    fontFamily: FONT_FAMILY,
    lineHeight: "1.55",
  },
  ".cm-scroller": {
    fontFamily: FONT_FAMILY,
    overflow: "auto",
  },
  ".cm-content": {
    caretColor: "var(--cm-caret, #159A91)",
    padding: "8px 0",
  },
  "&.cm-focused": {
    outline: "2px solid var(--cm-focus-ring, #159A91)",
    outlineOffset: "-1px",
  },
  ".cm-cursor, .cm-dropCursor": {
    borderLeftColor: "var(--cm-caret, #159A91)",
    borderLeftWidth: "2px",
  },
  // Respect prefers-reduced-motion
  "@media (prefers-reduced-motion: reduce)": {
    ".cm-cursor": {
      animation: "none !important",
    },
  },
  ".cm-gutters": {
    fontFamily: FONT_FAMILY,
    borderRight: "1px solid var(--cm-border, #E2E8F0)",
    userSelect: "none",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    padding: "0 8px 0 12px",
    minWidth: "36px",
    textAlign: "right",
  },
  ".cm-foldPlaceholder": {
    backgroundColor: "transparent",
    border: "none",
    color: "#64748B",
  },
  ".cm-tooltip": {
    borderRadius: "6px",
    border: "1px solid var(--cm-border, #E2E8F0)",
    fontFamily: FONT_FAMILY,
    fontSize: "12px",
    boxShadow: "0 4px 12px rgba(0,0,0,0.12)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete": {
    "& > ul": {
      fontFamily: FONT_FAMILY,
      maxHeight: "240px",
    },
    "& > ul > li": {
      padding: "3px 8px",
      lineHeight: "1.4",
    },
  },
  ".cm-tooltip.cm-tooltip-lint": {
    padding: "4px 8px",
    maxWidth: "400px",
  },
  ".cm-panel.cm-search": {
    padding: "6px 12px",
    fontFamily: FONT_FAMILY,
    fontSize: "12px",
  },
  ".cm-search input": {
    fontFamily: FONT_FAMILY,
    fontSize: "12px",
    borderRadius: "4px",
    border: "1px solid var(--cm-border, #CBD5E1)",
    padding: "2px 6px",
  },
  ".cm-search button": {
    fontFamily: FONT_FAMILY,
    fontSize: "12px",
    borderRadius: "4px",
    margin: "0 2px",
    padding: "2px 8px",
  },
});

/** Light theme colors and styles */
export const lightTheme = EditorView.theme({
  "&": {
    color: "var(--cm-fg, #172D38)",
    backgroundColor: "var(--cm-bg, #FFFFFF)",
  },
  ".cm-gutters": {
    backgroundColor: "var(--cm-gutter-bg, #F7F9F8)",
    color: "var(--cm-gutter-fg, #64748B)",
    borderColor: "var(--cm-border, #E2E8F0)",
  },
  ".cm-activeLine": {
    backgroundColor: "var(--cm-active-line, rgba(21, 154, 145, 0.05))",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "var(--cm-active-gutter, rgba(21, 154, 145, 0.1))",
    color: "var(--cm-active-gutter-fg, #172D38)",
    fontWeight: "bold",
  },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--cm-selection, rgba(21, 154, 145, 0.2)) !important",
  },
  ".cm-matchingBracket": {
    backgroundColor: "rgba(72, 208, 191, 0.3)",
    outline: "1px solid #159A91",
  },
  ".cm-nonmatchingBracket": {
    backgroundColor: "rgba(239, 68, 68, 0.2)",
    color: "#EF4444",
  },
  ".cm-tooltip": {
    backgroundColor: "var(--cm-tooltip-bg, #FFFFFF)",
    color: "var(--cm-fg, #172D38)",
    borderColor: "var(--cm-border, #E2E8F0)",
  },
  ".cm-tooltip-autocomplete ul li[aria-selected]": {
    backgroundColor: "rgba(21, 154, 145, 0.15)",
    color: "#172D38",
  },
  ".cm-panel": {
    backgroundColor: "var(--cm-panel-bg, #F7F9F8)",
    color: "var(--cm-fg, #172D38)",
    borderTop: "1px solid var(--cm-border, #E2E8F0)",
  },
});

/** Light syntax highlight styles */
export const lightHighlightStyle = HighlightStyle.define([
  { tag: t.tagName, color: "#0E766E", fontWeight: "600" }, // teal
  { tag: t.angleBracket, color: "#64748B" },
  { tag: t.attributeName, color: "#1E40AF" }, // blue
  { tag: t.attributeValue, color: "#166534" }, // green
  { tag: t.string, color: "#166534" },
  { tag: t.propertyName, color: "#0F766E" }, // teal
  { tag: t.definition(t.propertyName), color: "#0F766E", fontWeight: "600" },
  { tag: t.comment, color: "#64748B", fontStyle: "italic" }, // slate
  { tag: t.keyword, color: "#6B21A8", fontWeight: "600" }, // purple
  { tag: t.number, color: "#C2410C" }, // orange
  { tag: t.unit, color: "#C2410C" },
  { tag: t.color, color: "#0D9488" },
  { tag: t.operator, color: "#475569" },
  { tag: t.punctuation, color: "#64748B" },
  { tag: t.bracket, color: "#475569" },
  { tag: t.heading, color: "#172D38", fontWeight: "bold" },
  { tag: t.invalid, color: "#EF4444", textDecoration: "underline wavy" },
]);

/** Dark theme colors and styles */
export const darkTheme = EditorView.theme({
  "&": {
    color: "var(--cm-fg, #E2E8F0)",
    backgroundColor: "var(--cm-bg, #0F1B21)",
  },
  ".cm-gutters": {
    backgroundColor: "var(--cm-gutter-bg, #0B1419)",
    color: "var(--cm-gutter-fg, #64748B)",
    borderColor: "var(--cm-border, #1E2D35)",
  },
  ".cm-activeLine": {
    backgroundColor: "var(--cm-active-line, rgba(72, 208, 191, 0.08))",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "var(--cm-active-gutter, rgba(72, 208, 191, 0.15))",
    color: "var(--cm-active-gutter-fg, #48D0BF)",
    fontWeight: "bold",
  },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--cm-selection, rgba(21, 154, 145, 0.35)) !important",
  },
  ".cm-matchingBracket": {
    backgroundColor: "rgba(72, 208, 191, 0.25)",
    outline: "1px solid #48D0BF",
  },
  ".cm-nonmatchingBracket": {
    backgroundColor: "rgba(239, 68, 68, 0.3)",
    color: "#F87171",
  },
  ".cm-tooltip": {
    backgroundColor: "var(--cm-tooltip-bg, #13222A)",
    color: "var(--cm-fg, #E2E8F0)",
    borderColor: "var(--cm-border, #24353E)",
  },
  ".cm-tooltip-autocomplete ul li[aria-selected]": {
    backgroundColor: "rgba(72, 208, 191, 0.2)",
    color: "#FFFFFF",
  },
  ".cm-panel": {
    backgroundColor: "var(--cm-panel-bg, #0B1419)",
    color: "var(--cm-fg, #E2E8F0)",
    borderTop: "1px solid var(--cm-border, #1E2D35)",
  },
  ".cm-search input": {
    backgroundColor: "#13222A",
    color: "#E2E8F0",
    borderColor: "#24353E",
  },
  ".cm-search button": {
    backgroundColor: "#1E2D35",
    color: "#E2E8F0",
    borderColor: "#24353E",
  },
});

/** Dark syntax highlight styles */
export const darkHighlightStyle = HighlightStyle.define([
  { tag: t.tagName, color: "#48D0BF", fontWeight: "600" }, // mint
  { tag: t.angleBracket, color: "#94A3B8" },
  { tag: t.attributeName, color: "#93C5FD" }, // light blue
  { tag: t.attributeValue, color: "#86EFAC" }, // light green
  { tag: t.string, color: "#86EFAC" },
  { tag: t.propertyName, color: "#5EEAD4" }, // teal/mint
  { tag: t.definition(t.propertyName), color: "#5EEAD4", fontWeight: "600" },
  { tag: t.comment, color: "#64748B", fontStyle: "italic" }, // slate
  { tag: t.keyword, color: "#D8B4FE", fontWeight: "600" }, // light purple
  { tag: t.number, color: "#FDBA74" }, // light orange
  { tag: t.unit, color: "#FDBA74" },
  { tag: t.color, color: "#2DD4BF" },
  { tag: t.operator, color: "#CBD5E1" },
  { tag: t.punctuation, color: "#94A3B8" },
  { tag: t.bracket, color: "#CBD5E1" },
  { tag: t.heading, color: "#F1F5F9", fontWeight: "bold" },
  { tag: t.invalid, color: "#F87171", textDecoration: "underline wavy" },
]);

/**
 * Returns extension for theme mode ("light" | "dark").
 */
export function getThemeExtension(mode: "light" | "dark"): Extension {
  if (mode === "dark") {
    return [baseTheme, darkTheme, syntaxHighlighting(darkHighlightStyle)];
  }
  return [baseTheme, lightTheme, syntaxHighlighting(lightHighlightStyle)];
}
