export type LayerMode = "slide" | "morph" | "foreground" | "animation";

export interface PlaybackSettings {
  effect: { kind: string; direction: string | null; option: string | null; durationMs: number } | null;
  advance: { onClick: boolean; afterMs: number | null };
  hasAnimations?: boolean;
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
}

export class SlidePlayer {
  constructor(stage: HTMLElement, callbacks: {
    settings(index: number): PlaybackSettings | undefined;
    prepare(revision: number, index: number, mode: LayerMode): Promise<PlaybackArtwork | null>;
    layer(index: number): HTMLElement;
    links?(index: number): readonly SlideLink[] | undefined;
    advance(index: number): void;
    backward?(index: number): void;
    onError?(error: unknown): void;
  });
  setDeck(revision: number, count: number): void;
  stop(): void;
  show(index: number, forward?: boolean): Promise<void>;
  click(event: MouseEvent): void;
  forward(event?: MouseEvent): void;
  backward(): void;
}
