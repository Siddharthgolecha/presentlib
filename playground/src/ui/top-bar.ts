/**
 * playground/src/ui/top-bar.ts
 *
 * Top navigation bar with branding, examples menu, docs/github links, theme toggle,
 * share button, export dropdown menu, and help button.
 */

import { AppStore } from "./state";
import { nextThemePref, ThemePref } from "./lib/theme-pref";
import { DialogManager } from "./dialogs";

export interface TopBarCallbacks {
  onOpenExamples(): void;
  onOpenShare(): void;
  onOpenHelp(): void;
  onReset(): void;
  onExportPptx(): void;
  onExportSvg(): void;
  onExportSvgAll(): void;
  onExportSource(): void;
  onExportZip(): void;
  onImportFile(file: File): void;
  onThemePrefChange(nextPref: ThemePref): void;
}

export class TopBar {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private readonly dialogs: DialogManager;
  private readonly callbacks: TopBarCallbacks;

  private logoImg!: HTMLImageElement;
  private themeBtn!: HTMLElement;
  private exportMenuDropdown!: HTMLElement;
  private isExportMenuOpen = false;

  constructor(store: AppStore, dialogs: DialogManager, callbacks: TopBarCallbacks) {
    this.store = store;
    this.dialogs = dialogs;
    this.callbacks = callbacks;

    this.element = document.createElement("header");
    this.element.className = "top-bar";
    this.element.setAttribute("role", "banner");

    this.initDOM();

    this.store.subscribe((state) => {
      this.update(state);
    });
  }

