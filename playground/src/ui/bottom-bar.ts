/**
 * playground/src/ui/bottom-bar.ts
 *
 * Bottom status bar: compiler status dot + text, build timings, slide count, fonts note,
 * compiler version, and problems count toggle button.
 */

import { AppStore } from "./state";
import { countBySeverity, summarizeCounts } from "./lib/diagnostics-view";
import { icon, type IconName } from "./icons";

export interface BottomBarCallbacks {
  onToggleProblems(): void;
}

export class BottomBar {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private readonly callbacks: BottomBarCallbacks;

  private statusDot!: HTMLElement;
  private statusText!: HTMLElement;
  private timingItem!: HTMLElement;
  private slideCountItem!: HTMLElement;
  private fontsItem!: HTMLElement;
  private fontsText!: HTMLElement;
  private compilerVersionItem!: HTMLElement;
  private problemsCountBtn!: HTMLElement;
  private problemsIcon: IconName | null = null;
  private problemsText!: HTMLElement;
  private saveStatusItem!: HTMLElement;

  constructor(store: AppStore, callbacks: BottomBarCallbacks) {
    this.store = store;
    this.callbacks = callbacks;

    this.element = document.createElement("div");
    this.element.className = "status-bar";
    this.element.setAttribute("role", "status");
    this.element.setAttribute("aria-label", "Compiler status and project metrics");

    this.initDOM();

    this.store.subscribe((state) => {
      this.update(state);
    });
  }

  private initDOM(): void {
    const left = document.createElement("div");
    left.className = "status-left";

    // Compiler status dot + text
    const statusContainer = document.createElement("div");
    statusContainer.className = "status-item";
    statusContainer.setAttribute("data-testid", "compiler-status");
    statusContainer.setAttribute("aria-live", "polite");

    this.statusDot = document.createElement("span");
    this.statusDot.className = "status-dot status-loading";
    statusContainer.appendChild(this.statusDot);

    this.statusText = document.createElement("span");
    this.statusText.textContent = "Loading compiler";
    statusContainer.appendChild(this.statusText);

    left.appendChild(statusContainer);

    // Compile time
    this.timingItem = document.createElement("span");
    this.timingItem.className = "status-item num";
    this.timingItem.style.display = "none";
    left.appendChild(this.timingItem);

    // Slide count
    this.slideCountItem = document.createElement("span");
    this.slideCountItem.className = "status-item";
    this.slideCountItem.style.display = "none";
    left.appendChild(this.slideCountItem);

    // Fonts note
    this.fontsItem = document.createElement("span");
    this.fontsItem.className = "status-item";
    this.fontsItem.style.display = "none";
    this.fontsText = document.createElement("span");
    this.fontsItem.append(icon("info", 14), this.fontsText);
    left.appendChild(this.fontsItem);

    this.element.appendChild(left);

    const right = document.createElement("div");
    right.className = "status-right";

    // Save status
    this.saveStatusItem = document.createElement("span");
    this.saveStatusItem.className = "status-item";
    this.saveStatusItem.textContent = "Saved";
    right.appendChild(this.saveStatusItem);

    // Problems toggle button
    this.problemsCountBtn = document.createElement("button");
    this.problemsCountBtn.className = "btn-status";
    this.problemsCountBtn.setAttribute("data-testid", "problems-count");
    this.problemsCountBtn.setAttribute("aria-label", "Toggle problems panel");
    this.problemsText = document.createElement("span");
    this.problemsText.textContent = "No problems";
    this.problemsCountBtn.append(icon("check", 14), this.problemsText);
    this.problemsCountBtn.addEventListener("click", () => this.callbacks.onToggleProblems());
    right.appendChild(this.problemsCountBtn);

    // Compiler version
    this.compilerVersionItem = document.createElement("span");
    this.compilerVersionItem.className = "status-item num";
    this.compilerVersionItem.setAttribute("data-testid", "compiler-version");
    this.compilerVersionItem.textContent = "presentlib 0.4.0 · dev build";
    right.appendChild(this.compilerVersionItem);

    this.element.appendChild(right);
  }

