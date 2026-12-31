export interface ElementSpec {
  kind: "h1" | "p" | "span" | "row" | "column" | "grid" | "box" | "shape" | "img" | "table" | "tr" | "td" | "chart" | "series";
  id: string;
  attrs?: Record<string, string>;
  text?: string;
  children?: ElementSpec[];
}

export interface DocumentSpec {
  version: 1;
  title: string;
  slides: { id: string; fade?: boolean; notes?: string; children: ElementSpec[] }[];
}

export function buildDocument(json: string): Uint8Array;

export class Presentation {
  constructor(title: string);
  readonly document: DocumentSpec;
  addSlide(slide: DocumentSpec["slides"][number]): DocumentSpec["slides"][number];
  pptxBytes(): Uint8Array;
}
export function exportProject(json: string, strict?: boolean): Uint8Array;
export function previewProject(json: string, strict?: boolean): string[];
