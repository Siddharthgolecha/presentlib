/**
 * playground/src/ui/preview-pane.ts
 *
 * Right preview pane: toolbar, compiling indicator, stale preview banner,
 * inline sanitized SVG slide stage, thumbnails strip, and fullscreen presentation mode.
 */

import { AppStore, calculateZoomIn, calculateZoomOut } from "./state";
import { sanitizeSvg } from "./lib/sanitize-svg";
import { SlidePlayer } from "../../../crates/presentlib-cli/src/player/player.mjs";
import type { LayerMode, PlaybackArtwork } from "../../../crates/presentlib-cli/src/player/player.mjs";
import type { CompileResponse } from "../sdk/types";
import "../../../crates/presentlib-cli/src/player/transitions.css";

export interface PreviewPaneCallbacks {
  onToggleBoxes(): void;
  onSlideChange(slideIndex: number): void;
  preparePlayback?(revision: number, index: number, mode: LayerMode): Promise<PlaybackArtwork>;
  onPlaybackError?(): void;
}

export class PreviewPane {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private readonly callbacks: PreviewPaneCallbacks;

  private compilingBar!: HTMLElement;
  private staleBanner!: HTMLElement;
  private stage!: HTMLElement;
  private slideContainer!: HTMLElement;
  private thumbnailsStrip!: HTMLElement;
  private slideLabel!: HTMLElement;
  private zoomLabel!: HTMLElement;
  private boxesBtn!: HTMLElement;
  private prevBtn!: HTMLElement;
  private nextBtn!: HTMLElement;
  private fullscreenCounter!: HTMLElement;
  private readonly player: SlidePlayer;
  private presentation: CompileResponse | null = null;
  private forward = false;
  private fullscreenCounterTimer: ReturnType<typeof setTimeout> | null = null;

  constructor(store: AppStore, callbacks: PreviewPaneCallbacks) {
    this.store = store;
    this.callbacks = callbacks;

    this.element = document.createElement("div");
    this.element.className = "pane pane-preview";
    this.element.setAttribute("role", "region");
    this.element.setAttribute("aria-label", "Slide preview");

    this.initDOM();
    this.player = new SlidePlayer(this.slideContainer, {
      settings: index => this.presentation?.playback?.[index],
      links: index => this.presentation?.slideLinks?.[index],
      layer: index => this.svgLayer(this.presentation?.svgs[index] ?? "", index),
      prepare: async (revision, index, mode) => {
        if (!this.callbacks.preparePlayback) throw new Error("Playback artwork is unavailable");
        const artwork = await this.callbacks.preparePlayback(revision, index, mode);
        if (mode === "audio") return artwork;
        const sanitize = (svg: string, label: string) => sanitizeSvg(svg, {idPrefix: label}).svg;
        return {
          svg: sanitize(artwork.svg,"art-"),
          background: artwork.background && sanitize(artwork.background,"bg-"),
          foreground: artwork.foreground && sanitize(artwork.foreground,"fg-"),
          objects: artwork.objects.map((object,i) => ({...object, svg: sanitize(object.svg,`object-${i}-`)})),
          animation: artwork.animation,
        };
      },
      advance: index => this.navigateForward(index+1),
      backward: index => {
        this.callbacks.onSlideChange(index+1);
        this.showFullscreenCounter();
      },
      onError: () => this.callbacks.onPlaybackError?.(),
    });
    this.bindEvents();

    this.store.subscribe((state) => {
      this.updateCompilingBar(state);
      this.updateToolbar(state);
      this.updateStaleBanner(state);
      this.updatePreview(state);
      this.updateThumbnails(state);
    });
  }

