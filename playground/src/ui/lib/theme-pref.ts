// Theme preference resolution. `matchMedia`-aware, safe when it is missing (node, old browsers).

export type ThemePref = "system" | "light" | "dark";
export type ThemeMode = "light" | "dark";

export const THEME_PREFS: readonly ThemePref[] = ["system", "light", "dark"];

export function parseThemePref(value: unknown): ThemePref {
  return value === "light" || value === "dark" || value === "system" ? value : "system";
}

type MatchMedia = (query: string) => MediaQueryList;

function getMatchMedia(mm?: MatchMedia): MatchMedia | null {
  if (mm) {
    return mm;
  }
  try {
    return typeof globalThis.matchMedia === "function" ? globalThis.matchMedia.bind(globalThis) : null;
  } catch {
    return null;
  }
}

/** Effective mode for a preference. `system` follows `prefers-color-scheme`, defaulting to light. */
export function resolveTheme(pref: ThemePref, matchMedia?: MatchMedia): ThemeMode {
  if (pref === "light" || pref === "dark") {
    return pref;
  }
  const mm = getMatchMedia(matchMedia);
  try {
    return mm?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
  } catch {
    return "light";
  }
}

function listen(mql: MediaQueryList, cb: () => void): () => void {
  if (typeof mql.addEventListener === "function") {
    mql.addEventListener("change", cb);
    return () => mql.removeEventListener("change", cb);
  }
  // Safari < 14
  const legacy = mql as unknown as {
    addListener?: (l: () => void) => void;
    removeListener?: (l: () => void) => void;
  };
  legacy.addListener?.(cb);
  return () => legacy.removeListener?.(cb);
}

/**
 * Call `onChange(mode)` whenever the effective mode changes (OS scheme change while pref is `system`).
 * Returns an unsubscribe function. For explicit light/dark prefs nothing is subscribed.
 */
export function watchTheme(pref: ThemePref, onChange: (mode: ThemeMode) => void, matchMedia?: MatchMedia): () => void {
  if (pref !== "system") {
    return () => undefined;
  }
  const mm = getMatchMedia(matchMedia);
  if (!mm) {
    return () => undefined;
  }
  let mql: MediaQueryList;
  try {
    mql = mm("(prefers-color-scheme: dark)");
  } catch {
    return () => undefined;
  }
  let last = mql.matches ? "dark" : "light";
  return listen(mql, () => {
    const next: ThemeMode = mql.matches ? "dark" : "light";
    if (next !== last) {
      last = next;
      onChange(next);
    }
  });
}

/**
 * Resolve the preference and subscribe to changes in one call. `onChange` fires with the new effective
 * mode; the current mode is returned synchronously.
 */
export function applyTheme(
  pref: ThemePref,
  onChange: (mode: ThemeMode) => void,
  matchMedia?: MatchMedia,
): { mode: ThemeMode; unsubscribe: () => void } {
  return { mode: resolveTheme(pref, matchMedia), unsubscribe: watchTheme(pref, onChange, matchMedia) };
}

/** Toggle order used by the theme button: system -> light -> dark -> system. */
export function nextThemePref(pref: ThemePref): ThemePref {
  return pref === "system" ? "light" : pref === "light" ? "dark" : "system";
}

/** True when the user asked the OS for reduced motion. */
export function reducedMotion(matchMedia?: MatchMedia): boolean {
  const mm = getMatchMedia(matchMedia);
  try {
    return mm?.("(prefers-reduced-motion: reduce)").matches === true;
  } catch {
    return false;
  }
}
