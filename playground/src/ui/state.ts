/**
 * playground/src/ui/state.ts
 *
 * Centralized state store for the presentlib playground application.
 */

import type {
  BuildInfo,
  CompileResponse,
  CompilerStatus,
  Diagnostic,
  Project,
} from "../sdk/types";
import { defaultProject } from "./lib/project";
import { ThemePref, ThemeMode, resolveTheme } from "./lib/theme-pref";

export interface AppState {
  project: Project;
  activeFile: string;
  currentSlide: number; // 1-based index (1..slideCount)
  compilerStatus: CompilerStatus;
  compilerFailMessage: string | null;
  buildInfo: BuildInfo | null;
  lastCompileResponse: CompileResponse | null;
  lastSuccessfulResponse: CompileResponse | null;
  isStale: boolean;
  diagnostics: Diagnostic[];
  showBoxes: boolean;
  zoom: number; // Scale multiplier (1.0 = 100%), or 0 for 'fit'
  mobileTab: "editor" | "preview";
  bottomPanelOpen: boolean;
  bottomPanelTab: "problems" | "output";
  problemsFilter: "all" | "error" | "warning" | "info";
  themePref: ThemePref;
  themeMode: ThemeMode;
  splitRatio: number; // 0.2 to 0.8 (default 0.5)
  noticeDismissed: boolean;
  saveStatus: "saved" | "saving" | "unsaved";
  lastCompileElapsedMs: number | null;
}

export type StateListener = (state: Readonly<AppState>) => void;

export const ZOOM_STEPS = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
export const DEFAULT_SPLIT_RATIO = 0.5;
export const MIN_SPLIT_RATIO = 0.2;
export const MAX_SPLIT_RATIO = 0.8;
export const SPLIT_KEYBOARD_STEP = 0.05;

/** Pure zoom calculation: step zoom in */
export function calculateZoomIn(currentZoom: number): number {
  if (currentZoom === 0) return 1.0;
  for (const step of ZOOM_STEPS) {
    if (step > currentZoom + 0.01) {
      return step;
    }
  }
  return ZOOM_STEPS[ZOOM_STEPS.length - 1]!;
}

/** Pure zoom calculation: step zoom out */
export function calculateZoomOut(currentZoom: number): number {
  if (currentZoom === 0) return 0.75;
  for (let i = ZOOM_STEPS.length - 1; i >= 0; i--) {
    const step = ZOOM_STEPS[i]!;
    if (step < currentZoom - 0.01) {
      return step;
    }
  }
  return ZOOM_STEPS[0]!;
}

/** Pure splitter keyboard navigation calculation */
export function adjustSplitRatio(
  currentRatio: number,
  delta: number
): number {
  const next = currentRatio + delta;
  return Math.min(MAX_SPLIT_RATIO, Math.max(MIN_SPLIT_RATIO, Math.round(next * 100) / 100));
}

/** Pure export file name helper */
export function getExportFileName(title: string | null | undefined, ext: string): string {
  const cleanTitle = (title ?? "").trim() || "presentation";
  const cleanExt = ext.replace(/^\.+/, "");
  return `${cleanTitle}.${cleanExt}`;
}

export function createInitialState(customProject?: Project): AppState {
  const project = customProject ?? defaultProject();
  return {
    project,
    activeFile: project.entry || "deck.html",
    currentSlide: 1,
    compilerStatus: "loading",
    compilerFailMessage: null,
    buildInfo: null,
    lastCompileResponse: null,
    lastSuccessfulResponse: null,
    isStale: false,
    diagnostics: [],
    showBoxes: false,
    zoom: 0, // 0 means 'fit'
    mobileTab: "editor",
    bottomPanelOpen: false,
    bottomPanelTab: "problems",
    problemsFilter: "all",
    themePref: "system",
    themeMode: resolveTheme("system"),
    splitRatio: DEFAULT_SPLIT_RATIO,
    noticeDismissed: false,
    saveStatus: "saved",
    lastCompileElapsedMs: null,
  };
}

export class AppStore {
  private state: AppState;
  private readonly listeners = new Set<StateListener>();
  private projectMutation: Promise<unknown> = Promise.resolve();
  private projectGeneration = 0;

  constructor(initialState?: AppState) {
    this.state = initialState ?? createInitialState();
  }

  getState(): Readonly<AppState> {
    return this.state;
  }

  getProjectGeneration(): number {
    return this.projectGeneration;
  }

  runProjectMutation<Result>(operation: () => Promise<Result> | Result): Promise<Result> {
    const result = this.projectMutation.then(operation);
    this.projectMutation = result.catch(() => undefined);
    return result;
  }

  installProject(project: Project): void {
    this.projectGeneration++;
    this.setState({ project, activeFile: project.entry, currentSlide: 1 });
  }

  setState(partial: Partial<AppState>): void {
    this.state = { ...this.state, ...partial };
    this.notify();
  }

  subscribe(listener: StateListener): () => void {
    this.listeners.add(listener);
    listener(this.state);
    return () => {
      this.listeners.delete(listener);
    };
  }

  private notify(): void {
    for (const listener of this.listeners) {
      listener(this.state);
    }
  }
}