  private initDOM(): void {
    const container = document.createElement("div");
    container.className = "preview-pane-container";

    // Compiling progress bar
    this.compilingBar = document.createElement("div");
    this.compilingBar.className = "compiling-bar";
    container.appendChild(this.compilingBar);

    // Toolbar
    const toolbar = document.createElement("div");
    toolbar.className = "preview-toolbar";

    // Left group: Slide navigation
    const navGroup = document.createElement("div");
    navGroup.className = "toolbar-group";

    this.prevBtn = document.createElement("button");
    this.prevBtn.className = "toolbar-btn";
    this.prevBtn.setAttribute("data-testid", "prev-slide");
    this.prevBtn.setAttribute("aria-label", "Previous slide");
    this.prevBtn.title = "Previous slide (Alt+Left)";
    this.prevBtn.innerHTML = "&larr;";
    navGroup.appendChild(this.prevBtn);

    this.slideLabel = document.createElement("span");
    this.slideLabel.className = "slide-counter";
    this.slideLabel.setAttribute("data-testid", "slide-label");
    this.slideLabel.textContent = "1 / 1";
    navGroup.appendChild(this.slideLabel);

    this.nextBtn = document.createElement("button");
    this.nextBtn.className = "toolbar-btn";
    this.nextBtn.setAttribute("data-testid", "next-slide");
    this.nextBtn.setAttribute("aria-label", "Next slide");
    this.nextBtn.title = "Next slide (Alt+Right)";
    this.nextBtn.innerHTML = "&rarr;";
    navGroup.appendChild(this.nextBtn);

    toolbar.appendChild(navGroup);

    // Right group: Zoom, Boxes, Fullscreen
    const toolGroup = document.createElement("div");
    toolGroup.className = "toolbar-group";

    const zoomOutBtn = document.createElement("button");
    zoomOutBtn.className = "toolbar-btn";
    zoomOutBtn.setAttribute("data-testid", "zoom-out");
    zoomOutBtn.setAttribute("aria-label", "Zoom out");
    zoomOutBtn.title = "Zoom out (Alt+-)";
    zoomOutBtn.innerHTML = "&minus;";
    zoomOutBtn.addEventListener("click", () => {
      const nextZoom = calculateZoomOut(this.store.getState().zoom);
      this.store.setState({ zoom: nextZoom });
    });
    toolGroup.appendChild(zoomOutBtn);

    this.zoomLabel = document.createElement("span");
    this.zoomLabel.className = "zoom-label";
    this.zoomLabel.textContent = "Fit";
    toolGroup.appendChild(this.zoomLabel);

    const zoomInBtn = document.createElement("button");
    zoomInBtn.className = "toolbar-btn";
    zoomInBtn.setAttribute("data-testid", "zoom-in");
    zoomInBtn.setAttribute("aria-label", "Zoom in");
    zoomInBtn.title = "Zoom in (Alt+=)";
    zoomInBtn.innerHTML = "+";
    zoomInBtn.addEventListener("click", () => {
      const nextZoom = calculateZoomIn(this.store.getState().zoom);
      this.store.setState({ zoom: nextZoom });
    });
    toolGroup.appendChild(zoomInBtn);

    const zoomFitBtn = document.createElement("button");
    zoomFitBtn.className = "toolbar-btn";
    zoomFitBtn.setAttribute("data-testid", "zoom-fit");
    zoomFitBtn.setAttribute("aria-label", "Fit slide to view");
    zoomFitBtn.title = "Fit slide to view (Alt+0)";
    zoomFitBtn.textContent = "Fit";
    zoomFitBtn.addEventListener("click", () => {
      this.store.setState({ zoom: 0 }); // 0 means fit
    });
    toolGroup.appendChild(zoomFitBtn);

    this.boxesBtn = document.createElement("button");
    this.boxesBtn.className = "toolbar-btn";
    this.boxesBtn.setAttribute("data-testid", "toggle-boxes");
    this.boxesBtn.setAttribute("aria-label", "Toggle layout boxes overlay");
    this.boxesBtn.title = "Toggle layout boxes overlay";
    this.boxesBtn.textContent = "Boxes";
    this.boxesBtn.addEventListener("click", () => {
      this.callbacks.onToggleBoxes();
    });
    toolGroup.appendChild(this.boxesBtn);

    const fsBtn = document.createElement("button");
    fsBtn.className = "toolbar-btn";
    fsBtn.setAttribute("data-testid", "fullscreen");
    fsBtn.setAttribute("aria-label", "Fullscreen presentation mode");
    fsBtn.title = "Fullscreen presentation mode (Alt+Enter)";
    fsBtn.innerHTML = "&#x26F6;";
    fsBtn.addEventListener("click", () => this.toggleFullscreen());
    toolGroup.appendChild(fsBtn);

    toolbar.appendChild(toolGroup);
    container.appendChild(toolbar);

    // Stale banner
    this.staleBanner = document.createElement("div");
    this.staleBanner.className = "preview-stale-banner";
    this.staleBanner.setAttribute("data-testid", "preview-stale");
    this.staleBanner.innerHTML = "<span>⚠️ Showing last successful build</span>";
    container.appendChild(this.staleBanner);

    // Stage
    this.stage = document.createElement("div");
    this.stage.className = "preview-stage";

    this.slideContainer = document.createElement("div");
    this.slideContainer.className = "slide-container";
    this.slideContainer.setAttribute("data-testid", "preview");
    this.stage.appendChild(this.slideContainer);

    this.fullscreenCounter = document.createElement("div");
    this.fullscreenCounter.className = "fullscreen-slide-counter";
    this.fullscreenCounter.textContent = "1 / 1";
    this.stage.appendChild(this.fullscreenCounter);

    container.appendChild(this.stage);

    // Thumbnails strip
    this.thumbnailsStrip = document.createElement("div");
    this.thumbnailsStrip.className = "thumbnails-strip";
    this.thumbnailsStrip.setAttribute("role", "tablist");
    this.thumbnailsStrip.setAttribute("aria-label", "Slide thumbnails");
    container.appendChild(this.thumbnailsStrip);

    this.element.appendChild(container);
  }

