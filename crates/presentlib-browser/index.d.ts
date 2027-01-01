import { DeckBase, type AuthorOptions } from "./author.js";
import type { SdkRequest } from "./spec.js";
import type { CompileRequest, CompileOutcome, FontInfo, SdkInfo } from "./types.js";
import type { SdkResult } from "./result.js";
export * from "./author.js";
export type { SdkRequest, DocumentSpec, ElementSpec, SlideSpec } from "./spec.js";
export type { CompileRequest, CompileOutcome, FontInfo, SdkInfo };
export class CompileError extends Error {
  constructor(diagnostics: SdkResult["diagnostics"]);
  readonly diagnostics: SdkResult["diagnostics"];
}
export class CompiledDeck {
  private constructor();
  readonly slideCount: number;
  readonly diagnostics: SdkResult["diagnostics"];
  readonly layout?: SdkResult["layout"];
  readonly svgs?: string[];
  readonly pptx?: Uint8Array;
  pptxBytes(): Uint8Array;
  pptxBlob(): Blob;
  boxOf(id: string): NonNullable<SdkResult["layout"]>["slides"][number]["nodes"][number] | undefined;
}
export interface BrowserOptions {
  workerUrl?: string | URL;
  wasmUrl?: string | URL;
  timeoutMs?: number;
}
export class BrowserCompiler {
  constructor(options?: BrowserOptions);
  ready(): Promise<{ sdk: SdkInfo; initMs: number; fonts: FontInfo[] }>;
  compile(request: SdkRequest, options?: {signal?: AbortSignal}): Promise<CompiledDeck>;
  preview(request: CompileRequest): Promise<CompileOutcome>;
  exportPptx(request: CompileRequest): Promise<Uint8Array>;
  addAsset(path: string, data: Uint8Array | ArrayBuffer | Blob): Promise<void>;
  addFont(data: Uint8Array | ArrayBuffer | Blob): Promise<FontInfo[]>;
  dispose(): void;
}
export class Deck extends DeckBase {
  compile(options?: AuthorOptions & {compiler?: BrowserCompiler; signal?: AbortSignal}): Promise<CompiledDeck>;
}
