/**
 * playground/src/editor/theme.ts
 *
 * Light and dark CodeMirror themes for the playground editor. Surfaces, hairlines and text use
 * the shell's design tokens (src/styles/variables.css), so the editor follows the theme with the
 * rest of the page. The syntax colours are derived from the presentlib palette: tags in teal,
 * attribute names in a slate blue, strings in ochre, numbers in rust and comments in grey.
 * Respects prefers-reduced-motion for cursor blinking.
 */

import { EditorView } from "@codemirror/view";
import { Extension } from "@codemirror/state";
import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import { tags as t } from "@lezer/highlight";

export const FONT_FAMILY =
  "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace";

/** Base editor styles shared by both themes. */
const baseTheme = EditorView.theme({
  "&": {
    height: "100%",
    fontSize: "12.5px",
    fontFamily: FONT_FAMILY,
    color: "var(--text-main)",
    backgroundColor: "var(--bg-page)",
  },
  ".cm-scroller": {
    fontFamily: FONT_FAMILY,
    lineHeight: "20px",
    overflow: "auto",
  },
  ".cm-content": {
    caretColor: "var(--accent-primary)",
    padding: "10px 0",
  },
  // The tab bar above shows focus (see editor.css); a ring round the code is just noise.
  "&.cm-focused": {
    outline: "none",
  },
  ".cm-cursor, .cm-dropCursor": {
    borderLeftColor: "var(--accent-primary)",
    borderLeftWidth: "2px",
  },
  "@media (prefers-reduced-motion: reduce)": {
    ".cm-cursor": {
      animation: "none !important",
    },
  },
  ".cm-gutters": {
    fontFamily: FONT_FAMILY,
    backgroundColor: "var(--bg-page)",
    color: "var(--text-dim)",
    border: "none",
    userSelect: "none",
  },
  ".cm-lineNumbers .cm-gutterElement": {
    padding: "0 12px 0 16px",
    minWidth: "40px",
    textAlign: "right",
  },
  ".cm-activeLine": {
    backgroundColor: "var(--bg-surface-hover)",
  },
  ".cm-activeLineGutter": {
    backgroundColor: "transparent",
    color: "var(--text-main)",
  },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground, ::selection": {
    backgroundColor: "var(--accent-primary-subtle) !important",
  },
  "&.cm-focused .cm-selectionBackground": {
    backgroundColor: "rgba(21, 154, 145, 0.22) !important",
  },
  ".cm-matchingBracket": {
    backgroundColor: "var(--accent-primary-subtle)",
    outline: "1px solid var(--accent-primary)",
  },
  ".cm-nonmatchingBracket": {
    backgroundColor: "var(--color-error-bg)",
    color: "var(--color-error)",
  },
  ".cm-foldPlaceholder": {
    backgroundColor: "transparent",
    border: "none",
    color: "var(--text-muted)",
  },
  // Lint gutter: a small dot per severity instead of the default coloured shapes.
  ".cm-gutter-lint": {
    width: "14px",
  },
  ".cm-gutter-lint .cm-gutterElement": {
    padding: "0",
  },
  ".cm-lint-marker": {
    content: "normal",
    width: "7px",
    height: "7px",
    borderRadius: "50%",
    margin: "7px auto 0",
  },
  ".cm-lint-marker-error": { content: "normal", backgroundColor: "var(--color-error)" },
  ".cm-lint-marker-warning": { content: "normal", backgroundColor: "var(--color-warning)" },
  ".cm-lint-marker-info": { content: "normal", backgroundColor: "var(--color-info)" },
  ".cm-tooltip": {
    backgroundColor: "var(--bg-surface)",
    color: "var(--text-main)",
    border: "1px solid var(--border-subtle)",
    borderRadius: "2px",
    fontFamily: "var(--font-sans)",
    fontSize: "12.5px",
    boxShadow: "var(--shadow-float)",
  },
  ".cm-tooltip.cm-tooltip-autocomplete": {
    "& > ul": {
      fontFamily: FONT_FAMILY,
      fontSize: "12px",
      maxHeight: "240px",
    },
    "& > ul > li": {
      padding: "3px 10px",
      lineHeight: "1.5",
    },
    "& > ul > li[aria-selected]": {
      backgroundColor: "var(--bg-surface-active)",
      color: "var(--text-main)",
    },
  },
  ".cm-completionDetail": {
    color: "var(--text-dim)",
    fontStyle: "normal",
  },
  ".cm-tooltip.cm-tooltip-lint": {
    padding: "0",
    maxWidth: "420px",
  },
  ".cm-diagnostic": {
    padding: "6px 10px",
    borderLeft: "2px solid var(--text-dim)",
  },
  ".cm-diagnostic-error": { borderLeftColor: "var(--color-error)" },
  ".cm-diagnostic-warning": { borderLeftColor: "var(--color-warning)" },
  ".cm-diagnostic-info": { borderLeftColor: "var(--color-info)" },
  ".cm-panels": {
    backgroundColor: "var(--bg-surface-subtle)",
    color: "var(--text-main)",
  },
  ".cm-panels.cm-panels-top": {
    borderBottom: "1px solid var(--border-color)",
  },
  ".cm-panels.cm-panels-bottom": {
    borderTop: "1px solid var(--border-color)",
  },
  ".cm-panel.cm-search": {
    padding: "8px 12px",
    fontFamily: "var(--font-sans)",
    fontSize: "12px",
  },
  ".cm-search input, .cm-search button": {
    fontFamily: "var(--font-sans)",
    fontSize: "12px",
    borderRadius: "2px",
    border: "1px solid var(--border-subtle)",
    backgroundColor: "var(--bg-surface)",
    backgroundImage: "none",
    color: "var(--text-main)",
  },
  ".cm-search input": {
    padding: "3px 6px",
  },
  ".cm-search button": {
    margin: "0 2px",
    padding: "3px 8px",
  },
  ".cm-search label": {
    color: "var(--text-muted)",
  },
});

