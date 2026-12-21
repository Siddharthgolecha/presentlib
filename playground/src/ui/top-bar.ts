/**
 * playground/src/ui/top-bar.ts
 *
 * Top bar: wordmark, the open project's title (opens Examples), docs and GitHub links, theme and
 * help buttons, Share, and the Export menu (presentation and project downloads, import, reset).
 */

import { AppStore, AppState } from "./state";
import { nextThemePref, ThemePref } from "./lib/theme-pref";
import { DialogManager } from "./dialogs";
import { icon, IconName, setIconLabel } from "./icons";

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

const THEME_ICON: Record<ThemePref, IconName> = { system: "monitor", light: "sun", dark: "moon" };
const THEME_LABEL: Record<ThemePref, string> = { system: "System", light: "Light", dark: "Dark" };

export class TopBar {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private readonly dialogs: DialogManager;
  private readonly callbacks: TopBarCallbacks;

  private logoImg!: HTMLImageElement;
  private projectTitle!: HTMLElement;
  private examplesBtn!: HTMLButtonElement;
  private themeBtn!: HTMLButtonElement;
  private exportBtn!: HTMLButtonElement;
  private exportMenuDropdown!: HTMLElement;
  private isExportMenuOpen = false;
  private shownTheme: string | null = null;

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
    const left = document.createElement("div");
    left.className = "top-bar-left";

    const brandLink = document.createElement("a");
    brandLink.className = "brand-link";
    brandLink.href = "../";
    brandLink.title = "presentlib home";

    this.logoImg = document.createElement("img");
    this.logoImg.className = "brand-logo";
    this.logoImg.src = "logo.svg";
    this.logoImg.alt = "";
    brandLink.appendChild(this.logoImg);

    const titleSpan = document.createElement("span");
    titleSpan.className = "brand-title";
    titleSpan.textContent = "presentlib";
    brandLink.appendChild(titleSpan);
    left.appendChild(brandLink);

    const product = document.createElement("span");
    product.className = "product-label";
    product.textContent = "Playground";
    left.appendChild(product);

    left.appendChild(this.divider());

    // The open project's title. It opens Examples, where another project can be picked.
    this.examplesBtn = document.createElement("button");
    this.examplesBtn.className = "btn-ghost project-title";
    this.examplesBtn.setAttribute("data-testid", "examples-button");
    this.examplesBtn.setAttribute("aria-haspopup", "dialog");
    this.examplesBtn.title = "Browse examples (Ctrl/Cmd+K)";
    this.projectTitle = document.createElement("span");
    this.projectTitle.className = "project-title-text";
    this.examplesBtn.append(this.projectTitle, icon("chevron-down", 14));
    this.examplesBtn.addEventListener("click", () => this.callbacks.onOpenExamples());
    left.appendChild(this.examplesBtn);

    this.element.appendChild(left);

    const right = document.createElement("div");
    right.className = "top-bar-right";

    for (const [label, href] of [
      ["Docs", "../"],
      ["GitHub", "https://github.com/Siddharthgolecha/presentlib"],
    ] as const) {
      const link = document.createElement("a");
      link.className = "top-bar-link";
      link.href = href;
      link.target = "_blank";
      link.rel = "noopener";
      link.textContent = label;
      right.appendChild(link);
    }

    right.appendChild(this.divider());

    this.themeBtn = document.createElement("button");
    this.themeBtn.className = "btn-icon";
    this.themeBtn.setAttribute("data-testid", "theme-toggle");
    this.themeBtn.addEventListener("click", () => {
      const next = nextThemePref(this.store.getState().themePref);
      this.callbacks.onThemePrefChange(next);
    });
    right.appendChild(this.themeBtn);

    const helpBtn = document.createElement("button");
    helpBtn.className = "btn-icon top-bar-help";
    helpBtn.setAttribute("aria-label", "Help and shortcuts");
    helpBtn.title = "Keyboard shortcuts and help (?)";
    helpBtn.appendChild(icon("help-circle"));
    helpBtn.addEventListener("click", () => this.callbacks.onOpenHelp());
    right.appendChild(helpBtn);

    const shareBtn = document.createElement("button");
    shareBtn.className = "btn-ghost";
    shareBtn.setAttribute("data-testid", "share");
    shareBtn.setAttribute("aria-label", "Share presentation link");
    setIconLabel(shareBtn, "share-2", "Share");
    shareBtn.addEventListener("click", () => this.callbacks.onOpenShare());
    right.appendChild(shareBtn);

    const exportContainer = document.createElement("div");
    exportContainer.className = "menu-anchor";

    this.exportBtn = document.createElement("button");
    this.exportBtn.className = "btn-primary-top";
    this.exportBtn.setAttribute("aria-label", "Open export menu");
    this.exportBtn.setAttribute("aria-haspopup", "menu");
    this.exportBtn.setAttribute("aria-expanded", "false");
    this.exportBtn.title = "Export presentation (Ctrl/Cmd+Shift+E)";
    this.exportBtn.setAttribute("data-testid", "export-menu");
    setIconLabel(this.exportBtn, "download", "Export");
    this.exportBtn.appendChild(icon("chevron-down", 14));
    this.exportBtn.addEventListener("click", (e) => {
      e.stopPropagation();
      this.toggleExportMenu();
    });
    exportContainer.appendChild(this.exportBtn);

