/**
 * playground/src/ui/editor-pane.ts
 *
 * Left editor pane containing file tabs, CodeMirror 6 editor, asset upload, and drag-and-drop.
 */

import { AppStore } from "./state";
import { createEditor, EditorHandle } from "../editor";
import { PresentlibClient } from "../sdk/client";
import { checkAddAssetFile, checkAddTextFile, checkProjectPath, extensionOf, isTextPath } from "./lib/project";
import { readFileAsBytes } from "./lib/download";
import { ToastManager } from "./toast";
import { icon, setIconLabel } from "./icons";

export interface EditorPaneCallbacks {
  onDocChange(newDoc: string): void;
  onSave(): void;
  onOpenAssets(): void;
  onPromptNewFile(): void;
}

export class EditorPane {
  readonly element: HTMLElement;
  private readonly store: AppStore;
  private readonly client: PresentlibClient;
  private readonly toast: ToastManager;
  private readonly callbacks: EditorPaneCallbacks;

  private editorWrapper!: HTMLElement;
  private tabsList!: HTMLElement;
  private dropOverlay!: HTMLElement;
  private editorHandle: EditorHandle | null = null;
  private currentLanguage: "html" | "css" = "html";
  private isUpdatingDoc = false;

  constructor(
    store: AppStore,
    client: PresentlibClient,
    toast: ToastManager,
    callbacks: EditorPaneCallbacks
  ) {
    this.store = store;
    this.client = client;
    this.toast = toast;
    this.callbacks = callbacks;

    this.element = document.createElement("div");
    this.element.className = "pane pane-editor";
    this.element.setAttribute("role", "region");
    this.element.setAttribute("aria-label", "Source editor");

    this.initDOM();
    this.initEditor();
    this.bindDropZone();

    this.store.subscribe((state) => {
      this.updateTabs(state);
      this.updateEditorDoc(state);
      this.updateEditorDiagnostics(state);
      this.updateEditorTheme(state);
    });
  }

  private initDOM(): void {
    const container = document.createElement("div");
    container.className = "editor-pane-container";

    // File Tabs Bar
    const tabsBar = document.createElement("div");
    tabsBar.className = "file-tabs-bar";
    tabsBar.setAttribute("role", "tablist");
    tabsBar.setAttribute("aria-label", "Project files");

    this.tabsList = document.createElement("div");
    this.tabsList.className = "file-tabs-list";
    tabsBar.appendChild(this.tabsList);

    // Tab Actions (+ button, Assets button)
    const tabActions = document.createElement("div");
    tabActions.className = "file-tab-actions";

    const addFileBtn = document.createElement("button");
    addFileBtn.className = "btn-tab-action";
    addFileBtn.title = "New file";
    addFileBtn.setAttribute("aria-label", "Add new file");
    addFileBtn.appendChild(icon("plus"));
    addFileBtn.addEventListener("click", () => this.callbacks.onPromptNewFile());
    tabActions.appendChild(addFileBtn);

    const assetsBtn = document.createElement("button");
    assetsBtn.className = "btn-tab-action";
    assetsBtn.title = "Manage assets and fonts";
    assetsBtn.setAttribute("aria-label", "Manage assets");
    setIconLabel(assetsBtn, "image", "Assets");
    assetsBtn.addEventListener("click", () => this.callbacks.onOpenAssets());
    tabActions.appendChild(assetsBtn);

    tabsBar.appendChild(tabActions);
    container.appendChild(tabsBar);

    // Editor Wrapper
    this.editorWrapper = document.createElement("div");
    this.editorWrapper.className = "editor-wrapper";
    this.editorWrapper.setAttribute("data-testid", "editor");

    // Drag-drop overlay
    this.dropOverlay = document.createElement("div");
    this.dropOverlay.className = "editor-drop-overlay";
    this.dropOverlay.textContent = "Drop images or fonts here to add to project";
    this.editorWrapper.appendChild(this.dropOverlay);

    container.appendChild(this.editorWrapper);
    this.element.appendChild(container);
  }

  private initEditor(): void {
    const state = this.store.getState();
    const doc = Object.hasOwn(state.project.files, state.activeFile)
      ? state.project.files[state.activeFile]!
      : "";
    this.currentLanguage = state.activeFile.endsWith(".css") ? "css" : "html";

    this.editorHandle = createEditor({
      parent: this.editorWrapper,
      doc,
      language: this.currentLanguage,
      onChange: (newDoc) => {
        if (this.isUpdatingDoc) return;
        this.callbacks.onDocChange(newDoc);
      },
      onSave: () => {
        this.callbacks.onSave();
      },
    });

    this.editorHandle.setTheme(state.themeMode);
  }

