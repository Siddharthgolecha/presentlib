/**
 * playground/src/editor/index.ts
 *
 * CodeMirror 6 editor implementation for presentlib playground.
 * Exporting `createEditor` per playground/CONTRACT.md.
 */

import {
  EditorView,
  lineNumbers,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  Command,
} from "@codemirror/view";
import { EditorState, Compartment, Extension, Prec } from "@codemirror/state";
import {
  bracketMatching,
  indentOnInput,
} from "@codemirror/language";
import {
  defaultKeymap,
  history,
  historyKeymap,
  indentMore,
  indentLess,
} from "@codemirror/commands";
import {
  autocompletion,
  closeBrackets,
  closeBracketsKeymap,
  completionKeymap,
} from "@codemirror/autocomplete";
import { search, searchKeymap } from "@codemirror/search";
import {
  lintGutter,
  setDiagnostics as cmSetDiagnostics,
  lintKeymap,
  nextDiagnostic,
  Diagnostic as CmDiagnostic,
} from "@codemirror/lint";
import { html, autoCloseTags } from "@codemirror/lang-html";
import { css } from "@codemirror/lang-css";

import { Diagnostic } from "../sdk/types";
import { presentlibCompletion } from "./completion";
import { getThemeExtension } from "./theme";

export interface EditorOptions {
  parent: HTMLElement;
  doc: string;
  language: "html" | "css";
  onChange(doc: string): void;
  onSave?(): void;
  readOnly?: boolean;
}

export interface EditorHandle {
  view: EditorView;
  getDoc(): string;
  setDoc(doc: string): void;
  setDiagnostics(diags: Diagnostic[], file: string): void;
  revealLine(line: number, column?: number): void;
  focus(): void;
  setTheme(mode: "light" | "dark"): void;
  destroy(): void;
}

/**
 * Creates and mounts a CodeMirror 6 editor instance configured for presentlib.
 *
 * Keyboard Navigation & Accessible Escape:
 * - Tab inserts indentation (via `indentMore`).
 * - Pressing `Escape` enables accessible escape mode: the next `Tab` keypress will not be
 *   trapped by CodeMirror, allowing the user to navigate out of the editor via standard browser focus.
 * - `Mod-s` triggers `onSave` if provided.
 * - `Mod-.` or `F8` navigates to the next lint diagnostic marker.
 */