    this.exportMenuDropdown = document.createElement("div");
    this.exportMenuDropdown.className = "dropdown-menu";
    this.exportMenuDropdown.hidden = true;
    this.exportMenuDropdown.setAttribute("role", "menu");
    this.exportMenuDropdown.setAttribute("aria-label", "Export");
    this.exportMenuDropdown.addEventListener("click", (e) => e.stopPropagation());
    this.exportMenuDropdown.addEventListener("keydown", (e) => this.onMenuKey(e));

    const addGroup = (label: string) => {
      const header = document.createElement("div");
      header.className = "dropdown-header";
      header.setAttribute("role", "presentation");
      header.textContent = label;
      this.exportMenuDropdown.appendChild(header);
    };
    const addItem = (label: string, hint: string, testId: string | null, action: () => void) => {
      const item = document.createElement("button");
      item.className = "dropdown-item";
      item.setAttribute("role", "menuitem");
      item.tabIndex = -1;
      if (testId) item.setAttribute("data-testid", testId);
      const text = document.createElement("span");
      text.textContent = label;
      item.appendChild(text);
      if (hint) {
        const hintEl = document.createElement("span");
        hintEl.className = "dropdown-hint";
        hintEl.textContent = hint;
        item.appendChild(hintEl);
      }
      item.addEventListener("click", () => {
        this.closeExportMenu();
        action();
      });
      this.exportMenuDropdown.appendChild(item);
    };
    const addDivider = () => {
      const div = document.createElement("div");
      div.className = "dropdown-divider";
      div.setAttribute("role", "separator");
      this.exportMenuDropdown.appendChild(div);
    };

    addGroup("Presentation");
    addItem("PowerPoint", ".pptx · native, editable", "export-pptx", () => this.callbacks.onExportPptx());
    addItem("Current slide", ".svg", "export-svg", () => this.callbacks.onExportSvg());
    addItem("All slides", ".zip", "export-svg-all", () => this.callbacks.onExportSvgAll());
    addDivider();
    addGroup("Project");
    addItem("Source", ".html", "export-source", () => this.callbacks.onExportSource());
    addItem("Project archive", ".zip", "export-zip", () => this.callbacks.onExportZip());

    // Hidden import file input
    const fileInput = document.createElement("input");
    fileInput.type = "file";
    fileInput.accept = ".html,.htm,.zip";
    fileInput.hidden = true;
    fileInput.setAttribute("data-testid", "import-file");
    fileInput.addEventListener("change", () => {
      const f = fileInput.files?.[0];
      if (f) {
        this.callbacks.onImportFile(f);
        fileInput.value = "";
      }
    });
    exportContainer.appendChild(fileInput);

    addItem("Import file or .zip…", "", null, () => fileInput.click());
    addItem("Reset to original…", "", "reset", () => this.callbacks.onReset());

    exportContainer.appendChild(this.exportMenuDropdown);
    right.appendChild(exportContainer);

    this.element.appendChild(right);

    // Close the export menu on an outside click.
    document.addEventListener("click", () => {
      if (this.isExportMenuOpen) this.closeExportMenu();
    });
  }

  private divider(): HTMLElement {
    const div = document.createElement("span");
    div.className = "top-bar-divider";
    div.setAttribute("aria-hidden", "true");
    return div;
  }

  private menuItems(): HTMLButtonElement[] {
    return [...this.exportMenuDropdown.querySelectorAll<HTMLButtonElement>(".dropdown-item")];
  }

  private onMenuKey(e: KeyboardEvent): void {
    const items = this.menuItems();
    const index = items.indexOf(document.activeElement as HTMLButtonElement);
    const focusAt = (i: number) => items[(i + items.length) % items.length]?.focus();
    if (e.key === "ArrowDown") {
      e.preventDefault();
      focusAt(index + 1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      focusAt(index - 1);
    } else if (e.key === "Home") {
      e.preventDefault();
      focusAt(0);
    } else if (e.key === "End") {
      e.preventDefault();
      focusAt(items.length - 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      this.closeExportMenu();
      this.exportBtn.focus();
    } else if (e.key === "Tab") {
      this.closeExportMenu();
    }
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
    this.exportMenuDropdown.hidden = false;
    this.exportBtn.setAttribute("aria-expanded", "true");
    this.menuItems()[0]?.focus();
  }

  closeExportMenu(): void {
    this.isExportMenuOpen = false;
    this.exportMenuDropdown.hidden = true;
    this.exportBtn.setAttribute("aria-expanded", "false");
  }

  private update(state: Readonly<AppState>): void {
    const name = state.project.name || "Untitled";
    if (this.projectTitle.textContent !== name) {
      this.projectTitle.textContent = name;
      this.examplesBtn.setAttribute("aria-label", `Examples: ${name}`);
    }

    const theme = `${state.themeMode}/${state.themePref}`;
    if (theme !== this.shownTheme) {
      this.shownTheme = theme;
      this.logoImg.src = state.themeMode === "dark" ? "logo-dark.svg" : "logo.svg";
      this.themeBtn.replaceChildren(icon(THEME_ICON[state.themePref]));
      const label = THEME_LABEL[state.themePref];
      this.themeBtn.setAttribute("aria-label", `Colour theme: ${label}. Change theme`);
      this.themeBtn.title = `Theme: ${label} (System, Light, Dark)`;
    }
  }
}