  private update(state: Readonly<import("./state").AppState>): void {
    // 1. Status dot & text (must strictly match contract: "Loading compiler" | "Ready" | "Compiling" | "Recovering" | "Failed")
    const status = state.compilerStatus;
    this.statusDot.className = `status-dot status-${status}`;

    let statusLabel = "Ready";
    if (status === "loading") statusLabel = "Loading compiler";
    else if (status === "compiling") statusLabel = "Compiling";
    else if (status === "recovering") statusLabel = "Recovering";
    else if (status === "failed") statusLabel = "Failed";

    this.statusText.textContent = statusLabel;

    // 2. Timings
    const lastElapsed = state.lastCompileElapsedMs;
    if (lastElapsed !== null && Number.isFinite(lastElapsed)) {
      this.timingItem.style.display = "inline-flex";
      this.timingItem.textContent = `${Math.round(lastElapsed)} ms`;
    } else {
      this.timingItem.style.display = "none";
    }

    // 3. Slide count
    const res = state.lastCompileResponse ?? state.lastSuccessfulResponse;
    if (res && res.slideCount > 0) {
      this.slideCountItem.style.display = "inline-flex";
      this.slideCountItem.textContent = `${res.slideCount} ${res.slideCount === 1 ? "slide" : "slides"}`;
    } else {
      this.slideCountItem.style.display = "none";
    }

    // 4. Fonts note
    if (res && res.fonts) {
      const subs = res.fonts.substituted;
      if (subs && subs.length > 0) {
        this.fontsItem.style.display = "inline-flex";
        this.fontsText.textContent = `${subs[0]?.requested} → ${subs[0]?.actual}`;
        this.fontsItem.title = subs.map((s) => `${s.requested} substituted by ${s.actual}`).join("\n");
      } else if (res.fonts.used && res.fonts.used.length > 0) {
        this.fontsItem.style.display = "inline-flex";
        this.fontsText.textContent = `${res.fonts.used.length} fonts`;
        this.fontsItem.title = `Used fonts: ${res.fonts.used.join(", ")}`;
      } else {
        this.fontsItem.style.display = "none";
      }
    } else {
      this.fontsItem.style.display = "none";
    }

    // 5. Problems count
    const counts = countBySeverity(state.diagnostics);
    this.problemsText.textContent = summarizeCounts(counts);
    let severity = "";
    let iconName: IconName = "check";
    if (counts.error > 0) {
      severity = " has-errors";
      iconName = "x-circle";
    } else if (counts.warning > 0) {
      severity = " has-warnings";
      iconName = "alert-triangle";
    } else if (counts.info > 0) {
      severity = " has-info";
      iconName = "info";
    }
    this.problemsCountBtn.className = `btn-status${severity}`;
    if (iconName !== this.problemsIcon) {
      this.problemsIcon = iconName;
      this.problemsCountBtn.firstElementChild?.replaceWith(icon(iconName, 14));
    }

    // 6. Compiler version
    if (state.buildInfo) {
      const info = state.buildInfo;
      const commit = info.commit ? info.commit.slice(0, 7) : "dev";
      this.compilerVersionItem.textContent = `presentlib ${info.version || "0.4.0"} · ${commit}`;
      this.compilerVersionItem.title = [
        `Development build of presentlib ${info.version}`,
        info.commit ? `Commit ${info.commit}${info.dirty ? " (modified)" : ""}` : "",
        info.profile ? `Profile ${info.profile}` : "",
        info.builtAt ? `Built ${info.builtAt}` : "",
      ].filter(Boolean).join("\n");
    }

    // 7. Save status
    this.saveStatusItem.textContent = state.saveStatus === "saving" ? "Saving…" : "Saved";
  }
}