export const lightTheme = EditorView.theme({}, { dark: false });
export const darkTheme = EditorView.theme({}, { dark: true });

/** Light syntax colours. Each passes WCAG AA on white. */
export const lightHighlightStyle = HighlightStyle.define([
  { tag: t.tagName, color: "#0F6E67" },
  { tag: t.angleBracket, color: "#647579" },
  { tag: t.attributeName, color: "#3D5A6C" },
  { tag: t.attributeValue, color: "#8A5A12" },
  { tag: t.string, color: "#8A5A12" },
  { tag: t.propertyName, color: "#0F6E67" },
  { tag: t.definition(t.propertyName), color: "#0F6E67" },
  { tag: t.comment, color: "#647579", fontStyle: "italic" },
  { tag: t.keyword, color: "#3D5A6C", fontWeight: "600" },
  { tag: t.number, color: "#A4462B" },
  { tag: t.unit, color: "#A4462B" },
  { tag: t.color, color: "#A4462B" },
  { tag: t.operator, color: "#56676C" },
  { tag: t.punctuation, color: "#647579" },
  { tag: t.bracket, color: "#56676C" },
  { tag: t.heading, color: "#172D38", fontWeight: "bold" },
  { tag: t.invalid, color: "#B3412E", textDecoration: "underline wavy" },
]);

/** Dark syntax colours. */
export const darkHighlightStyle = HighlightStyle.define([
  { tag: t.tagName, color: "#48D0BF" },
  { tag: t.angleBracket, color: "#7F9599" },
  { tag: t.attributeName, color: "#A9C3CF" },
  { tag: t.attributeValue, color: "#E6CA92" },
  { tag: t.string, color: "#E6CA92" },
  { tag: t.propertyName, color: "#48D0BF" },
  { tag: t.definition(t.propertyName), color: "#48D0BF" },
  { tag: t.comment, color: "#7F9599", fontStyle: "italic" },
  { tag: t.keyword, color: "#A9C3CF", fontWeight: "600" },
  { tag: t.number, color: "#F0A57A" },
  { tag: t.unit, color: "#F0A57A" },
  { tag: t.color, color: "#F0A57A" },
  { tag: t.operator, color: "#C2D1D3" },
  { tag: t.punctuation, color: "#7F9599" },
  { tag: t.bracket, color: "#C2D1D3" },
  { tag: t.heading, color: "#E6EEED", fontWeight: "bold" },
  { tag: t.invalid, color: "#EE8B78", textDecoration: "underline wavy" },
]);

/**
 * Returns the extension for a theme mode ("light" | "dark").
 */
export function getThemeExtension(mode: "light" | "dark"): Extension {
  if (mode === "dark") {
    return [baseTheme, darkTheme, syntaxHighlighting(darkHighlightStyle)];
  }
  return [baseTheme, lightTheme, syntaxHighlighting(lightHighlightStyle)];
}
