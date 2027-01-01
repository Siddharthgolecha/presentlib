import type { LayerMode, PlaybackSettings, SlideLink } from "../../../crates/presentlib-cli/src/player/player.mjs";

// Shared types for the presentlib browser SDK. Mirrors playground/CONTRACT.md; change both together.

export type Severity = "error" | "warning" | "info";

export interface Diagnostic {
  severity: Severity;
  /** Stable kebab-case id, e.g. "html-parse", "css-parse", "unsupported-script", "layout-overflow". */
  code: string;
  message: string;
  file: string | null;
  /** 1-based. */
  line: number | null;
  /** 1-based. */
  column: number | null;
  /** 1-based. */
  slide: number | null;
  nodeId: string | null;
}

export interface CompileRequest {
  /** Project path of the main HTML file. Defaults to "deck.html". */
  entry: string;
  /** UTF-8 text files by project-relative path. */
  files: Record<string, string>;
  /** Use the isolated QuickJS worker (default), or send source directly to the static compiler. */
  scriptMode?: "isolated" | "disabled";
  showBoxes?: boolean;
}

export interface Timings {
  parseMs: number | null;
  styleMs: number | null;
  layoutMs: number | null;
  svgMs: number | null;
  totalMs: number | null;
}

export interface CompileResponse {
  ok: boolean;
  svgs: string[];
  /** Browser-only model bounds and initial rotations; static SVG output remains the poster. */
  modelPreviews?: ModelPreview[];
  playback?: PlaybackSettings[];
  slideLinks?: SlideLink[][];
  revision?: number;
  diagnostics: Diagnostic[];
  slideCount: number;
  /** Slide size in points. */
  width: number;
  height: number;
  title: string | null;
  timings: Timings;
  fonts: { used: string[]; substituted: { requested: string; actual: string }[] };
}

export interface ModelPreview {
  /** Zero-based index into `CompileResponse.svgs`. */
  slideIndex: number;
  /** Project-relative path to a self-contained binary glTF asset. */
  src: string;
  /** Project-relative PNG fallback path, used to identify its SVG image unambiguously. */
  poster: string;
  x: number;
  y: number;
  width: number;
  height: number;
  rotation: { pitch: number; yaw: number; roll: number };
  /** True when this model has a native PowerPoint camera that the browser does not yet reproduce. */
  nativeView: boolean;
}

export interface BuildInfo {
  version: string;
  commit: string;
  dirty?: boolean;
  profile: string;
  target: string;
  builtAt?: string;
}

export interface FontInfo {
  family: string;
  weight: number;
  italic: boolean;
  monospaced: boolean;
  /** "bundled" for fonts embedded in the WASM binary, "user" for uploaded fonts. */
  source: "bundled" | "user";
  bytes: number;
}

export interface InspectNode {
  id: string | null;
  tag: string;
  line: number | null;
  column: number | null;
  x: number;
  y: number;
  width: number;
  height: number;
  kind: string;
}
export interface Inspection {
  slides: { index: number; width: number; height: number; nodes: InspectNode[] }[];
}

export type CompilerStatus = "loading" | "idle" | "compiling" | "recovering" | "failed";

export type CompileOutcome =
  | { kind: "ok"; response: CompileResponse; elapsedMs: number; requestId: number }
  | { kind: "stale"; requestId: number }
  | { kind: "error"; response?: CompileResponse; diagnostics: Diagnostic[]; requestId: number };

export interface SdkInfo {
  engine: string;
  schemaVersion: number;
  capabilities: string[];
  security: string;
  scripts: boolean;
  filesystem: boolean;
  fonts: string;
}

export type WorkerRequest =
  | { type: "init"; id: number; wasmUrl?: string; debug?: boolean }
  | { type: "compile"; id: number; request: CompileRequest }
  | { type: "sdkCompile"; id: number; json: string; binary?: boolean }
  | { type: "pptx"; id: number; request: CompileRequest | { document: unknown } }
  | { type: "preparePlayback"; id: number; revision: number; index: number; mode: LayerMode }
  | { type: "addAsset"; id: number; path: string; bytes: ArrayBuffer }
  | { type: "removeAsset"; id: number; path: string }
  | { type: "clearAssets"; id: number }
  | { type: "replaceAssets"; id: number; assets: { path: string; bytes: ArrayBuffer }[] }
  | { type: "addFont"; id: number; bytes: ArrayBuffer }
  | { type: "inspect"; id: number; request: CompileRequest }
  | { type: "debugTrap"; id: number }
  | { type: "debugHang"; id: number };

export type WorkerResponse =
  | { type: "ready"; id: number; sdk?: SdkInfo; info: BuildInfo; fonts: FontInfo[]; initMs: number }
  | { type: "compiled"; id: number; response: CompileResponse; elapsedMs: number }
  | { type: "pptx"; id: number; bytes: ArrayBuffer; diagnostics: Diagnostic[] }
  | { type: "inspected"; id: number; inspection: Inspection }
  | { type: "ok"; id: number; data?: unknown }
  | {
      type: "failure";
      id: number;
      kind: "load" | "trap" | "rejected";
      message: string;
      diagnostics?: Diagnostic[];
    };

export interface ExampleProject {
  id: string;
  title: string;
  summary: string;
  category: string;
  entry: string;
  files: Record<string, string>;
}

export interface Project {
  name: string;
  entry: string;
  files: Record<string, string>;
  assets: Record<string, Uint8Array>;
  exampleId: string | null;
  updatedAt: number;
}