  private navigateForward(slide: number): void {
    this.forward = true;
    this.callbacks.onSlideChange(slide);
    this.showFullscreenCounter();
  }

  private bindEvents(): void {
    document.addEventListener("fullscreenchange", () => this.updatePreview(this.store.getState()));
    this.stage.addEventListener("click", (event) => {
      if (document.fullscreenElement === this.stage) this.player.click(event);
    });
    this.prevBtn.addEventListener("click", () => {
      const state = this.store.getState();
      if (state.currentSlide > 1) {
        this.callbacks.onSlideChange(state.currentSlide - 1);
      }
    });

    this.nextBtn.addEventListener("click", () => {
      const state = this.store.getState();
      const total = this.getSlideCount(state);
      if (state.currentSlide < total) {
        this.callbacks.onSlideChange(state.currentSlide + 1);
      }
    });

    // Fullscreen keyboard navigation
    document.addEventListener("keydown", (e) => {
      if (document.fullscreenElement === this.stage) {
        if (e.key === " " && e.target instanceof HTMLButtonElement) return;
        const state = this.store.getState();
        const total = this.getSlideCount(state);

        if (e.key === "ArrowRight" || e.key === " " || e.key === "PageDown") {
          e.preventDefault();
          this.player.forward();
        } else if (e.key === "ArrowLeft" || e.key === "PageUp") {
          e.preventDefault();
          this.player.backward();
        } else if (e.key === "Home") {
          e.preventDefault();
          this.callbacks.onSlideChange(1);
          this.showFullscreenCounter();
        } else if (e.key === "End") {
          e.preventDefault();
          this.callbacks.onSlideChange(total);
          this.showFullscreenCounter();
        }
      }
    });

    // Resize observer to handle 'fit' zoom mode
    const ro = new ResizeObserver(() => {
      if (this.store.getState().zoom === 0) {
        this.applyFitZoom();
      }
    });
    ro.observe(this.stage);
  }

  private toggleFullscreen(): void {
    if (!document.fullscreenElement) {
      void this.stage.requestFullscreen?.();
    } else {
      void document.exitFullscreen?.();
    }
  }

  private showFullscreenCounter(): void {
    this.fullscreenCounter.classList.add("active");
    if (this.fullscreenCounterTimer) {
      clearTimeout(this.fullscreenCounterTimer);
    }
    this.fullscreenCounterTimer = setTimeout(() => {
      this.fullscreenCounter.classList.remove("active");
    }, 1500);
  }

  private getSlideCount(state: Readonly<import("./state").AppState>): number {
    const res = state.lastCompileResponse?.ok ? state.lastCompileResponse : state.lastSuccessfulResponse;
    return res ? (res.svgs.length || res.slideCount || 1) : 1;
  }

  private updateCompilingBar(state: Readonly<import("./state").AppState>): void {
    if (state.compilerStatus === "compiling") {
      this.compilingBar.classList.add("active");
    } else {
      this.compilingBar.classList.remove("active");
    }
  }

  private updateToolbar(state: Readonly<import("./state").AppState>): void {
    const total = this.getSlideCount(state);
    this.slideLabel.textContent = `${state.currentSlide} / ${total}`;
    this.fullscreenCounter.textContent = `${state.currentSlide} / ${total}`;

    (this.prevBtn as HTMLButtonElement).disabled = state.currentSlide <= 1;
    (this.nextBtn as HTMLButtonElement).disabled = state.currentSlide >= total;

    if (state.zoom === 0) {
      this.zoomLabel.textContent = "100%";
      (this.element.querySelector('[data-testid="zoom-fit"]') as HTMLElement | null)?.classList.add("active");
    } else {
      this.zoomLabel.textContent = `${Math.round(state.zoom * 100)}%`;
      (this.element.querySelector('[data-testid="zoom-fit"]') as HTMLElement | null)?.classList.remove("active");
    }

    if (state.showBoxes) {
      this.boxesBtn.classList.add("active");
    } else {
      this.boxesBtn.classList.remove("active");
    }
  }

  private updateStaleBanner(state: Readonly<import("./state").AppState>): void {
    if (state.isStale) {
      this.staleBanner.classList.add("visible");
      this.stage.classList.add("stale");
    } else {
      this.staleBanner.classList.remove("visible");
      this.stage.classList.remove("stale");
    }
  }

