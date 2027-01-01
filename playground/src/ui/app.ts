/**
 * playground/src/ui/app.ts
 *
 * Root UI shell application integrating state store, SDK client, editor, preview,
 * persistence, keyboard shortcuts, and theme engine.
 */

import { AppStore, DEFAULT_SPLIT_RATIO, calculateZoomIn, calculateZoomOut } from "./state";
import { PresentlibClient } from "../sdk/client";
import { debounce } from "../sdk/debounce";
import { applyTheme, parseThemePref, ThemePref } from "./lib/theme-pref";
import { checkAddTextFile, defaultProject, projectFromExample, checkProjectPath } from "./lib/project";
import { createAutosaver, loadMeta, loadProject, saveMeta, saveProject } from "./lib/persistence";
import { decodeShare } from "./lib/share";
import { defaultExampleId, examples } from "../examples";
import { TopBar } from "./top-bar";
import { NoticeBanner } from "./notice-banner";
import { Splitter } from "./splitter";
import { EditorPane } from "./editor-pane";
import { PreviewPane } from "./preview-pane";
import { BottomBar } from "./bottom-bar";
import { BottomPanel } from "./bottom-panel";
import { DialogManager } from "./dialogs";
import { ToastManager } from "./toast";

export class PlaygroundApp {
  private readonly store: AppStore;
  private readonly client: PresentlibClient;
  private readonly toast: ToastManager;
  private readonly dialogs: DialogManager;

  private topBar!: TopBar;
  private noticeBanner!: NoticeBanner;
  private splitter!: Splitter;
  private editorPane!: EditorPane;
  private previewPane!: PreviewPane;
  private bottomBar!: BottomBar;
  private bottomPanel!: BottomPanel;

  private mainArea!: HTMLElement;
  private mobileTabsBar!: HTMLElement;
  private mobileTabEditorBtn!: HTMLElement;
  private mobileTabPreviewBtn!: HTMLElement;

  private bootstrapped = false;
  private readonly debouncedCompile = debounce(() => {
    void this.compileProject();
  }, 350);
  private autosaver!: ReturnType<typeof createAutosaver>;
  private themeUnsubscribe: (() => void) | null = null;

  constructor(root: HTMLElement) {
    this.store = new AppStore();
    this.toast = new ToastManager(document.body); // not `root`: initDOM() clears root

    // Check debug query param
    const isDebug =
      typeof window !== "undefined" && new URLSearchParams(window.location.search).has("debug");
    this.client = new PresentlibClient({ debug: isDebug });
    this.dialogs = new DialogManager(this.store, this.client, this.toast);

    // Expose window test hook per CONTRACT.md
    if (typeof window !== "undefined") {
      (window as unknown as { __presentlib: unknown }).__presentlib = {
        ready: this.client.ready(),
        client: this.client,
      };
    }

    this.initAutosaver();
    this.initDOM(root);
    this.initCompilerEvents();
    this.initKeyboardShortcuts();
    this.initTheme();

    void this.bootstrap();
  }

  private initAutosaver(): void {
    this.autosaver = createAutosaver(async (project: import("../sdk/types").Project) => {
      this.store.setState({ saveStatus: "saving" });
      await saveProject(project);
      this.store.setState({ saveStatus: "saved" });
    }, 500);
  }

