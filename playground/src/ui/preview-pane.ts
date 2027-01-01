/**
 * playground/src/ui/preview-pane.ts
 *
 * Right preview pane: toolbar, compiling indicator, stale preview banner,
 * inline sanitized SVG slide stage, thumbnails strip, and fullscreen presentation mode.
 */

import { AppStore, calculateZoomIn, calculateZoomOut } from "./state";
import type { AppState } from "./state";
import { sanitizeSvg } from "./lib/sanitize-svg";
import { Model3dPreviewLayer } from "./model3d-preview";
import { SlidePlayer } from "../../../crates/presentlib-cli/src/player/player.mjs";
import type { LayerMode, PlaybackArtwork } from "../../../crates/presentlib-cli/src/player/player.mjs";
import type { CompileResponse } from "../sdk/types";
import { icon, setIconLabel } from "./icons";
import "../../../crates/presentlib-cli/src/player/transitions.css";

export interface PreviewPaneCallbacks {
  onToggleBoxes(): void;
  onSlideChange(slideIndex: number): void;
  preparePlayback?(revision: number, index: number, mode: LayerMode): Promise<PlaybackArtwork>;
  onPlaybackError?(error: unknown): void;
  /** Opens the problems panel from the stale-preview banner. */
  onShowProblems?(): void;
}