  private svgLayer(rawSvg: string, slideIndex: number): HTMLElement {
    const sanitized = sanitizeSvg(rawSvg, { idPrefix: `s${slideIndex+1}-` });
    const wrapper = document.createElement("div");
    wrapper.className = "slide-svg-wrapper";
    wrapper.innerHTML = sanitized.svg;
    return wrapper;
  }

  private updatePreview(state: Readonly<import("./state").AppState>): void {
    const res = state.lastCompileResponse?.ok
      ? state.lastCompileResponse
      : state.lastSuccessfulResponse;

    if (!res || !res.svgs || res.svgs.length === 0) {
      if (this.presentation) this.player.stop();
      this.presentation = null;
      const placeholder = document.createElement("div");
      placeholder.className = "preview-placeholder";
      const title = document.createElement("span");
      if (state.compilerStatus === "failed") {
        title.textContent = "Compiler failed to load";
        const detail = document.createElement("span");
        detail.style.fontSize = "11px";
        detail.style.color = "var(--text-muted)";
        detail.textContent = state.compilerFailMessage || "";
        placeholder.append(title, detail);
      } else {
        title.textContent = "Compiling presentation...";
        placeholder.appendChild(title);
      }
      this.slideContainer.replaceChildren(placeholder);
      return;
    }

    const slideIndex = Math.min(state.currentSlide, res.svgs.length) - 1;
    if (document.fullscreenElement === this.stage && res.ok && !state.isStale && state.compilerStatus !== "compiling") {
      if (this.presentation !== res) this.player.stop();
      this.presentation = res;
      this.player.setDeck(res.revision ?? 0,res.svgs.length);
      void this.player.show(slideIndex,this.forward);
    } else {
      if (this.presentation) this.player.stop();
      this.presentation = null;
      this.slideContainer.replaceChildren(this.svgLayer(res.svgs[slideIndex] ?? "",slideIndex));
    }
    this.forward = false;

    // Size aspect ratio
    const width = res.width || 720;
    const height = res.height || 405;
    const aspectRatio = width / height;

    this.slideContainer.style.aspectRatio = `${width} / ${height}`;

    if (state.zoom === 0) {
      this.applyFitZoom(aspectRatio);
    } else {
      this.slideContainer.style.width = `${width * state.zoom * 1.2}px`;
      this.slideContainer.style.height = `${height * state.zoom * 1.2}px`;
      this.slideContainer.style.maxWidth = "none";
      this.slideContainer.style.maxHeight = "none";
    }
  }

  private applyFitZoom(aspectRatio?: number): void {
    const stageWidth = this.stage.clientWidth - 32;
    const stageHeight = this.stage.clientHeight - 32;
    if (stageWidth <= 0 || stageHeight <= 0) return;

    this.slideContainer.style.maxWidth = "100%";
    this.slideContainer.style.maxHeight = "100%";

    const ratio = aspectRatio || (16 / 9);
    if (stageWidth / stageHeight > ratio) {
      this.slideContainer.style.height = `${stageHeight}px`;
      this.slideContainer.style.width = `${stageHeight * ratio}px`;
    } else {
      this.slideContainer.style.width = `${stageWidth}px`;
      this.slideContainer.style.height = `${stageWidth / ratio}px`;
    }
  }

  private updateThumbnails(state: Readonly<import("./state").AppState>): void {
    const res = state.lastCompileResponse?.ok
      ? state.lastCompileResponse
      : state.lastSuccessfulResponse;

    if (!res || !res.svgs || res.svgs.length <= 1) {
      this.thumbnailsStrip.style.display = "none";
      return;
    }

    this.thumbnailsStrip.style.display = "flex";
    this.thumbnailsStrip.innerHTML = "";

    const total = res.svgs.length;

    for (let i = 0; i < total; i++) {
      const slideNum = i + 1;
      const thumb = document.createElement("button");
      thumb.className = `thumb-item ${slideNum === state.currentSlide ? "active" : ""}`;
      thumb.setAttribute("role", "tab");
      thumb.setAttribute("aria-selected", slideNum === state.currentSlide ? "true" : "false");
      thumb.setAttribute("data-testid", `thumb-${slideNum}`);
      thumb.setAttribute("aria-label", `Slide ${slideNum}`);

      const rawSvg = res.svgs[i] || "";
      const sanitized = sanitizeSvg(rawSvg, { idPrefix: `t${slideNum}-` });
      thumb.innerHTML = sanitized.svg;

      const badge = document.createElement("span");
      badge.className = "thumb-badge";
      badge.textContent = String(slideNum);
      thumb.appendChild(badge);

      thumb.addEventListener("click", () => {
        this.callbacks.onSlideChange(slideNum);
      });

      this.thumbnailsStrip.appendChild(thumb);
    }
  }
}