  private initDOM(root: HTMLElement): void {
    root.innerHTML = "";

    // Skip Link for accessibility
    const skipLink = document.createElement("a");
    skipLink.className = "skip-link";
    skipLink.href = "#editor-main";
    skipLink.textContent = "Skip to editor";
    skipLink.addEventListener("click", (e) => {
      e.preventDefault();
      this.editorPane.focus();
    });
    root.appendChild(skipLink);

    // Top Bar
    this.topBar = new TopBar(this.store, this.dialogs, {
      onOpenExamples: () => this.dialogs.showExamplesModal((id) => this.loadExample(id)),
      onOpenShare: () => this.dialogs.showShareModal(),
      onOpenHelp: () => this.dialogs.showHelpModal(),
      onReset: () => this.dialogs.resetProject(),
      onExportPptx: () => void this.dialogs.exportPptx(),
      onExportSvg: () => this.dialogs.exportCurrentSvg(),
      onExportSvgAll: () => this.dialogs.exportAllSvgZip(),
      onExportSource: () => this.dialogs.exportSourceHtml(),
      onExportZip: () => this.dialogs.exportZip(),
      onImportFile: (f) => void this.dialogs.importFile(f),
      onThemePrefChange: (pref) => this.setThemePref(pref),
    });
    root.appendChild(this.topBar.element);

    // Notice Banner
    this.noticeBanner = new NoticeBanner(this.store);
    root.appendChild(this.noticeBanner.element);

    // Mobile Tabs Bar (<760px)
    this.mobileTabsBar = document.createElement("div");
    this.mobileTabsBar.className = "mobile-tabs";

    this.mobileTabEditorBtn = document.createElement("button");
    this.mobileTabEditorBtn.className = "mobile-tab-btn underline-tab active";
    this.mobileTabEditorBtn.setAttribute("data-testid", "tab-editor");
    this.mobileTabEditorBtn.textContent = "Editor";
    this.mobileTabEditorBtn.addEventListener("click", () => {
      this.store.setState({ mobileTab: "editor" });
    });
    this.mobileTabsBar.appendChild(this.mobileTabEditorBtn);

    this.mobileTabPreviewBtn = document.createElement("button");
    this.mobileTabPreviewBtn.className = "mobile-tab-btn underline-tab";
    this.mobileTabPreviewBtn.setAttribute("data-testid", "tab-preview");
    this.mobileTabPreviewBtn.textContent = "Preview";
    this.mobileTabPreviewBtn.addEventListener("click", () => {
      this.store.setState({ mobileTab: "preview" });
    });
    this.mobileTabsBar.appendChild(this.mobileTabPreviewBtn);

    root.appendChild(this.mobileTabsBar);

    // Main Split Area
    this.mainArea = document.createElement("main");
    this.mainArea.className = "main-area";
    this.mainArea.id = "editor-main";

    // Left Editor Pane
    this.editorPane = new EditorPane(this.store, this.client, this.toast, {
      onDocChange: (newDoc) => {
        const state = this.store.getState();
        const nextFiles = { ...state.project.files, [state.activeFile]: newDoc };
        const nextProject = { ...state.project, files: nextFiles, updatedAt: Date.now() };
        this.store.setState({ project: nextProject });
        this.autosaver.schedule(nextProject);
        this.debouncedCompile();
      },
      onSave: () => {
        void this.saveExplicitly();
      },
      onOpenAssets: () => {
        this.dialogs.showAssetsModal();
      },
      onPromptNewFile: () => {
        this.dialogs.showPrompt({
          title: "New file",
          label: "File name (e.g. styles.css, custom.html):",
          placeholder: "styles.css",
          onConfirm: (name) => {
            const state = this.store.getState();
            if (Object.hasOwn(state.project.files, name)) {
              this.toast.show({ message: `File ${name} already exists`, type: "warning" });
              return;
            }
            const initialDoc = name.endsWith(".css") ? "/* Stylesheet */\n" : "<slide>\n  <h1>New Slide</h1>\n</slide>\n";
            const limitProblem = checkAddTextFile(state.project, name, initialDoc);
            if (limitProblem) {
              this.toast.show({ message: limitProblem, type: "error" });
              return;
            }
            const nextFiles = { ...state.project.files, [name]: initialDoc };
            const nextProject = { ...state.project, files: nextFiles, updatedAt: Date.now() };
            this.store.setState({ project: nextProject, activeFile: name });
            this.toast.show({ message: `Created ${name}`, type: "success" });
            this.autosaver.schedule(nextProject);
            this.debouncedCompile();
          },
        });
      },
    });
    this.mainArea.appendChild(this.editorPane.element);

    // Splitter
    this.splitter = new Splitter(this.store);
    this.mainArea.appendChild(this.splitter.element);

    // Right Preview Pane
    this.previewPane = new PreviewPane(this.store, {
      preparePlayback: (revision, index, mode) => this.client.preparePlayback(revision, index, mode),
      onPlaybackError: (error) => this.toast.show({
        message: error instanceof DOMException && error.name === "NotSupportedError"
          ? "This browser could not play the presentation audio."
          : "Slide transition preview unavailable.",
        type: "warning",
      }),
      onToggleBoxes: () => {
        const next = !this.store.getState().showBoxes;
        this.store.setState({ showBoxes: next });
        void this.compileProject();
      },
      onSlideChange: (slide) => {
        this.store.setState({ currentSlide: slide });
      },
      onShowProblems: () => {
        this.store.setState({ bottomPanelOpen: true, bottomPanelTab: "problems" });
      },
    });
    this.mainArea.appendChild(this.previewPane.element);

    root.appendChild(this.mainArea);

    // Collapsible Bottom Panel (Problems & Output)
    this.bottomPanel = new BottomPanel(this.store, {
      onSelectProblem: (diag) => {
        if (diag.line !== null) {
          this.editorPane.revealLine(diag.line, diag.column ?? 1, diag.file ?? undefined);
        }
      },
      onClose: () => {
        this.store.setState({ bottomPanelOpen: false });
      },
    });
    root.appendChild(this.bottomPanel.element);

    // Bottom Status Bar
    this.bottomBar = new BottomBar(this.store, {
      onToggleProblems: () => {
        const next = !this.store.getState().bottomPanelOpen;
        this.store.setState({ bottomPanelOpen: next });
      },
    });
    root.appendChild(this.bottomBar.element);

    // Subscribe to state changes for layout (split ratio & mobile tab)
    this.store.subscribe((state) => {
      this.applySplitRatio(state.splitRatio);
      this.applyMobileTab(state.mobileTab);
    });

    // Any project replacement (reset, import, example, edit) is autosaved and recompiled, so no
    // caller has to remember to do both. Skipped until bootstrap has run its own first compile.
    let lastProject = this.store.getState().project;
    this.store.subscribe((state) => {
      if (state.project === lastProject) return;
      lastProject = state.project;
      if (!this.bootstrapped) return;
      this.autosaver.schedule(state.project);
      this.debouncedCompile();
    });
  }