  private updateTabs(state: Readonly<import("./state").AppState>): void {
    this.tabsList.innerHTML = "";

    const files = Object.keys(state.project.files).sort((a, b) => {
      if (a === state.project.entry) return -1;
      if (b === state.project.entry) return 1;
      return a.localeCompare(b);
    });

    for (const file of files) {
      const tab = document.createElement("button");
      tab.className = `file-tab underline-tab${file === state.activeFile ? " active" : ""}`;
      tab.setAttribute("role", "tab");
      tab.setAttribute("aria-selected", file === state.activeFile ? "true" : "false");
      tab.setAttribute("data-testid", `file-tab-${file}`);

      // Check if file has diagnostics
      const diags = state.diagnostics.filter((d) => d.file === file || (file === state.project.entry && !d.file));
      const hasError = diags.some((d) => d.severity === "error");
      const hasWarning = diags.some((d) => d.severity === "warning");

      if (hasError || hasWarning) {
        const dot = document.createElement("span");
        dot.className = `tab-diagnostic-dot ${hasError ? "error" : "warning"}`;
        tab.appendChild(dot);
      }

      const label = document.createElement("span");
      label.textContent = file;
      tab.appendChild(label);

      // Non-entry files can be deleted or renamed
      if (file !== state.project.entry) {
        const closeBtn = document.createElement("span");
        closeBtn.className = "tab-close-btn";
        closeBtn.appendChild(icon("x", 12));
        closeBtn.title = `Delete ${file}`;
        closeBtn.setAttribute("role", "button");
        closeBtn.setAttribute("aria-label", `Delete file ${file}`);
        closeBtn.addEventListener("click", (e) => {
          e.stopPropagation();
          this.deleteFile(file);
        });
        tab.appendChild(closeBtn);
      }

      tab.addEventListener("click", () => {
        if (state.activeFile !== file) {
          this.switchFile(file);
        }
      });

      this.tabsList.appendChild(tab);
    }
  }

  private switchFile(path: string): void {
    const state = this.store.getState();
    const doc = Object.hasOwn(state.project.files, path) ? state.project.files[path]! : "";
    this.store.setState({ activeFile: path });

    if (!this.editorHandle) return;

    this.isUpdatingDoc = true;
    this.editorHandle.setDoc(doc);
    this.isUpdatingDoc = false;

    // Switch language if changed
    const lang = path.endsWith(".css") ? "css" : "html";
    if (lang !== this.currentLanguage) {
      this.currentLanguage = lang;
      this.editorHandle.destroy();
      this.initEditor();
    }
  }

  private deleteFile(path: string): void {
    const state = this.store.getState();
    if (path === state.project.entry) return;

    const nextFiles = { ...state.project.files };
    delete nextFiles[path];

    const nextActive = state.activeFile === path ? state.project.entry : state.activeFile;
    const nextProject = { ...state.project, files: nextFiles, updatedAt: Date.now() };

    this.store.setState({ project: nextProject, activeFile: nextActive });
    this.toast.show({ message: `Deleted ${path}`, type: "info" });
    this.callbacks.onDocChange(nextFiles[nextActive] ?? "");
  }

  private updateEditorDoc(state: Readonly<import("./state").AppState>): void {
    if (!this.editorHandle) return;
    const targetDoc = Object.hasOwn(state.project.files, state.activeFile)
      ? state.project.files[state.activeFile]!
      : "";
    if (this.editorHandle.getDoc() !== targetDoc) {
      this.isUpdatingDoc = true;
      this.editorHandle.setDoc(targetDoc);
      this.isUpdatingDoc = false;
    }
  }

  private updateEditorDiagnostics(state: Readonly<import("./state").AppState>): void {
    if (!this.editorHandle) return;
    this.editorHandle.setDiagnostics(state.diagnostics, state.activeFile);
  }

  private updateEditorTheme(state: Readonly<import("./state").AppState>): void {
    if (!this.editorHandle) return;
    this.editorHandle.setTheme(state.themeMode);
  }

  revealLine(line: number, column?: number, file?: string): void {
    if (
      file &&
      file !== this.store.getState().activeFile &&
      Object.hasOwn(this.store.getState().project.files, file)
    ) {
      this.switchFile(file);
    }
    if (this.editorHandle) {
      this.editorHandle.revealLine(line, column);
    }
  }

  focus(): void {
    if (this.editorHandle) {
      this.editorHandle.focus();
    }
  }