  private initDOM(): void {
    // Left: Logo + Branding + Examples button
    const left = document.createElement("div");
    left.className = "top-bar-left";

    const brandLink = document.createElement("a");
    brandLink.className = "brand-link";
    brandLink.href = "../";
    brandLink.title = "presentlib documentation";

    this.logoImg = document.createElement("img");
    this.logoImg.className = "brand-logo";
    this.logoImg.src = "logo.svg";
    this.logoImg.alt = "presentlib logo";
    brandLink.appendChild(this.logoImg);

    const titleSpan = document.createElement("span");
    titleSpan.className = "brand-title";
    titleSpan.textContent = "presentlib";
    brandLink.appendChild(titleSpan);

    left.appendChild(brandLink);

    const sep = document.createElement("span");
    sep.className = "brand-separator";
    sep.textContent = "/";
    left.appendChild(sep);

    const playgroundTitle = document.createElement("div");
    playgroundTitle.className = "playground-title";
    playgroundTitle.innerHTML = `<span>Playground</span><span class="tag-experimental">experimental</span>`;
    left.appendChild(playgroundTitle);

    // Examples button
    const examplesBtn = document.createElement("button");
    examplesBtn.className = "btn-top";
    examplesBtn.setAttribute("data-testid", "examples-button");
    examplesBtn.setAttribute("aria-label", "Open examples menu");
    examplesBtn.title = "Browse examples (Ctrl/Cmd+K)";
    examplesBtn.innerHTML = `<span>Examples</span> <span style="font-size: 10px;">▼</span>`;
    examplesBtn.addEventListener("click", () => this.callbacks.onOpenExamples());
    left.appendChild(examplesBtn);

    this.element.appendChild(left);

    // Right: Docs, GitHub, Theme, Share, Export, Help
    const right = document.createElement("div");
    right.className = "top-bar-right";

    const docsLink = document.createElement("a");
    docsLink.className = "top-bar-link";
    docsLink.href = "../";
    docsLink.target = "_blank";
    docsLink.rel = "noopener";
    docsLink.textContent = "Docs";
    right.appendChild(docsLink);

    const githubLink = document.createElement("a");
    githubLink.className = "top-bar-link";
    githubLink.href = "https://github.com/Siddharthgolecha/presentlib";
    githubLink.target = "_blank";
    githubLink.rel = "noopener";
    githubLink.textContent = "GitHub";
    right.appendChild(githubLink);

    // Theme toggle button
    this.themeBtn = document.createElement("button");
    this.themeBtn.className = "btn-icon";
    this.themeBtn.setAttribute("data-testid", "theme-toggle");
    this.themeBtn.setAttribute("aria-label", "Toggle color theme");
    this.themeBtn.title = "Toggle theme (System / Light / Dark)";
    this.themeBtn.textContent = "◐";
    this.themeBtn.addEventListener("click", () => {
      const current = this.store.getState().themePref;
      const next = nextThemePref(current);
      this.callbacks.onThemePrefChange(next);
    });
    right.appendChild(this.themeBtn);

    // Share button
    const shareBtn = document.createElement("button");
    shareBtn.className = "btn-top";
    shareBtn.setAttribute("data-testid", "share");
    shareBtn.setAttribute("aria-label", "Share presentation link");
    shareBtn.textContent = "Share";
    shareBtn.addEventListener("click", () => this.callbacks.onOpenShare());
    right.appendChild(shareBtn);

    // Export dropdown container
    const exportContainer = document.createElement("div");
    exportContainer.style.position = "relative";

    const exportBtn = document.createElement("button");
    exportBtn.className = "btn-top btn-primary";
    exportBtn.setAttribute("aria-label", "Open export menu");
    exportBtn.title = "Export presentation (Ctrl/Cmd+Shift+E)";
    exportBtn.setAttribute("data-testid", "export-menu");
    exportBtn.innerHTML = `<span>Export</span> <span style="font-size: 10px;">▼</span>`;
    exportBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      this.toggleExportMenu();
    });
    exportContainer.appendChild(exportBtn);

    // Export Dropdown Menu
    this.exportMenuDropdown = document.createElement("div");
    this.exportMenuDropdown.className = "dropdown-menu";
    this.exportMenuDropdown.style.display = "none";
    this.exportMenuDropdown.setAttribute("role", "menu");

    const addItem = (label: string, testId: string, action: () => void) => {
      const item = document.createElement("button");
      item.className = "dropdown-item";
      item.setAttribute("role", "menuitem");
      item.setAttribute("data-testid", testId);
      item.textContent = label;
      item.addEventListener("click", () => {
        this.closeExportMenu();
        action();
      });
      this.exportMenuDropdown.appendChild(item);
      return item;
    };

    addItem("PowerPoint (.pptx)", "export-pptx", () => this.callbacks.onExportPptx());
    addItem("Current Slide (.svg)", "export-svg", () => this.callbacks.onExportSvg());
    addItem("All Slides (.zip)", "export-svg-all", () => this.callbacks.onExportSvgAll());

    const div1 = document.createElement("div");
    div1.className = "dropdown-divider";
    this.exportMenuDropdown.appendChild(div1);

    addItem("Source HTML (.html)", "export-source", () => this.callbacks.onExportSource());
    addItem("Project Archive (.zip)", "export-zip", () => this.callbacks.onExportZip());

    const div2 = document.createElement("div");
    div2.className = "dropdown-divider";
    this.exportMenuDropdown.appendChild(div2);

    // Hidden import file input
    const fileInput = document.createElement("input");
    fileInput.type = "file";
    fileInput.accept = ".html,.htm,.zip";
    fileInput.style.display = "none";
    fileInput.setAttribute("data-testid", "import-file");
    fileInput.addEventListener("change", () => {
      const f = fileInput.files?.[0];
      if (f) {
        this.callbacks.onImportFile(f);
        fileInput.value = "";
      }
    });
    exportContainer.appendChild(fileInput);

    const importItem = document.createElement("button");
    importItem.className = "dropdown-item";
    importItem.setAttribute("role", "menuitem");
    importItem.textContent = "Import file / .zip...";
    importItem.addEventListener("click", () => {
      this.closeExportMenu();
      fileInput.click();
    });
    this.exportMenuDropdown.appendChild(importItem);

    addItem("Reset to original...", "reset", () => this.callbacks.onReset());

    exportContainer.appendChild(this.exportMenuDropdown);
    right.appendChild(exportContainer);

    // Help button
    const helpBtn = document.createElement("button");
    helpBtn.className = "btn-icon";
    helpBtn.setAttribute("aria-label", "Help and shortcuts");
    helpBtn.title = "Keyboard shortcuts and help (?)";
    helpBtn.textContent = "?";
    helpBtn.addEventListener("click", () => this.callbacks.onOpenHelp());
    right.appendChild(helpBtn);

    this.element.appendChild(right);

    // Close export menu on outside click
    document.addEventListener("click", () => {
      if (this.isExportMenuOpen) {
        this.closeExportMenu();
      }
    });
  }

  private toggleExportMenu(): void {
    if (this.isExportMenuOpen) {
      this.closeExportMenu();
    } else {
      this.openExportMenu();
    }
  }

  openExportMenu(): void {
    this.isExportMenuOpen = true;
    this.exportMenuDropdown.style.display = "flex";
  }

  closeExportMenu(): void {
    this.isExportMenuOpen = false;
    this.exportMenuDropdown.style.display = "none";
  }

  private update(state: Readonly<import("./state").AppState>): void {
    // Theme icon and logo update
    if (state.themeMode === "dark") {
      this.logoImg.src = "logo-dark.svg";
      this.themeBtn.textContent = state.themePref === "system" ? "◐" : "☾";
    } else {
      this.logoImg.src = "logo.svg";
      this.themeBtn.textContent = state.themePref === "system" ? "◐" : "☼";
    }
  }
}
