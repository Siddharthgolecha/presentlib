import { describe, it, expect } from "vitest";
import {
  AppStore,
  calculateZoomIn,
  calculateZoomOut,
  adjustSplitRatio,
  getExportFileName,
  createInitialState,
  ZOOM_STEPS,
  MIN_SPLIT_RATIO,
  MAX_SPLIT_RATIO,
} from "../../src/ui/state";

describe("UI State & Math Helpers", () => {
  it("initializes default state properly", () => {
    const store = new AppStore();
    const state = store.getState();

    expect(state.compilerStatus).toBe("loading");
    expect(state.currentSlide).toBe(1);
    expect(state.activeFile).toBe("deck.html");
    expect(state.zoom).toBe(0);
    expect(state.splitRatio).toBe(0.5);
    expect(state.noticeDismissed).toBe(false);
  });

  it("notifies listeners on state change", () => {
    const store = new AppStore();
    let updates = 0;
    const unsubscribe = store.subscribe(() => {
      updates++;
    });

    expect(updates).toBe(1); // initial notification

    store.setState({ currentSlide: 3 });
    expect(updates).toBe(2);
    expect(store.getState().currentSlide).toBe(3);

    unsubscribe();
    store.setState({ currentSlide: 4 });
    expect(updates).toBe(2);
  });

  it("calculates zoom steps correctly", () => {
    // Zoom in from fit (0)
    expect(calculateZoomIn(0)).toBe(1.0);

    // Zoom in steps
    expect(calculateZoomIn(0.25)).toBe(0.5);
    expect(calculateZoomIn(0.5)).toBe(0.75);
    expect(calculateZoomIn(1.0)).toBe(1.25);
    expect(calculateZoomIn(2.0)).toBe(2.0); // max step

    // Zoom out from fit (0)
    expect(calculateZoomOut(0)).toBe(0.75);

    // Zoom out steps
    expect(calculateZoomOut(2.0)).toBe(1.5);
    expect(calculateZoomOut(1.0)).toBe(0.75);
    expect(calculateZoomOut(0.5)).toBe(0.25);
    expect(calculateZoomOut(0.25)).toBe(0.25); // min step
  });

  it("clamps split ratio adjustments within min and max bounds", () => {
    expect(adjustSplitRatio(0.5, 0.05)).toBe(0.55);
    expect(adjustSplitRatio(0.5, -0.05)).toBe(0.45);

    // Clamping min
    expect(adjustSplitRatio(MIN_SPLIT_RATIO, -0.1)).toBe(MIN_SPLIT_RATIO);

    // Clamping max
    expect(adjustSplitRatio(MAX_SPLIT_RATIO, 0.1)).toBe(MAX_SPLIT_RATIO);
  });

  it("formats export file names cleanly", () => {
    expect(getExportFileName("My Presentation", "pptx")).toBe("My Presentation.pptx");
    expect(getExportFileName("", "svg")).toBe("presentation.svg");
    expect(getExportFileName(null, ".zip")).toBe("presentation.zip");
    expect(getExportFileName("   Quarterly Review   ", "html")).toBe("Quarterly Review.html");
  });
});
