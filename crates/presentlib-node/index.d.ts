import type { DocumentSpec, ElementSpec, SlideSpec, SdkRequest } from "./spec";
export type { DocumentSpec, ElementSpec, SlideSpec, SdkRequest } from "./spec";

export function buildDocument(json: string): Uint8Array;

export class Container {
  readonly children: ElementSpec[];
  add(element: ElementSpec):ElementSpec;
  addTitle(id:string,text:string):ElementSpec;
  addText(id:string,text:string,attrs?:Record<string,string>):ElementSpec;
  row(id:string,attrs?:Record<string,string>):Container;
  column(id:string,attrs?:Record<string,string>):Container;
  grid(id:string,attrs?:Record<string,string>):Container;
}

export class Slide extends Container {
  constructor(slide: SlideSpec);
  readonly spec:DocumentSpec["slides"][number];
}
export class Presentation {
  constructor(title: string);
  readonly document: DocumentSpec;
  addSlide(id: string): Slide;
  addSlide(slide: DocumentSpec["slides"][number]): DocumentSpec["slides"][number];
  compile(options?: Omit<SdkRequest,"version"|"input">):Promise<SdkResult>;
  pptxBytes(): Uint8Array;
}
export function exportProject(json: string, strict?: boolean): Uint8Array;
export function previewProject(json: string, strict?: boolean): string[];

export interface SdkResult {
  version: 1;
  ok: boolean;
  diagnostics: Array<{ severity: "error" | "warning" | "info"; code: string; message: string; file: string | null; line:number|null; column:number|null; slide:number|null; nodeId: string | null }>;
  slideCount: number;
  pptxBase64?: string;
  svgs?: string[];
  layout?: { slides: Array<{index:number; width:number; height:number; nodes:Array<{id:string|null; tag:string; kind:string; line:number|null; column:number|null; x:number; y:number; width:number; height:number}>}> };
}

export function compileRequest(json:string): string;
export function compile(request:SdkRequest): Promise<SdkResult>;

export function capabilities(): {engine:string; schemaVersion:1; capabilities:string[]; security:"untrusted"; scripts:false; filesystem:false; fonts:"bundled"};

export * from "./author";
import { DeckBase, type AuthorOptions } from "./author";

export interface Box {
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
  slides: Array<{index: number; width: number; height: number; nodes: Box[]}>;
}

export interface CompileOptions extends AuthorOptions {
  /** Pass a Node AbortSignal. */
  signal?: {
    readonly aborted: boolean;
    addEventListener(type: "abort", listener: () => void, options?: {once?: boolean}): void;
    removeEventListener(type: "abort", listener: () => void): void;
  };
}

export type ProjectRequest = Omit<SdkRequest, "assets"> & Pick<AuthorOptions, "assets">;

export class CompileError extends Error {
  constructor(code: string, message: string, diagnostics?: SdkResult["diagnostics"], cause?: unknown);
  readonly code: string;
  readonly diagnostics: SdkResult["diagnostics"];
}

export class CompiledDeck {
  private constructor();
  readonly slideCount: number;
  readonly diagnostics: SdkResult["diagnostics"];
  readonly layout?: Inspection;
  readonly svgs?: string[];
  readonly pptx?: Uint8Array;
  boxOf(id: string): Box | undefined;
  pptxBytes(): Uint8Array;
  savePptx(path: string): Promise<void>;
  /** Writes to and ends a Node Writable stream. */
  writePptx(stream: {
    write(chunk: Uint8Array): boolean;
    end(): unknown;
    destroy(error?: Error): unknown;
  }): Promise<void>;
}

export class Deck extends DeckBase {
  compile(options?: CompileOptions): Promise<CompiledDeck>;
}

export class Compiler {
  constructor(options?: {concurrency?: number; maxQueued?: number});
  compile(deck: DeckBase, options?: CompileOptions): Promise<CompiledDeck>;
  compileRequest(request: ProjectRequest, options?: Pick<CompileOptions, "signal">): Promise<CompiledDeck>;
  close(): void;
}

export function compileDeck(request: ProjectRequest, options?: Pick<CompileOptions, "signal">): Promise<CompiledDeck>;
