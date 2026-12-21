/**
 * playground/src/ui/bottom-panel.ts
 *
 * Collapsible bottom panel containing Problems list (with severity filters, jump to line)
 * and Output tab (timings, font substitutions, sanitizer removals).
 */

import { AppStore } from "./state";
import { Diagnostic } from "../sdk/types";
import { sortDiagnostics, countBySeverity } from "./lib/diagnostics-view";
import { icon, type IconName } from "./icons";

const SEVERITY_ICON: Record<Diagnostic["severity"], IconName> = {
  error: "x-circle",
  warning: "alert-triangle",
  info: "info",
};

const SEVERITY_LABEL: Record<Diagnostic["severity"], string> = {
  error: "Error",
  warning: "Warning",
  info: "Info",
};

type ProblemsFilter = "all" | "error" | "warning" | "info";

export interface BottomPanelCallbacks {
  onSelectProblem(diagnostic: Diagnostic): void;
  onClose(): void;
}

export class BottomPanel {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private readonly callbacks: BottomPanelCallbacks;

  private problemsTabBtn!: HTMLButtonElement;
  private outputTabBtn!: HTMLButtonElement;
  private problemsContainer!: HTMLElement;
  private outputContainer!: HTMLElement;
  private problemsList!: HTMLElement;
  private problemsCount!: HTMLElement;
  private readonly filterButtons = new Map<ProblemsFilter, HTMLElement>();

  constructor(store: AppStore, callbacks: BottomPanelCallbacks) {
    this.store = store;
    this.callbacks = callbacks;

    this.element = document.createElement("div");
    this.element.className = "bottom-panel collapsed";
    this.element.setAttribute("role", "region");
    this.element.setAttribute("aria-label", "Diagnostics and output panel");

    this.initDOM();

    this.store.subscribe((state) => {
      this.update(state);
    });
  }

  private initDOM(): void {
    // Header with tabs and close button
    const header = document.createElement("div");
    header.className = "bottom-panel-header";

    const tabsGroup = document.createElement("div");
    tabsGroup.className = "bottom-panel-tabs";

    this.problemsTabBtn = document.createElement("button");
    this.problemsTabBtn.type = "button";
    this.problemsTabBtn.className = "bottom-panel-tab underline-tab active";
    this.problemsCount = document.createElement("span");
    this.problemsCount.className = "tab-count num";
    this.problemsCount.textContent = "0";
    this.problemsTabBtn.append(document.createTextNode("Problems"), this.problemsCount);
    this.problemsTabBtn.addEventListener("click", () => {
      this.store.setState({ bottomPanelTab: "problems" });
    });
    tabsGroup.appendChild(this.problemsTabBtn);

    this.outputTabBtn = document.createElement("button");
    this.outputTabBtn.type = "button";
    this.outputTabBtn.className = "bottom-panel-tab underline-tab";
    this.outputTabBtn.textContent = "Output";
    this.outputTabBtn.addEventListener("click", () => {
      this.store.setState({ bottomPanelTab: "output" });
    });
    tabsGroup.appendChild(this.outputTabBtn);

    header.appendChild(tabsGroup);

    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "bottom-panel-close";
    closeBtn.appendChild(icon("x", 14));
    closeBtn.title = "Close panel";
    closeBtn.setAttribute("aria-label", "Close panel");
    closeBtn.addEventListener("click", () => this.callbacks.onClose());
    header.appendChild(closeBtn);

    this.element.appendChild(header);

    // Body container
    const body = document.createElement("div");
    body.className = "bottom-panel-body";

    // 1. Problems Container
    this.problemsContainer = document.createElement("div");
    this.problemsContainer.className = "problems-panel";

    const filterToolbar = document.createElement("div");
    filterToolbar.className = "problems-toolbar";

    filterToolbar.setAttribute("role", "group");
    filterToolbar.setAttribute("aria-label", "Show problems by severity");

    const createFilterBtn = (filter: ProblemsFilter, label: string) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "filter-btn";
      btn.textContent = label;
      btn.addEventListener("click", () => {
        this.store.setState({ problemsFilter: filter });
      });
      this.filterButtons.set(filter, btn);
      return btn;
    };

