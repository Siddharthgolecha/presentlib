import { afterEach, describe, expect, it, vi } from "vitest";
import type { Diagnostic } from "../../src/sdk/types";
import { downloadBlob, readFileAsBytes, safeFileName } from "../../src/ui/lib/download";
import {
  compareDiagnostics,
  countBySeverity,
  diagnosticLabel,
  groupDiagnostics,
  sortDiagnostics,
  summarizeCounts,
} from "../../src/ui/lib/diagnostics-view";
import {
  applyTheme,
  nextThemePref,
  parseThemePref,
  reducedMotion,
  resolveTheme,
  watchTheme,
} from "../../src/ui/lib/theme-pref";

function diag(over: Partial<Diagnostic> = {}): Diagnostic {
  return { severity: "error", code: "html-parse", message: "m", file: "deck.html", line: 1, column: 1, slide: null, nodeId: null, ...over };
}

describe("safeFileName", () => {
  it.each([
    ["My Deck", "pptx", "My Deck.pptx"],
    ["a/b\\c:d*e?f\"g<h>i|j", "svg", "a-b-c-d-e-f-g-h-i-j.svg"],
    ["../../etc/passwd", "zip", "etc-passwd.zip"],
    ["", "pptx", "presentation.pptx"],
    ["   ...  ", "svg", "presentation.svg"],
    ["CON", "html", "CON-file.html"],
    ["nul", "html", "nul-file.html"],
    ["name", ".PNG", "name.PNG"],
    ["name", "p/n:g", "name.png"],
    ["tab\tnew\nline\u0000nul", "txt", "tab new linenul.txt"],
    ["évènement ✓", "txt", "évènement ✓.txt"],
    ["name", "", "name"],
  ])("%j + %j -> %j", (title, ext, expected) => {
    expect(safeFileName(title, ext)).toBe(expected);
  });

  it("limits length and strips bidi controls", () => {
    expect(safeFileName("x".repeat(500), "pptx").length).toBeLessThanOrEqual(85);
    expect(safeFileName("abc\u202Egpj.exe", "txt")).not.toMatch(/[\u202e]/);
  });

  it("never yields path separators or leading dots", () => {
    for (const t of ["..", ".hidden", "a/../b", "\\\\server\\share", "/abs"]) {
      const n = safeFileName(t, "svg");
      expect(n).not.toMatch(/[\\/]/);
      expect(n.startsWith(".")).toBe(false);
    }
  });
});

describe("downloadBlob", () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    vi.useRealTimers();
  });

  it("is a no-op without a DOM", () => {
    expect(() => downloadBlob("a.txt", "x", "text/plain")).not.toThrow();
  });

  it("clicks a sanitised anchor and revokes the URL later", () => {
    vi.useFakeTimers();
    const clicked: Array<{ href: string; download: string }> = [];
    const appended: unknown[] = [];
    const anchor = {
      href: "",
      download: "",
      rel: "",
      style: {} as Record<string, string>,
      click() {
        clicked.push({ href: this.href, download: this.download });
      },
      remove() {
        appended.length = 0;
      },
    };
    const revoked: string[] = [];
    vi.stubGlobal("document", { createElement: () => anchor, body: { appendChild: (n: unknown) => appended.push(n) } });
    vi.stubGlobal("URL", { createObjectURL: () => "blob:fake", revokeObjectURL: (u: string) => revoked.push(u) });
    downloadBlob("../../evil/na:me.pptx", new Uint8Array([1, 2]), "application/octet-stream");
    expect(clicked).toEqual([{ href: "blob:fake", download: "evil-na-me.pptx" }]);
    expect(revoked).toEqual([]);
    vi.advanceTimersByTime(11_000);
    expect(revoked).toEqual(["blob:fake"]);
  });
});

describe("readFileAsBytes", () => {
  it("reads a File/Blob", async () => {
    const bytes = await readFileAsBytes(new Blob([new Uint8Array([1, 2, 3])]) as File, 3);
    expect([...bytes!]).toEqual([1, 2, 3]);
  });
  it("rejects a file over budget before requesting its contents", async () => {
    const arrayBuffer = vi.fn(async () => new ArrayBuffer(4));
    const oversized = { size: 4, arrayBuffer } as unknown as File;
    expect(await readFileAsBytes(oversized, 3)).toBeNull();
    expect(arrayBuffer).not.toHaveBeenCalled();
  });
  it("returns null on failure instead of rejecting", async () => {
    const bad = { arrayBuffer: () => Promise.reject(new Error("io")) } as unknown as File;
    expect(await readFileAsBytes(bad, 10)).toBeNull();
  });
});