  private bindDropZone(): void {
    let dragCounter = 0;

    this.element.addEventListener("dragenter", (e) => {
      e.preventDefault();
      dragCounter++;
      this.dropOverlay.classList.add("active");
    });

    this.element.addEventListener("dragleave", (e) => {
      e.preventDefault();
      dragCounter--;
      if (dragCounter <= 0) {
        dragCounter = 0;
        this.dropOverlay.classList.remove("active");
      }
    });

    this.element.addEventListener("dragover", (e) => {
      e.preventDefault();
    });

    this.element.addEventListener("drop", async (e) => {
      e.preventDefault();
      dragCounter = 0;
      this.dropOverlay.classList.remove("active");

      const items = e.dataTransfer?.files;
      if (!items || items.length === 0) return;

      for (let i = 0; i < items.length; i++) {
        const file = items[i];
        if (file) {
          await this.handleUploadedFile(file);
        }
      }
    });
  }

  async handleUploadedFile(file: File): Promise<void> {
    const name = file.name;
    const ext = extensionOf(name);

    // 1. Text file
    if (isTextPath(name)) {
      const bytes = await readFileAsBytes(file);
      if (!bytes) {
        this.toast.show({ message: `Could not read ${name}`, type: "error" });
        return;
      }
      const decoder = new TextDecoder("utf-8");
      let text: string;
      try {
        text = decoder.decode(bytes);
      } catch {
        this.toast.show({ message: `${name} is not valid UTF-8 text`, type: "error" });
        return;
      }

      const state = this.store.getState();
      const limitProblem = checkAddTextFile(state.project, name, text);
      if (limitProblem) {
        this.toast.show({ message: limitProblem, type: "error" });
        return;
      }

      const nextFiles = { ...state.project.files, [name]: text };
      const nextProject = { ...state.project, files: nextFiles, updatedAt: Date.now() };
      this.store.setState({ project: nextProject, activeFile: name });
      this.toast.show({ message: `Added text file ${name}`, type: "success" });
      this.callbacks.onDocChange(text);
      return;
    }

    // 2. Font file (.ttf / .otf / .woff / .woff2)
    if (ext === "woff" || ext === "woff2") {
      this.toast.show({
        message: `Web font ${name} (.${ext}) is not supported directly by the compiler. Please upload TrueType (.ttf) or OpenType (.otf) fonts.`,
        type: "warning",
        durationMs: 5000,
      });
      return;
    }

    if (ext === "ttf" || ext === "otf") {
      const problem = checkProjectPath(name);
      if (problem) {
        this.toast.show({ message: problem, type: "error" });
        return;
      }
      const bytes = await readFileAsBytes(file);
      if (!bytes) {
        this.toast.show({ message: `Could not read font ${name}`, type: "error" });
        return;
      }
      const assetProblem = checkAddAssetFile(this.store.getState().project, name, bytes);
      if (assetProblem) {
        this.toast.show({ message: assetProblem, type: "error" });
        return;
      }
      try {
        const fontInfos = await this.client.addFont(bytes);
        const families = fontInfos.map((f) => f.family).join(", ");
        this.toast.show({
          message: `Registered font: ${families || name}`,
          type: "success",
        });
        // Also keep in project assets
        const state = this.store.getState();
        const nextAssets = { ...state.project.assets, [name]: bytes };
        const nextProject = { ...state.project, assets: nextAssets, updatedAt: Date.now() };
        this.store.setState({ project: nextProject });
      } catch (err) {
        this.toast.show({
          message: `Failed to load font ${name}: ${err instanceof Error ? err.message : String(err)}`,
          type: "error",
        });
      }
      return;
    }

    // 3. Binary project asset.
    const assetExtensions = new Set([
      "png", "jpg", "jpeg", "webp", "gif", "svg", "pptx", "potx", "glb",
      "wav", "mp3", "m4a", "aac", "ogg", "oga", "mp4", "m4v", "mov", "webm", "ogv", "vtt",
    ]);
    if (assetExtensions.has(ext)) {
      const bytes = await readFileAsBytes(file);
      if (!bytes) {
        this.toast.show({ message: `Could not read asset ${name}`, type: "error" });
        return;
      }
      const assetProblem = checkAddAssetFile(this.store.getState().project, name, bytes);
      if (assetProblem) {
        this.toast.show({ message: assetProblem, type: "error" });
        return;
      }

      try {
        await this.client.addAsset(name, bytes);
        const state = this.store.getState();
        const nextAssets = { ...state.project.assets, [name]: bytes };
        const nextProject = { ...state.project, assets: nextAssets, updatedAt: Date.now() };
        this.store.setState({ project: nextProject });
        this.toast.show({ message: `Added asset ${name}`, type: "success" });
      } catch (err) {
        this.toast.show({
          message: `Failed to add asset: ${err instanceof Error ? err.message : String(err)}`,
          type: "error",
        });
      }
      return;
    }

    this.toast.show({
      message: `Unsupported file type for ${name}. Upload images, media, PowerPoint templates, fonts, or HTML/CSS files.`,
      type: "warning",
    });
  }
}
