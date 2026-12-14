// @vitest-environment jsdom
import { describe, it, expect, beforeEach } from "vitest";
import { AppStore } from "../../src/ui/state";
import { BottomPanel } from "../../src/ui/bottom-panel";
import { NoticeBanner } from "../../src/ui/notice-banner";
import { Splitter } from "../../src/ui/splitter";

describe("UI Components (DOM)", () => {
  beforeEach(() => {
    document.body.innerHTML = "";
  });

  it("renders notice banner and handles dismissal", () => {
    const store = new AppStore();
    const banner = new NoticeBanner(store);
    document.body.appendChild(banner.element);

    expect(banner.element.getAttribute("data-testid")).toBe("experimental-notice");
    expect(banner.element.style.display).not.toBe("none");

    const dismissBtn = banner.element.querySelector(".notice-dismiss-btn") as HTMLButtonElement;
    expect(dismissBtn).toBeDefined();

    dismissBtn.click();
    expect(banner.element.style.display).toBe("none");
    expect(store.getState().noticeDismissed).toBe(true);
  });

  it("renders splitter and updates ratio via keyboard", () => {
    const store = new AppStore();
    const splitter = new Splitter(store);
    document.body.appendChild(splitter.element);

    expect(splitter.element.getAttribute("role")).toBe("separator");
    expect(splitter.element.getAttribute("aria-valuenow")).toBe("50");

    // Press ArrowRight
    splitter.element.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight" }));
    expect(store.getState().splitRatio).toBe(0.55);
    expect(splitter.element.getAttribute("aria-valuenow")).toBe("55");

    // Press ArrowLeft
    splitter.element.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowLeft" }));
    expect(store.getState().splitRatio).toBe(0.5);

    // Press Home
    splitter.element.dispatchEvent(new KeyboardEvent("keydown", { key: "Home" }));
    expect(store.getState().splitRatio).toBe(0.2);

    // Press End
    splitter.element.dispatchEvent(new KeyboardEvent("keydown", { key: "End" }));
    expect(store.getState().splitRatio).toBe(0.8);
  });

  it("escapes font names in BottomPanel output without injecting HTML", () => {
    const store = new AppStore();
    const panel = new BottomPanel(store, {
      onSelectProblem: () => {},
      onClose: () => {},
    });
    document.body.appendChild(panel.element);

    store.setState({
      lastCompileResponse: {
        ok: true,
        svgs: [],
        diagnostics: [],
        slideCount: 1,
        width: 960,
        height: 540,
        title: null,
        timings: { parseMs: 1, styleMs: 1, layoutMs: 1, svgMs: 1, totalMs: 4 },
        fonts: {
          used: ["<img src=x onerror=alert(1)>"],
          substituted: [{ requested: "<style>body{display:none}</style>", actual: "<b>Liberation Sans</b>" }],
        },
      },
    });

    expect(panel.element.querySelector("img")).toBeNull();
    expect(panel.element.querySelector("style")).toBeNull();
    expect(panel.element.textContent).toContain("<img src=x onerror=alert(1)>");
    expect(panel.element.textContent).toContain("<style>body{display:none}</style>");
  });
});