describe("diagnostics-view", () => {
  const list: Diagnostic[] = [
    diag({ severity: "warning", file: "b.css", line: 3, column: 1, message: "w1", code: "css-parse" }),
    diag({ severity: "info", file: null, line: null, column: null, message: "i1", code: "x" }),
    diag({ severity: "error", file: "deck.html", line: 10, column: 2, message: "e2" }),
    diag({ severity: "error", file: "deck.html", line: 2, column: 5, message: "e1" }),
    diag({ severity: "error", file: "deck.html", line: 2, column: 1, message: "e0" }),
    diag({ severity: "warning", file: "deck.html", line: null, column: null, message: "w0", code: "layout-overflow" }),
  ];

  it("sorts by severity, file, line, column; nulls last; does not mutate", () => {
    const copy = [...list];
    const s = sortDiagnostics(list);
    expect(list).toEqual(copy);
    expect(s.map((d) => d.message)).toEqual(["e0", "e1", "e2", "w1", "w0", "i1"]); // b.css before deck.html
    expect(compareDiagnostics(s[0]!, s[0]!)).toBe(0);
  });

  it("counts by severity", () => {
    expect(countBySeverity(list)).toEqual({ error: 3, warning: 2, info: 1, total: 6 });
    expect(countBySeverity([])).toEqual({ error: 0, warning: 0, info: 0, total: 0 });
  });

  it("labels as file:line:col message on one line", () => {
    expect(diagnosticLabel(diag({ message: "bad  tag\n here" }))).toBe("deck.html:1:1 bad tag here");
    expect(diagnosticLabel(diag({ column: null, line: 7 }))).toBe("deck.html:7 m");
    expect(diagnosticLabel(diag({ line: null, column: null }))).toBe("deck.html m");
    expect(diagnosticLabel(diag({ file: null, line: 4, column: 2 }))).toBe("4:2 m");
    expect(diagnosticLabel(diag({ file: null, line: null, column: null }))).toBe("m");
    const long = diagnosticLabel(diag({ message: "x".repeat(500) }), 50);
    expect(long.length).toBe(50);
    expect(long.endsWith("…")).toBe(true);
  });

  it("groups by file, files with errors first, no-file group last", () => {
    const groups = groupDiagnostics(list);
    expect(groups.map((g) => g.file)).toEqual(["deck.html", "b.css", null]);
    expect(groups[0]!.counts).toEqual({ error: 3, warning: 1, info: 0, total: 4 });
    expect(groups[0]!.diagnostics.map((d) => d.message)).toEqual(["e0", "e1", "e2", "w0"]);
    expect(groupDiagnostics([])).toEqual([]);
  });

  it("summarises counts", () => {
    expect(summarizeCounts(countBySeverity(list))).toBe("3 errors, 2 warnings, 1 info");
    expect(summarizeCounts({ error: 1, warning: 1, info: 0, total: 2 })).toBe("1 error, 1 warning");
    expect(summarizeCounts({ error: 0, warning: 0, info: 0, total: 0 })).toBe("No problems");
  });
});

type Listener = () => void;
function fakeMedia(initialDark: boolean, reduce = false) {
  const state = { dark: initialDark, reduce, listeners: new Set<Listener>() };
  const mm = (q: string): MediaQueryList => {
    const isDark = q.includes("prefers-color-scheme");
    return {
      get matches() {
        return isDark ? state.dark : state.reduce;
      },
      media: q,
      addEventListener: (_t: string, l: Listener) => state.listeners.add(l),
      removeEventListener: (_t: string, l: Listener) => state.listeners.delete(l),
    } as unknown as MediaQueryList;
  };
  return { state, mm, flip: () => { state.dark = !state.dark; [...state.listeners].forEach((l) => l()); } };
}

describe("theme-pref", () => {
  it("parses prefs defensively", () => {
    expect(parseThemePref("dark")).toBe("dark");
    expect(parseThemePref("light")).toBe("light");
    expect(parseThemePref("system")).toBe("system");
    expect(parseThemePref("blue")).toBe("system");
    expect(parseThemePref(null)).toBe("system");
  });

  it("explicit prefs win; system follows matchMedia; missing matchMedia means light", () => {
    const dark = fakeMedia(true);
    expect(resolveTheme("light", dark.mm)).toBe("light");
    expect(resolveTheme("dark", fakeMedia(false).mm)).toBe("dark");
    expect(resolveTheme("system", dark.mm)).toBe("dark");
    expect(resolveTheme("system", fakeMedia(false).mm)).toBe("light");
    expect(resolveTheme("system")).toBe("light"); // node: no matchMedia
    expect(resolveTheme("system", (() => { throw new Error("x"); }) as never)).toBe("light");
  });

  it("notifies only on real changes while pref is system, and unsubscribes", () => {
    const m = fakeMedia(false);
    const seen: string[] = [];
    const off = watchTheme("system", (x) => seen.push(x), m.mm);
    m.flip();
    m.flip();
    expect(seen).toEqual(["dark", "light"]);
    off();
    expect(m.state.listeners.size).toBe(0);
    m.flip();
    expect(seen).toHaveLength(2);
  });

  it("does not subscribe for explicit prefs or without matchMedia", () => {
    const m = fakeMedia(false);
    const off = watchTheme("dark", () => undefined, m.mm);
    expect(m.state.listeners.size).toBe(0);
    off();
    expect(() => watchTheme("system", () => undefined)()).not.toThrow();
  });

  it("falls back to addListener on old Safari", () => {
    let l: Listener | null = null;
    const mql = { matches: false, addListener: (f: Listener) => (l = f), removeListener: () => (l = null) } as unknown as MediaQueryList;
    const seen: string[] = [];
    const off = watchTheme("system", (x) => seen.push(x), () => mql);
    (mql as { matches: boolean }).matches = true;
    l!();
    expect(seen).toEqual(["dark"]);
    off();
    expect(l).toBeNull();
  });

  it("applyTheme returns the mode and an unsubscribe", () => {
    const m = fakeMedia(true);
    const seen: string[] = [];
    const { mode, unsubscribe } = applyTheme("system", (x) => seen.push(x), m.mm);
    expect(mode).toBe("dark");
    m.flip();
    expect(seen).toEqual(["light"]);
    unsubscribe();
  });

  it("cycles prefs and detects reduced motion", () => {
    expect(nextThemePref("system")).toBe("light");
    expect(nextThemePref("light")).toBe("dark");
    expect(nextThemePref("dark")).toBe("system");
    expect(reducedMotion(fakeMedia(false, true).mm)).toBe(true);
    expect(reducedMotion(fakeMedia(false, false).mm)).toBe(false);
    expect(reducedMotion()).toBe(false);
  });
});