function previewResponse(state: Readonly<AppState>): CompileResponse | null {
  return state.lastCompileResponse?.ok ? state.lastCompileResponse : state.lastSuccessfulResponse;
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
  private zoomFitBtn!: HTMLElement;
  private prevBtn!: HTMLElement;
  private nextBtn!: HTMLElement;
  private fullscreenCounter!: HTMLElement;
  private readonly player: SlidePlayer;
  private readonly model3dPreview: Model3dPreviewLayer;
  private presentation: CompileResponse | null = null;
  private presentationShow: { response: CompileResponse; slideIndex: number; promise: Promise<void> } | null = null;
  private presentationSettled: { response: CompileResponse; slideIndex: number } | null = null;
  private staticSlide: { index: number; svg: string } | null = null;
  private forward = false;
  private fullscreenCounterTimer: ReturnType<typeof setTimeout> | null = null;
  /** Zoom factor the slide is drawn at in Fit mode, in the same units as `state.zoom`. */
  private fitZoom = 1;
  /** Slide width in points, for working out the fitted zoom. */
  private slideWidth = 720;
  private slideAspectRatio = 16 / 9;
  /** The response the thumbnails were last built from. */
  private thumbsFor: CompileResponse | null = null;

  constructor(store: AppStore, callbacks: PreviewPaneCallbacks) {
    this.store = store;
    this.callbacks = callbacks;

    this.element = document.createElement("div");
    this.element.className = "pane pane-preview";
    this.element.setAttribute("role", "region");
    this.element.setAttribute("aria-label", "Slide preview");

    this.initDOM();
    this.model3dPreview = new Model3dPreviewLayer();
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
      onError: (error: unknown) => this.callbacks.onPlaybackError?.(error),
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

    // Left group: slide navigation
    const navGroup = document.createElement("div");
    navGroup.className = "toolbar-group";

    this.prevBtn = this.toolbarButton("prev-slide", "Previous slide", "Previous slide (Alt+Left)");
    this.prevBtn.classList.add("toolbar-btn-icon");
    this.prevBtn.appendChild(icon("chevron-left"));
    navGroup.appendChild(this.prevBtn);

    this.slideLabel = document.createElement("span");
    this.slideLabel.className = "slide-counter num";
    this.slideLabel.setAttribute("data-testid", "slide-label");
    this.slideLabel.textContent = "1 / 1";
    navGroup.appendChild(this.slideLabel);

    this.nextBtn = this.toolbarButton("next-slide", "Next slide", "Next slide (Alt+Right)");
    this.nextBtn.classList.add("toolbar-btn-icon");
    this.nextBtn.appendChild(icon("chevron-right"));
    navGroup.appendChild(this.nextBtn);

    toolbar.appendChild(navGroup);

    // Right group: zoom, fit, boxes, present
    const toolGroup = document.createElement("div");
    toolGroup.className = "toolbar-group";

    const zoomSegment = document.createElement("div");
    zoomSegment.className = "zoom-segment";
    zoomSegment.setAttribute("role", "group");
    zoomSegment.setAttribute("aria-label", "Zoom");

    const zoomOutBtn = this.toolbarButton("zoom-out", "Zoom out", "Zoom out (Alt+-)");
    zoomOutBtn.classList.add("toolbar-btn-icon");
    zoomOutBtn.appendChild(icon("minus", 14));
    zoomOutBtn.addEventListener("click", () => {
      this.store.setState({ zoom: calculateZoomOut(this.effectiveZoom()) });
    });
    zoomSegment.appendChild(zoomOutBtn);

    this.zoomLabel = document.createElement("span");
    this.zoomLabel.className = "zoom-label num";
    this.zoomLabel.textContent = "100%";
    zoomSegment.appendChild(this.zoomLabel);

    const zoomInBtn = this.toolbarButton("zoom-in", "Zoom in", "Zoom in (Alt+=)");
    zoomInBtn.classList.add("toolbar-btn-icon");
    zoomInBtn.appendChild(icon("plus", 14));
    zoomInBtn.addEventListener("click", () => {
      this.store.setState({ zoom: calculateZoomIn(this.effectiveZoom()) });
    });
    zoomSegment.appendChild(zoomInBtn);
    toolGroup.appendChild(zoomSegment);

    this.zoomFitBtn = this.toolbarButton("zoom-fit", "Fit slide to view", "Fit slide to view (Alt+0)");
    this.zoomFitBtn.textContent = "Fit";
    this.zoomFitBtn.addEventListener("click", () => {
      this.store.setState({ zoom: 0 }); // 0 means fit
    });
    toolGroup.appendChild(this.zoomFitBtn);

    this.boxesBtn = this.toolbarButton("toggle-boxes", "Toggle layout boxes overlay", "Show the layout box of every element");
    setIconLabel(this.boxesBtn, "layers", "Boxes", 14);
    this.boxesBtn.addEventListener("click", () => {
      this.callbacks.onToggleBoxes();
    });
    toolGroup.appendChild(this.boxesBtn);

    const presentBtn = this.toolbarButton("fullscreen", "Present fullscreen", "Present fullscreen (Alt+Enter)");
    setIconLabel(presentBtn, "play", "Present", 14);
    presentBtn.addEventListener("click", () => this.toggleFullscreen());
    toolGroup.appendChild(presentBtn);

    toolbar.appendChild(toolGroup);
    container.appendChild(toolbar);

    // Stale banner: the last good build stays on screen while the source has errors.
    this.staleBanner = document.createElement("div");
    this.staleBanner.className = "preview-stale-banner";
    this.staleBanner.setAttribute("data-testid", "preview-stale");
    const staleText = document.createElement("span");
    staleText.className = "preview-stale-text";
    staleText.append(icon("alert-triangle", 14), document.createTextNode("Showing the last successful build."));
    const staleBtn = document.createElement("button");
    staleBtn.type = "button";
    staleBtn.className = "preview-stale-action";
    staleBtn.textContent = "View problems";
    staleBtn.addEventListener("click", () => this.callbacks.onShowProblems?.());
    this.staleBanner.append(staleText, staleBtn);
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

  private toolbarButton(testId: string, label: string, title: string): HTMLButtonElement {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "toolbar-btn";
    btn.setAttribute("data-testid", testId);
    btn.setAttribute("aria-label", label);
    btn.title = title;
    return btn;
  }

  /** The zoom the slide is drawn at now; in Fit mode that is the fitted factor. */
  private effectiveZoom(): number {
    const zoom = this.store.getState().zoom;
    return zoom === 0 ? this.fitZoom : zoom;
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

  private getSlideCount(state: Readonly<AppState>): number {
    const res = previewResponse(state);
    return res ? (res.svgs.length || res.slideCount || 1) : 1;
  }

  private updateCompilingBar(state: Readonly<AppState>): void {
    if (state.compilerStatus === "compiling") {
      this.compilingBar.classList.add("active");
    } else {
      this.compilingBar.classList.remove("active");
    }
  }

  private updateToolbar(state: Readonly<AppState>): void {
    const total = this.getSlideCount(state);
    this.slideLabel.textContent = `${state.currentSlide} / ${total}`;
    this.fullscreenCounter.textContent = `${state.currentSlide} / ${total}`;

    (this.prevBtn as HTMLButtonElement).disabled = state.currentSlide <= 1;
    (this.nextBtn as HTMLButtonElement).disabled = state.currentSlide >= total;

    // In Fit mode the label shows the fitted factor; applyFitZoom keeps it current.
    const fit = state.zoom === 0;
    this.zoomLabel.textContent = `${Math.round((fit ? this.fitZoom : state.zoom) * 100)}%`;
    this.zoomFitBtn.classList.toggle("active", fit);
    this.zoomFitBtn.setAttribute("aria-pressed", String(fit));

    this.boxesBtn.classList.toggle("active", state.showBoxes);
    this.boxesBtn.setAttribute("aria-pressed", String(state.showBoxes));
  }

  private updateStaleBanner(state: Readonly<AppState>): void {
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

  private updatePreview(state: Readonly<AppState>): void {
    const res = previewResponse(state);

    if (!res?.svgs?.length) {
      this.model3dPreview.update({}, [], {}, 0, this.slideContainer, false);
      this.showPlaceholder(state);
      return;
    }

    const slideIndex = Math.min(state.currentSlide, res.svgs.length) - 1;
    const playing = document.fullscreenElement === this.stage
      && res.ok && !state.isStale && state.compilerStatus !== "compiling";
    let presentationReady: Promise<void> | null = null;
    if (playing) {
      presentationReady = this.showPresentation(res, slideIndex);
    } else {
      this.showStaticSlide(res.svgs[slideIndex] ?? "", slideIndex);
    }
    this.forward = false;
    this.sizePreview(res, state.zoom);
    const previewVisible = !state.isStale
      && state.compilerStatus !== "compiling"
      && (!playing || this.presentationSettled?.response === res && this.presentationSettled.slideIndex === slideIndex);
    this.updateModel3dPreview(state, res, slideIndex, previewVisible);
    if (presentationReady) {
      void presentationReady.then(() => {
        const latest = this.store.getState();
        if (
          this.presentation === res
          && document.fullscreenElement === this.stage
          && latest.currentSlide === slideIndex + 1
          && !latest.isStale
          && latest.compilerStatus !== "compiling"
        ) {
          this.updateModel3dPreview(latest, res, slideIndex, true);
        }
      });
    }
  }

  private updateModel3dPreview(
    state: Readonly<AppState>,
    response: CompileResponse,
    slideIndex: number,
    visible: boolean,
  ): void {
    this.model3dPreview.update(
      response,
      response.modelPreviews ?? [],
      state.project.assets,
      slideIndex,
      this.slideContainer,
      visible,
    );
  }

  private showPresentation(response: CompileResponse, slideIndex: number): Promise<void> {
    if (this.presentationShow?.response === response && this.presentationShow.slideIndex === slideIndex) {
      return this.presentationShow.promise;
    }
    if (this.presentationSettled?.response !== response || this.presentationSettled.slideIndex !== slideIndex) {
      this.presentationSettled = null;
    }
    this.staticSlide = null;
    if (this.presentation !== response) this.player.stop();
    this.presentation = response;
    this.player.setDeck(response.revision ?? 0, response.svgs.length);
    const promise = this.player.show(slideIndex, this.forward);
    const current = { response, slideIndex, promise };
    this.presentationShow = current;
    void promise.then(() => {
      if (this.presentationShow === current && this.presentation === response) {
        this.presentationShow = null;
        this.presentationSettled = { response, slideIndex };
      }
    });
    return promise;
  }

  private stopPresentation(): void {
    if (!this.presentation) return;
    this.player.stop();
    this.presentation = null;
    this.presentationShow = null;
    this.presentationSettled = null;
  }

  private showStaticSlide(svg: string, index: number): void {
    this.stopPresentation();
    // The sanitized slide can stay mounted while zoom, save status, or the toolbar changes.
    if (this.staticSlide?.index === index && this.staticSlide.svg === svg) return;
    this.slideContainer.replaceChildren(this.svgLayer(svg, index));
    this.staticSlide = { svg, index };
  }

  private showPlaceholder(state: Readonly<AppState>): void {
    this.stopPresentation();
    this.staticSlide = null;
    const placeholder = document.createElement("div");
    placeholder.className = "preview-placeholder";
    const title = document.createElement("span");
    title.className = "preview-placeholder-title";
    if (state.compilerStatus === "failed") {
      title.textContent = "The compiler failed to load.";
      const detail = document.createElement("span");
      detail.className = "preview-placeholder-detail";
      detail.textContent = state.compilerFailMessage || "";
      placeholder.append(title, detail);
    } else {
      title.textContent = "Compiling the presentation…";
      placeholder.appendChild(title);
    }
    this.slideContainer.replaceChildren(placeholder);
  }

  private sizePreview(response: CompileResponse, zoom: number): void {
    const width = response.width || 720;
    const height = response.height || 405;
    this.slideWidth = width;
    this.slideAspectRatio = width / height;
    this.slideContainer.style.aspectRatio = `${width} / ${height}`;

    if (zoom === 0) {
      this.applyFitZoom();
    } else {
      this.slideContainer.style.width = `${width * zoom * 1.2}px`;
      this.slideContainer.style.height = `${height * zoom * 1.2}px`;
      this.slideContainer.style.maxWidth = "none";
      this.slideContainer.style.maxHeight = "none";
    }
  }

  private applyFitZoom(): void {
    const stageWidth = this.stage.clientWidth - 32;
    const stageHeight = this.stage.clientHeight - 32;
    if (stageWidth <= 0 || stageHeight <= 0) return;

    this.slideContainer.style.maxWidth = "100%";
    this.slideContainer.style.maxHeight = "100%";

    const ratio = this.slideAspectRatio;
    const fittedWidth = stageWidth / stageHeight > ratio ? stageHeight * ratio : stageWidth;
    this.slideContainer.style.width = `${fittedWidth}px`;
    this.slideContainer.style.height = `${fittedWidth / ratio}px`;

    // Same units as a fixed zoom, where 100% draws a slide at 1.2 px per point.
    this.fitZoom = fittedWidth / (this.slideWidth * 1.2);
    if (this.store.getState().zoom === 0) {
      this.zoomLabel.textContent = `${Math.round(this.fitZoom * 100)}%`;
    }
  }

  private updateThumbnails(state: Readonly<AppState>): void {
    const res = previewResponse(state);

    if (!res || !res.svgs || res.svgs.length <= 1) {
      this.thumbnailsStrip.style.display = "none";
      this.thumbnailsStrip.replaceChildren();
      this.thumbsFor = null;
      return;
    }

    this.thumbnailsStrip.style.display = "flex";

    // Rebuild only when the slides change; otherwise just move the selection.
    if (this.thumbsFor !== res) {
      this.thumbsFor = res;
      this.thumbnailsStrip.replaceChildren();
      res.svgs.forEach((rawSvg, i) => {
        const slideNum = i + 1;
        const thumb = document.createElement("button");
        thumb.type = "button";
        thumb.className = "thumb-item";
        thumb.setAttribute("role", "tab");
        thumb.setAttribute("data-testid", `thumb-${slideNum}`);
        thumb.setAttribute("aria-label", `Slide ${slideNum}`);

        const frame = document.createElement("span");
        frame.className = "thumb-frame";
        frame.innerHTML = sanitizeSvg(rawSvg || "", { idPrefix: `t${slideNum}-` }).svg;

        const num = document.createElement("span");
        num.className = "thumb-num num";
        num.setAttribute("aria-hidden", "true");
        num.textContent = String(slideNum);

        thumb.append(frame, num);
        thumb.addEventListener("click", () => {
          this.callbacks.onSlideChange(slideNum);
        });
        this.thumbnailsStrip.appendChild(thumb);
      });
    }

    this.thumbnailsStrip.querySelectorAll<HTMLElement>(".thumb-item").forEach((thumb, i) => {
      const active = i + 1 === state.currentSlide;
      thumb.classList.toggle("active", active);
      thumb.setAttribute("aria-selected", String(active));
    });
  }
}
