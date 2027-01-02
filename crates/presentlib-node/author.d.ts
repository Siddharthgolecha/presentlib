import type { DocumentSpec, ElementSpec, SlideSpec, SdkRequest, ChartSeriesSpec } from "./spec";

export interface AuthorOptions extends Pick<SdkRequest, "strict" | "outputs" | "require"> {
  assets?: Record<string, Uint8Array | ArrayBuffer>;
}
export interface BinaryRequest {
  request: SdkRequest;
  assets: Record<string, Uint8Array>;
}
export function binaryRequest(request: Omit<SdkRequest, "assets"> & Pick<AuthorOptions, "assets">): BinaryRequest;

export type Length = number | string;
export interface Frame {
  left?: Length;
  top?: Length;
  width?: Length;
  height?: Length;
  position?: "absolute" | "relative";
}
export interface Motion {
  duration?: number | string;
  direction?: string;
}
export interface SlideMotion extends Motion {
  advanceOnClick?: boolean;
  advanceAfter?: number | string;
}
export interface ElementMotion extends Motion {
  trigger?: "on-click" | "with-previous" | "after-previous";
  order?: number;
  delay?: number | string;
}
export const Transition: Record<"fade" | "push" | "wipe" | "zoom", (options?: SlideMotion) => SlideMotion & {kind: string}>;
export const Animation: Record<"fade" | "flyIn" | "appear" | "zoom", (options?: ElementMotion) => ElementMotion & {kind: string}>;

export interface Theme {
  primary?: string;
  accent?: string;
  background?: string;
  muted?: string;
  text?: string;
}
export interface DeckOptions extends Pick<DocumentSpec, "size" | "author" | "template" | "stylesheet"> {
  theme?: string | Theme;
  transition?: string | (Motion & {kind: string});
}
export interface SlideOptions extends Pick<SlideSpec, "layout" | "notes" | "attrs"> {
  background?: string;
  gap?: Length;
  padding?: Length;
  transition?: string | (SlideMotion & {kind: string});
}
export interface Style extends Frame {
  size?: Length;
  font?: string;
  bold?: boolean;
  italic?: boolean;
  underline?: boolean;
  weight?: string | number;
  background?: string;
  color?: string;
  padding?: Length;
  margin?: Length;
  gap?: Length;
  flex?: number;
  align?: string;
  radius?: Length;
  style?: string;
  class?: string;
}
export interface ElementOptions extends Style {
  id?: string;
  frame?: Frame;
  placeholder?: string;
  animation?: ElementMotion & {kind: string};
  attrs?: ElementSpec["attrs"];
  fill?: string;
  stroke?: string;
  strokeWidth?: Length;
  columns?: number | string;
  title?: string;
  lang?: string;
  layout?: string;
  provider?: string;
  colorScheme?: string;
  href?: string;
  fit?: string;
  crop?: string;
  alt?: string;
  arrow?: string;
  colspan?: number;
  rowspan?: number;
}
export type AuthoredElement = Omit<ElementSpec, "id" | "children"> & {
  id?: string;
  children?: readonly AuthoredElement[];
};
export type Snapshot<T> = T extends object ? { readonly [K in keyof T]: Snapshot<T[K]> } : T;
export interface AuthoredSlide {
  readonly id: string;
  add(...nodes: AuthoredElement[]): this;
  insert(index: number, ...nodes: AuthoredElement[]): this;
  snapshot(): Snapshot<SlideSpec>;
  get(id: string): Snapshot<ElementSpec>;
  update(id: string, changes: ElementOptions & {text?: string}): this;
  move(id: string, index: number): this;
  remove(id: string): this;
}
export class DeckBase {
  constructor(title: string, options?: DeckOptions);
  static fromJSON<T extends DeckBase>(this: new (title: string) => T, data: string | Snapshot<DocumentSpec>): T;
  addSlide(id: string, options?: SlideOptions): AuthoredSlide;
  slide(id: string): AuthoredSlide;
  removeSlide(id: string): this;
  moveSlide(id: string, index: number): this;
  snapshot(): Snapshot<DocumentSpec>;
  toJSON(): DocumentSpec;
  toRequest(options?: AuthorOptions): SdkRequest;
  toBinaryRequest(options?: AuthorOptions): BinaryRequest;
}