export function createEditor(opts: EditorOptions): EditorHandle {
  const languageCompartment = new Compartment();
  const themeCompartment = new Compartment();
  const readOnlyCompartment = new Compartment();

  // Accessible tab escape state:
  // When Escape is pressed, escapeNextTab is set to true so Tab escapes the editor.
  let escapeNextTab = false;

  const resetEscape = () => {
    escapeNextTab = false;
  };

  const escapeCommand: Command = () => {
    escapeNextTab = true;
    return true; // handled
  };

  const tabCommand: Command = (view) => {
    if (escapeNextTab) {
      escapeNextTab = false;
      return false; // let browser move focus to next element
    }
    return indentMore(view);
  };

  const shiftTabCommand: Command = (view) => {
    return indentLess(view);
  };

  const saveCommand: Command = () => {
    if (opts.onSave) {
      opts.onSave();
      return true;
    }
    return false;
  };

  const jumpToNextDiagCommand: Command = (view) => {
    return nextDiagnostic(view);
  };

  const customKeymaps = keymap.of([
    { key: "Escape", run: escapeCommand },
    { key: "Tab", run: tabCommand, shift: shiftTabCommand },
    { key: "Mod-s", run: saveCommand },
    { key: "Mod-.", run: jumpToNextDiagCommand },
    { key: "F8", run: jumpToNextDiagCommand },
  ]);

  // Language mode extension
  const getLanguageExtension = (lang: "html" | "css"): Extension => {
    if (lang === "css") {
      return [css(), autocompletion({ override: [presentlibCompletion("css")] })];
    }
    return [
      html({ autoCloseTags: true }),
      autoCloseTags,
      autocompletion({ override: [presentlibCompletion("html")] }),
    ];
  };

  const baseExtensions: Extension[] = [
    lineNumbers(),
    highlightActiveLineGutter(),
    highlightActiveLine(),
    history(),
    bracketMatching(),
    closeBrackets(),
    indentOnInput(),
    search({ top: true }),
    lintGutter(),
    EditorView.lineWrapping,

    // Accessibility attributes
    EditorView.contentAttributes.of({
      "aria-label": "presentlib source editor",
      role: "textbox",
      "aria-multiline": "true",
      autocapitalize: "off",
      autocorrect: "off",
      spellcheck: "false",
    }),

    // Reset escape-tab flag when focus leaves or selection moves
    EditorView.domEventHandlers({
      blur: () => {
        resetEscape();
        return false;
      },
      keydown: (_event) => {
        // Any non-Escape non-Tab key resets the escape mode
        if (_event.key !== "Escape" && _event.key !== "Tab") {
          resetEscape();
        }
        return false;
      },
    }),

    // Listen for doc changes
    EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        opts.onChange(update.state.doc.toString());
      }
    }),

    // Keymaps: precedence for custom bindings
    Prec.highest(customKeymaps),
    keymap.of([
      ...closeBracketsKeymap,
      ...defaultKeymap,
      ...historyKeymap,
      ...searchKeymap,
      ...completionKeymap,
      ...lintKeymap,
    ]),

    // Dynamic compartments
    languageCompartment.of(getLanguageExtension(opts.language)),
    themeCompartment.of(getThemeExtension("light")),
    readOnlyCompartment.of(EditorState.readOnly.of(opts.readOnly ?? false)),
  ];

  const state = EditorState.create({
    doc: opts.doc,
    extensions: baseExtensions,
  });

  const view = new EditorView({
    state,
    parent: opts.parent,
  });

  const handle: EditorHandle = {
    view,

    getDoc(): string {
      return view.state.doc.toString();
    },

    setDoc(newDoc: string): void {
      const currentDoc = view.state.doc.toString();
      if (currentDoc === newDoc) return;
      view.dispatch({
        changes: {
          from: 0,
          to: view.state.doc.length,
          insert: newDoc,
        },
      });
    },

    setDiagnostics(diags: Diagnostic[], file: string): void {
      const doc = view.state.doc;
      const filtered = diags.filter(
        (d) => !d.file || d.file === file || file === "" || d.file === null
      );

      const cmDiagnostics: CmDiagnostic[] = [];

      for (const diag of filtered) {
        // 1-based line clamping
        const lineNum =
          diag.line != null
            ? Math.max(1, Math.min(doc.lines, Math.floor(diag.line)))
            : 1;

        const lineObj = doc.line(lineNum);

        // 1-based column clamping
        const colNum =
          diag.column != null
            ? Math.max(1, Math.min(lineObj.length + 1, Math.floor(diag.column)))
            : 1;

        const from = Math.min(doc.length, lineObj.from + (colNum - 1));

        // Find reasonable 'to' position
        let to = from;
        if (from < lineObj.to) {
          // Look ahead to find end of word or line
          const lineSlice = lineObj.text.slice(colNum - 1);
          const wordMatch = lineSlice.match(/^[a-zA-Z0-9_-]+/);
          if (wordMatch && wordMatch[0].length > 0) {
            to = from + wordMatch[0].length;
          } else {
            to = Math.min(lineObj.to, from + 1);
          }
        }

        if (to <= from) {
          to = Math.min(doc.length, from + 1);
        }

        const severity: "error" | "warning" | "info" =
          diag.severity === "error"
            ? "error"
            : diag.severity === "info"
            ? "info"
            : "warning";

        cmDiagnostics.push({
          from,
          to,
          severity,
          source: "presentlib",
          message: diag.message,
        });
      }

      view.dispatch(cmSetDiagnostics(view.state, cmDiagnostics));
    },

    revealLine(line: number, column?: number): void {
      const doc = view.state.doc;
      const lineNum = Math.max(1, Math.min(doc.lines, Math.floor(line)));
      const lineObj = doc.line(lineNum);
      const colNum =
        column != null
          ? Math.max(1, Math.min(lineObj.length + 1, Math.floor(column)))
          : 1;

      const pos = Math.min(doc.length, lineObj.from + (colNum - 1));

      view.dispatch({
        selection: { anchor: pos, head: pos },
        scrollIntoView: true,
      });
      view.focus();
    },

    focus(): void {
      view.focus();
    },

    setTheme(mode: "light" | "dark"): void {
      view.dispatch({
        effects: themeCompartment.reconfigure(getThemeExtension(mode)),
      });
    },

    destroy(): void {
      view.destroy();
    },
  };

  return handle;
}