  private applySplitRatio(ratio: number): void {
    const pct = Math.round(ratio * 100);
    this.editorPane.element.style.flex = `0 0 ${pct}%`;
    this.previewPane.element.style.flex = `0 0 ${100 - pct}%`;
  }

  private applyMobileTab(tab: "editor" | "preview"): void {
    if (tab === "editor") {
      this.mobileTabEditorBtn.classList.add("active");
      this.mobileTabPreviewBtn.classList.remove("active");
      this.editorPane.element.classList.remove("mobile-hidden");
      this.previewPane.element.classList.add("mobile-hidden");
    } else {
      this.mobileTabEditorBtn.classList.remove("active");
      this.mobileTabPreviewBtn.classList.add("active");
      this.editorPane.element.classList.add("mobile-hidden");
      this.previewPane.element.classList.remove("mobile-hidden");
    }
  }

  private initCompilerEvents(): void {
    this.client.on("status", (status) => {
      this.store.setState({ compilerStatus: status });
    });

    this.client.on("crash", () => {
      this.toast.show({
        message: "Compiler restarted",
        type: "warning",
      });
      void this.compileProject();
    });
  }

  private initKeyboardShortcuts(): void {
    document.addEventListener("keydown", (e) => {
      const isMod = e.metaKey || e.ctrlKey;

      // Mod+Enter -> Force compile
      if (isMod && e.key === "Enter") {
        e.preventDefault();
        void this.compileProject();
        return;
      }

      // Mod+S -> Save project
      if (isMod && e.key === "s") {
        e.preventDefault();
        void this.saveExplicitly();
        return;
      }

      // Mod+K -> Examples dialog
      if (isMod && e.key === "k") {
        e.preventDefault();
        this.dialogs.showExamplesModal((id) => this.loadExample(id));
        return;
      }

      // Mod+Shift+E -> Export menu
      if (isMod && e.shiftKey && (e.key === "E" || e.key === "e")) {
        e.preventDefault();
        this.topBar.openExportMenu();
        return;
      }

      // Alt+Left / Alt+Right -> Slide navigation
      if (e.altKey && e.key === "ArrowLeft") {
        e.preventDefault();
        const state = this.store.getState();
        if (state.currentSlide > 1) {
          this.store.setState({ currentSlide: state.currentSlide - 1 });
        }
        return;
      }
      if (e.altKey && e.key === "ArrowRight") {
        e.preventDefault();
        const state = this.store.getState();
        const total = state.lastCompileResponse?.slideCount || 1;
        if (state.currentSlide < total) {
          this.store.setState({ currentSlide: state.currentSlide + 1 });
        }
        return;
      }

      // Alt+= / Alt+- / Alt+0 -> Zoom
      if (e.altKey && (e.key === "=" || e.key === "+")) {
        e.preventDefault();
        this.store.setState({ zoom: calculateZoomIn(this.store.getState().zoom) });
        return;
      }
      if (e.altKey && e.key === "-") {
        e.preventDefault();
        this.store.setState({ zoom: calculateZoomOut(this.store.getState().zoom) });
        return;
      }
      if (e.altKey && e.key === "0") {
        e.preventDefault();
        this.store.setState({ zoom: 0 }); // 0 means fit
        return;
      }

      // ? -> Help dialog (when not focusing text input/editor)
      if (e.key === "?" && !isMod && !e.altKey) {
        const target = e.target as HTMLElement | null;
        const isEditing = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.classList.contains("cm-content"));
        if (!isEditing) {
          e.preventDefault();
          this.dialogs.showHelpModal();
        }
      }
    });
  }

  private initTheme(): void {
    void (async () => {
      const savedPref = await loadMeta("theme-pref");
      const pref = parseThemePref(savedPref);
      this.setThemePref(pref);
    })();
  }

  private setThemePref(pref: ThemePref): void {
    if (this.themeUnsubscribe) {
      this.themeUnsubscribe();
    }

    const { mode, unsubscribe } = applyTheme(pref, (newMode) => {
      this.store.setState({ themeMode: newMode });
      document.documentElement.setAttribute("data-theme", newMode);
    });

    this.themeUnsubscribe = unsubscribe;
    this.store.setState({ themePref: pref, themeMode: mode });
    document.documentElement.setAttribute("data-theme", mode);
    void saveMeta("theme-pref", pref);
  }

  private async bootstrap(): Promise<void> {
    // 1. Check notice dismissed meta & split ratio
    const noticeDismissed = (await loadMeta("notice-dismissed")) === "true";
    const savedSplitRatio = await loadMeta("split-ratio");
    const splitRatio = savedSplitRatio ? parseFloat(savedSplitRatio) : DEFAULT_SPLIT_RATIO;

    // 2. Decode URL hash if share link present
    let initialProject: import("../sdk/types").Project | null = null;
    const hash = window.location.hash;
    if (hash && hash.includes("p=")) {
      const decoded = decodeShare(hash);
      if (decoded && !("error" in decoded)) {
        initialProject = {
          name: "Shared presentation",
          entry: decoded.entry,
          files: decoded.files,
          assets: {},
          exampleId: null,
          updatedAt: Date.now(),
        };
        this.toast.show({ message: "Loaded shared project", type: "success" });
      } else if (decoded && "error" in decoded) {
        this.toast.show({ message: decoded.error, type: "error", durationMs: 6000 });
      }
    }

    // 3. Fallback to loaded project from storage or default
    if (!initialProject) {
      initialProject =
        (await loadProject()) ??
        defaultProject(examples.find((e) => e.id === defaultExampleId) ?? examples[0]);
    }

    this.store.setState({
      project: initialProject,
      activeFile: initialProject.entry,
      noticeDismissed,
      splitRatio: Number.isFinite(splitRatio) ? splitRatio : DEFAULT_SPLIT_RATIO,
    });

    // 4. Initialize compiler
    try {
      const readyPayload = await this.client.ready();
      this.store.setState({
        buildInfo: readyPayload.info,
        compilerStatus: "idle",
      });

      // Register any existing binary assets & custom fonts with compiler
      for (const [path, bytes] of Object.entries(initialProject.assets)) {
        if (path.endsWith(".ttf") || path.endsWith(".otf")) {
          try {
            await this.client.addFont(bytes);
          } catch {
            // ignore
          }
        } else {
          try {
            await this.client.addAsset(path, bytes);
          } catch {
            // ignore
          }
        }
      }

      // Initial compile
      await this.compileProject();
      this.bootstrapped = true;
    } catch (err) {
      const msg = err instanceof Error ? err.message : String(err);
      this.store.setState({
        compilerStatus: "failed",
        compilerFailMessage: msg,
      });
      this.toast.show({
        message: `Compiler failed to load: ${msg}`,
        type: "error",
        durationMs: 8000,
      });
    }
  }

  private async compileProject(): Promise<void> {
    await this.dialogs.waitForProjectReplacement();
    // Forced compiles already read the latest project, including any queued edits.
    this.debouncedCompile.cancel();
    const state = this.store.getState();
    const req = {
      entry: state.project.entry,
      files: state.project.files,
      showBoxes: state.showBoxes,
    };

    const outcome = await this.client.compile(req);

    if (outcome.kind === "ok" && outcome.response.ok) {
      this.store.setState({
        lastCompileResponse: outcome.response,
        lastSuccessfulResponse: outcome.response,
        isStale: false,
        diagnostics: outcome.response.diagnostics,
        lastCompileElapsedMs: outcome.elapsedMs,
      });
    } else if (outcome.kind === "ok") {
      // The compiler answered but the source does not compile: keep the last good slides on
      // screen (lastSuccessfulResponse is untouched) and mark the preview stale.
      this.store.setState({
        lastCompileResponse: outcome.response,
        isStale: true,
        diagnostics: outcome.response.diagnostics,
        lastCompileElapsedMs: outcome.elapsedMs,
      });
    } else if (outcome.kind === "error") {
      this.store.setState({
        lastCompileResponse: outcome.response ?? null,
        isStale: true,
        diagnostics: outcome.diagnostics,
      });
    }
    // "stale" is ignored as a newer request is in flight
  }

  private async saveExplicitly(): Promise<void> {
    await this.autosaver.flush();
    await saveProject(this.store.getState().project);
    this.store.setState({ saveStatus: "saved" });
    this.toast.show({ message: "Saved to browser storage", type: "success" });
  }

  private loadExample(exampleId: string): void {
    const ex = examples.find((e) => e.id === exampleId);
    if (!ex) return;

    const currentProject = this.store.getState().project;
    const isModified = JSON.stringify(currentProject.files) !== JSON.stringify(defaultProject(ex).files);

    if (isModified) {
      this.dialogs.showConfirm({
        title: "Load this example?",
        message: `"${ex.title}" replaces the current project, and your edits are discarded.`,
        confirmLabel: "Load example",
        onConfirm: () => void this.applyExample(ex),
      });
    } else {
      void this.applyExample(ex);
    }
  }

  private async applyExample(ex: import("../sdk/types").ExampleProject): Promise<void> {
    const newProj = projectFromExample(ex);
    if (!(await this.dialogs.replaceProject(newProj))) return;
    this.toast.show({ message: `Loaded "${ex.title}"`, type: "info" });
    // The project subscriber skips persistence during bootstrap.
    if (!this.bootstrapped) this.autosaver.schedule(newProj);
    void this.compileProject();
  }
}