export function element(kind: ElementSpec["kind"], options?: ElementOptions, children?: readonly AuthoredElement[], body?: string): AuthoredElement;
type Leaf = (body: string, options?: ElementOptions) => AuthoredElement;
type Group = (options: ElementOptions, ...children: AuthoredElement[]) => AuthoredElement;
export const text: Leaf, h1: Leaf, h2: Leaf, run: Leaf, math: Leaf, codeBlock: Leaf, diagram: Leaf;
export const row: Group, column: Group, grid: Group, stack: Group, card: Group, box: Group, richText: Group;
export function smartArt(options: ElementOptions & {layout: string}, ...items: (AuthoredElement | string)[]): AuthoredElement;
export function shape(kind: string, options?: ElementOptions): AuthoredElement;
export function image(src: string, options?: ElementOptions): AuthoredElement;
export function connector(from: string, to: string, options?: ElementOptions): AuthoredElement;
export function bullets(items: Iterable<string>, options?: ElementOptions): AuthoredElement;
export type Trendline = NonNullable<ChartSeriesSpec["trendlines"]>[number] & {
  displayEq?: boolean;
  displayR2?: boolean;
};
export type ChartSeries = Omit<ChartSeriesSpec, "values" | "show_values" | "error_bars" | "trendlines"> & {
  trendlines?: readonly Trendline[];
  values: Iterable<number>;
  showValues?: boolean;
  errorBars?: ChartSeriesSpec["error_bars"];
};
export interface ChartData {
  categories: Iterable<string>;
  series: readonly ChartSeries[];
}
export const svg: Leaf;
export function icon(name: string, options?: ElementOptions): AuthoredElement;
export function extendedChart(kind: "waterfall" | "funnel" | "treemap" | "sunburst" | "histogram" | "box-whisker",
  items: Iterable<{label:string;value:number;total?:boolean;path?:string;color?:string}>,
  options?: ElementOptions): AuthoredElement;
export interface ChartOptions extends ElementOptions {
  kind?: "column" | "bar" | "stacked-column" | "stacked-bar" | "stacked-column-100" | "stacked-bar-100" |
    "line" | "area" | "stacked-area" | "pie" | "doughnut" | "radar" | "combo";
  legend?: boolean | "left" | "right" | "top" | "bottom";
  dataLabels?: boolean | {visible?: boolean; position?: string; showPercent?: boolean; color?: string; format?: string};
  axes?: readonly {pos: "left" | "right" | "top" | "bottom"; title?:string; visible?:boolean; gridlines?:boolean;
    min?:number; max?:number; scale?:string; logBase?:number; majorUnit?:number; minorUnit?:number;
    gridlineColor?:string; gridlineWidth?:number; gridlineDash?:string; format?:string}[];
  refLines?: readonly {value:number; axis?:string; label?:string; labelSize?:Length; color?:string; dashed?:boolean}[];
  dataTable?: boolean;
  format?: string;
  yMin?: number;
  yMax?: number;
}
export function chart(input: ChartData, options?: ChartOptions, ...children: AuthoredElement[]): AuthoredElement;
export function chartFromRecords<T>(records: Iterable<T>, category: keyof T & string, keys: readonly (keyof T & string)[]): ChartData;
export type TableCell = string | number | (ElementOptions & {text:string});
export interface TableOptions extends ElementOptions {
  headers?: readonly TableCell[];
  footer?: readonly TableCell[];
  widths?: readonly Length[];
}
export function table(rows: Iterable<readonly TableCell[]>, options?: TableOptions): AuthoredElement;
export function tableFromRecords<T>(records: Iterable<T>, keys: readonly (keyof T & string)[], options?: TableOptions): AuthoredElement;
export function kpiCard(label: string, value: string, options?: ElementOptions): AuthoredElement;
export function section(title: string, subtitle: string, options?: ElementOptions): AuthoredElement;
export function comparison(left: AuthoredElement, right: AuthoredElement, options?: ElementOptions): AuthoredElement;
export function callout(title: string, body: string, options?: ElementOptions): AuthoredElement;
