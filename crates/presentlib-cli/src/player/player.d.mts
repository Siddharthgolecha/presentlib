export type LayerMode = "slide" | "morph" | "foreground" | "animation" | "audio";

export interface PlaybackSettings {
  effect: { kind: string; direction: string | null; option: string | null; durationMs: number } | null;
  advance: { onClick: boolean; afterMs: number | null };
  hasAnimations?: boolean;
  hasAudio?: boolean;
}

interface Bounds {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface SlideLink {
  target: number;
  bounds: Bounds;
}

export interface PlaybackArtwork {
  svg: string;
  background: string | null;
  foreground: string | null;
  objects: Array<{
    id: string;
    bounds: Bounds;
    svg: string;
    clusters: Array<{ text: string; word: number; bounds: Bounds }>;
  }>;
  animation?: unknown;
  audio?: {
    transition: string | null;
    background: {source: string; slides: number; loopPlayback: boolean} | null;
    assets: Record<string, {mime: string; data: string}>;
  };
}

export class SlidePlayer {
  constructor(stage: HTMLElement, callbacks: {
    settings(index: number): PlaybackSettings | undefined;
    prepare(revision: number, index: number, mode: LayerMode): Promise<PlaybackArtwork | null>;
    layer(index: number): HTMLElement;
    links?(index: number): readonly SlideLink[] | undefined;
    advance(index: number): void;
    backward?(index: number): void;
    sequential?(index: number, direction: -1 | 1): number | null;
    onError?(error: unknown): void;
  });
  setDeck(revision: number, count: number): void;
  stop(): void;
  show(index: number, forward?: boolean): Promise<void>;
  click(event: MouseEvent): void;
  forward(event?: MouseEvent): void;
  backward(): void;
}
