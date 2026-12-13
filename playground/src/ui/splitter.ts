/**
 * playground/src/ui/splitter.ts
 *
 * Draggable and keyboard-accessible splitter separator between editor and preview panes.
 */

import { AppStore, adjustSplitRatio, DEFAULT_SPLIT_RATIO, MIN_SPLIT_RATIO, MAX_SPLIT_RATIO, SPLIT_KEYBOARD_STEP } from "./state";
import { saveMeta } from "./lib/persistence";

export class Splitter {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private isDragging = false;

  constructor(store: AppStore) {
    this.store = store;
    this.element = document.createElement("div");
    this.element.className = "splitter";
    this.element.setAttribute("role", "separator");
    this.element.setAttribute("tabindex", "0");
    this.element.setAttribute("aria-label", "Resize editor and preview panels");
    this.element.setAttribute("aria-orientation", "vertical");
    this.element.setAttribute("aria-valuenow", String(Math.round(store.getState().splitRatio * 100)));
    this.element.setAttribute("aria-valuemin", String(Math.round(MIN_SPLIT_RATIO * 100)));
    this.element.setAttribute("aria-valuemax", String(Math.round(MAX_SPLIT_RATIO * 100)));

    this.bindEvents();
  }

  private bindEvents(): void {
    // Mouse drag
    this.element.addEventListener("mousedown", (e) => {
      e.preventDefault();
      this.isDragging = true;
      this.element.classList.add("dragging");
      document.body.style.cursor = "col-resize";
      document.body.style.userSelect = "none";

      const onMouseMove = (moveEvent: MouseEvent) => {
        if (!this.isDragging) return;
        const mainArea = this.element.parentElement;
        if (!mainArea) return;
        const rect = mainArea.getBoundingClientRect();
        const ratio = (moveEvent.clientX - rect.left) / rect.width;
        const clamped = adjustSplitRatio(ratio, 0);
        this.store.setState({ splitRatio: clamped });
        this.element.setAttribute("aria-valuenow", String(Math.round(clamped * 100)));
      };

      const onMouseUp = () => {
        if (!this.isDragging) return;
        this.isDragging = false;
        this.element.classList.remove("dragging");
        document.body.style.cursor = "";
        document.body.style.userSelect = "";
        document.removeEventListener("mousemove", onMouseMove);
        document.removeEventListener("mouseup", onMouseUp);

        void saveMeta("split-ratio", String(this.store.getState().splitRatio));
      };

      document.addEventListener("mousemove", onMouseMove);
      document.addEventListener("mouseup", onMouseUp);
    });

    // Keyboard support
    this.element.addEventListener("keydown", (e) => {
      const current = this.store.getState().splitRatio;
      let next: number | null = null;

      if (e.key === "ArrowLeft") {
        next = adjustSplitRatio(current, -SPLIT_KEYBOARD_STEP);
      } else if (e.key === "ArrowRight") {
        next = adjustSplitRatio(current, SPLIT_KEYBOARD_STEP);
      } else if (e.key === "Home") {
        next = MIN_SPLIT_RATIO;
      } else if (e.key === "End") {
        next = MAX_SPLIT_RATIO;
      } else if (e.key === "Enter" || e.key === " ") {
        next = DEFAULT_SPLIT_RATIO;
      }

      if (next !== null) {
        e.preventDefault();
        this.store.setState({ splitRatio: next });
        this.element.setAttribute("aria-valuenow", String(Math.round(next * 100)));
        void saveMeta("split-ratio", String(next));
      }
    });
  }
}