    filterToolbar.appendChild(createFilterBtn("all", "All"));
    filterToolbar.appendChild(createFilterBtn("error", "Errors"));
    filterToolbar.appendChild(createFilterBtn("warning", "Warnings"));
    filterToolbar.appendChild(createFilterBtn("info", "Info"));
    this.problemsContainer.appendChild(filterToolbar);

    this.problemsList = document.createElement("ul");
    this.problemsList.className = "problems-list";
    this.problemsList.setAttribute("data-testid", "problems-list");
    this.problemsContainer.appendChild(this.problemsList);

    body.appendChild(this.problemsContainer);

    // 2. Output Container
    this.outputContainer = document.createElement("div");
    this.outputContainer.className = "output-panel";
    this.outputContainer.style.display = "none";
    body.appendChild(this.outputContainer);

    this.element.appendChild(body);
  }

  private update(state: Readonly<import("./state").AppState>): void {
    // Visibility
    if (state.bottomPanelOpen) {
      this.element.classList.remove("collapsed");
    } else {
      this.element.classList.add("collapsed");
    }

    // Active tab
    if (state.bottomPanelTab === "problems") {
      this.problemsTabBtn.classList.add("active");
      this.outputTabBtn.classList.remove("active");
      this.problemsContainer.style.display = "flex";
      this.outputContainer.style.display = "none";
    } else {
      this.problemsTabBtn.classList.remove("active");
      this.outputTabBtn.classList.add("active");
      this.problemsContainer.style.display = "none";
      this.outputContainer.style.display = "flex";
    }

    // Update Problems tab badge
    const counts = countBySeverity(state.diagnostics);
    this.problemsCount.textContent = String(counts.total);
    for (const [filter, btn] of this.filterButtons) {
      const active = state.problemsFilter === filter;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    }

    // Render problems list
    this.renderProblems(state);

    // Render output info
    this.renderOutput(state);
  }

  private renderProblems(state: Readonly<import("./state").AppState>): void {
    this.problemsList.replaceChildren();

    const sorted = sortDiagnostics(state.diagnostics);
    const filtered = sorted.filter((d) => {
      if (state.problemsFilter === "all") return true;
      return d.severity === state.problemsFilter;
    });

    if (filtered.length === 0) {
      const empty = document.createElement("li");
      empty.className = "problems-empty";
      empty.textContent = state.diagnostics.length === 0
        ? "No problems. The deck compiles cleanly."
        : "No problems of this severity.";
      this.problemsList.appendChild(empty);
      return;
    }

    for (const diag of filtered) {
      const item = document.createElement("li");
      item.className = "problem-item";
      item.setAttribute("data-testid", "problem-item");
      item.setAttribute("tabindex", "0");
      item.setAttribute("role", "button");

      const severity = document.createElement("span");
      severity.className = `problem-severity ${diag.severity}`;
      severity.title = SEVERITY_LABEL[diag.severity];
      const severityText = document.createElement("span");
      severityText.className = "sr-only";
      severityText.textContent = `${SEVERITY_LABEL[diag.severity]}:`;
      severity.append(icon(SEVERITY_ICON[diag.severity], 14), severityText);
      item.appendChild(severity);

      if (diag.file || diag.line !== null) {
        const loc = document.createElement("span");
        loc.className = "problem-location";
        const fileStr = diag.file ?? state.project.entry;
        const lineStr = diag.line !== null ? `:${diag.line}` : "";
        const colStr = diag.column !== null ? `:${diag.column}` : "";
        loc.textContent = `${fileStr}${lineStr}${colStr}`;
        item.appendChild(loc);
      }

      const code = document.createElement("span");
      code.className = "problem-code";
      code.textContent = diag.code;
      item.appendChild(code);

      const msg = document.createElement("span");
      msg.className = "problem-message";
      msg.textContent = diag.message;
      item.appendChild(msg);

      item.addEventListener("click", () => {
        this.callbacks.onSelectProblem(diag);
      });

      item.addEventListener("keydown", (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          this.callbacks.onSelectProblem(diag);
        }
      });

      this.problemsList.appendChild(item);
    }
  }

  private renderOutput(state: Readonly<import("./state").AppState>): void {
    const res = state.lastCompileResponse ?? state.lastSuccessfulResponse;
    this.outputContainer.replaceChildren();

    const timingSection = document.createElement("div");
    const timingTitle = document.createElement("div");
    timingTitle.className = "output-section-title";
    timingTitle.textContent = "Build timings";
    timingSection.appendChild(timingTitle);

    if (res && res.timings) {
      const table = document.createElement("table");
      table.className = "output-table";
      const thead = document.createElement("thead");
      const headRow = document.createElement("tr");
      for (const h of ["Phase", "Duration"]) {
        const th = document.createElement("th");
        th.textContent = h;
        headRow.appendChild(th);
      }
      thead.appendChild(headRow);
      table.appendChild(thead);

      const tbody = document.createElement("tbody");
      const fmt = (ms: number | null | undefined): string => (ms != null ? `${ms.toFixed(1)} ms` : "—");
      const rows: [string, string, boolean][] = [
        ["Parse", fmt(res.timings.parseMs), false],
        ["Cascade and style", fmt(res.timings.styleMs), false],
        ["Layout", fmt(res.timings.layoutMs), false],
        ["SVG output", fmt(res.timings.svgMs), false],
        ["Total", fmt(res.timings.totalMs), true],
      ];
      for (const [label, value, bold] of rows) {
        const tr = document.createElement("tr");
        const tdLabel = document.createElement("td");
        const tdVal = document.createElement("td");
        if (bold) {
          const s1 = document.createElement("strong");
          s1.textContent = label;
          tdLabel.appendChild(s1);
          const s2 = document.createElement("strong");
          s2.textContent = value;
          tdVal.appendChild(s2);
        } else {
          tdLabel.textContent = label;
          tdVal.textContent = value;
        }
        tr.append(tdLabel, tdVal);
        tbody.appendChild(tr);
      }
      table.appendChild(tbody);
      timingSection.appendChild(table);
    } else {
      const p = document.createElement("p");
      p.className = "output-note";
      p.textContent = "No timings yet.";
      timingSection.appendChild(p);
    }
    this.outputContainer.appendChild(timingSection);

    if (res && res.fonts) {
      const fontSection = document.createElement("div");
      const fontTitle = document.createElement("div");
      fontTitle.className = "output-section-title";
      fontTitle.textContent = "Fonts";
      fontSection.appendChild(fontTitle);

      if (res.fonts.used && res.fonts.used.length > 0) {
        const p = document.createElement("p");
        const strong = document.createElement("strong");
        strong.textContent = "Used fonts:";
        p.append(strong, document.createTextNode(` ${res.fonts.used.join(", ")}`));
        fontSection.appendChild(p);
      }
      if (res.fonts.substituted && res.fonts.substituted.length > 0) {
        const table = document.createElement("table");
        table.className = "output-table output-table-spaced";
        const thead = document.createElement("thead");
        const headRow = document.createElement("tr");
        for (const h of ["Requested", "Bundled substitute"]) {
          const th = document.createElement("th");
          th.textContent = h;
          headRow.appendChild(th);
        }
        thead.appendChild(headRow);
        table.appendChild(thead);

        const tbody = document.createElement("tbody");
        for (const s of res.fonts.substituted) {
          const tr = document.createElement("tr");
          const tdReq = document.createElement("td");
          tdReq.textContent = s.requested;
          const tdAct = document.createElement("td");
          tdAct.textContent = s.actual;
          tr.append(tdReq, tdAct);
          tbody.appendChild(tr);
        }
        table.appendChild(tbody);
        fontSection.appendChild(table);
      } else {
        const p = document.createElement("p");
        p.className = "output-note";
        p.textContent = "Every requested font is bundled. No substitutions.";
        fontSection.appendChild(p);
      }
      this.outputContainer.appendChild(fontSection);
    }
  }
}
