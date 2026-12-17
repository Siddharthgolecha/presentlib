/**
 * playground/src/ui/dialogs.ts
 *
 * Accessible modal dialogs: Share, Examples, Export, Assets, Help, Confirm, and Prompt.
 */

import { AppStore, getExportFileName } from "./state";
import { PresentlibClient } from "../sdk/client";
import type { Project } from "../sdk/types";
import { encodeShare } from "./lib/share";
import { examples } from "../examples";
import { exportProjectZip, importProjectZip } from "./lib/archive";
import { downloadBlob, readFileAsBytes } from "./lib/download";
import { utf8Length } from "./lib/encoding";
import { zipSync, strToU8 } from "fflate";
import { sanitizeSvg } from "./lib/sanitize-svg";
import { ToastManager } from "./toast";
import { LIMITS, checkAddAssetFile, checkProjectPath, isTextPath, defaultProject, projectFromExample } from "./lib/project";

export class DialogManager {
  private readonly store: AppStore;
  private readonly client: PresentlibClient;
  private readonly toast: ToastManager;

  constructor(store: AppStore, client: PresentlibClient, toast: ToastManager) {
    this.store = store;
    this.client = client;
    this.toast = toast;
  }

  createModalBase(title: string, onClose: () => void): { backdrop: HTMLElement; dialog: HTMLElement; body: HTMLElement; footer: HTMLElement } {
    const backdrop = document.createElement("div");
    backdrop.className = "modal-backdrop";
    backdrop.setAttribute("role", "dialog");
    backdrop.setAttribute("aria-modal", "true");
    backdrop.setAttribute("aria-label", title);

    const dialog = document.createElement("div");
    dialog.className = "modal-dialog";

    const header = document.createElement("div");
    header.className = "modal-header";

    const titleEl = document.createElement("h2");
    titleEl.className = "modal-title";
    titleEl.textContent = title;
    header.appendChild(titleEl);

    const closeBtn = document.createElement("button");
    closeBtn.className = "modal-close-btn";
    closeBtn.innerHTML = "&times;";
    closeBtn.setAttribute("aria-label", "Close dialog");
    closeBtn.addEventListener("click", () => {
      backdrop.remove();
      onClose();
    });
    header.appendChild(closeBtn);

    dialog.appendChild(header);

    const body = document.createElement("div");
    body.className = "modal-body";
    dialog.appendChild(body);

    const footer = document.createElement("div");
    footer.className = "modal-footer";
    dialog.appendChild(footer);

    backdrop.appendChild(dialog);

    // Close on backdrop click or Escape
    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop) {
        backdrop.remove();
        onClose();
      }
    });

    const keyHandler = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        backdrop.remove();
        onClose();
        document.removeEventListener("keydown", keyHandler);
      }
    };
    document.addEventListener("keydown", keyHandler);

    document.body.appendChild(backdrop);
    return { backdrop, dialog, body, footer };
  }

  showConfirm(opts: { title: string; message: string; confirmLabel?: string; onConfirm: () => void; isDanger?: boolean }): void {
    const { backdrop, body, footer } = this.createModalBase(opts.title, () => {});

    const msg = document.createElement("p");
    msg.textContent = opts.message;
    body.appendChild(msg);

    const cancelBtn = document.createElement("button");
    cancelBtn.className = "btn";
    cancelBtn.textContent = "Cancel";
    cancelBtn.addEventListener("click", () => backdrop.remove());
    footer.appendChild(cancelBtn);

    const confirmBtn = document.createElement("button");
    confirmBtn.className = `btn ${opts.isDanger ? "btn-danger" : "btn-primary"}`;
    confirmBtn.textContent = opts.confirmLabel ?? "Confirm";
    confirmBtn.addEventListener("click", () => {
      backdrop.remove();
      opts.onConfirm();
    });
    footer.appendChild(confirmBtn);

    confirmBtn.focus();
  }

  showPrompt(opts: { title: string; label: string; defaultValue?: string; placeholder?: string; onConfirm: (val: string) => void }): void {
    const { backdrop, body, footer } = this.createModalBase(opts.title, () => {});

    const label = document.createElement("label");
    label.textContent = opts.label;
    label.style.display = "block";
    label.style.fontWeight = "500";
    body.appendChild(label);

    const input = document.createElement("input");
    input.type = "text";
    input.value = opts.defaultValue ?? "";
    input.placeholder = opts.placeholder ?? "";
    input.style.width = "100%";
    body.appendChild(input);

    const errorMsg = document.createElement("p");
    errorMsg.style.color = "var(--color-error)";
    errorMsg.style.fontSize = "var(--font-size-xs)";
    errorMsg.style.display = "none";
    body.appendChild(errorMsg);

    const cancelBtn = document.createElement("button");
    cancelBtn.className = "btn";
    cancelBtn.textContent = "Cancel";
    cancelBtn.addEventListener("click", () => backdrop.remove());
    footer.appendChild(cancelBtn);

    const submitBtn = document.createElement("button");
    submitBtn.className = "btn btn-primary";
    submitBtn.textContent = "OK";

    const submit = () => {
      const val = input.value.trim();
      const problem = checkProjectPath(val);
      if (problem) {
        errorMsg.textContent = problem;
        errorMsg.style.display = "block";
        return;
      }
      backdrop.remove();
      opts.onConfirm(val);
    };

    submitBtn.addEventListener("click", submit);
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") submit();
    });

    footer.appendChild(submitBtn);
    input.focus();
  }

  showShareModal(): void {
    const state = this.store.getState();
    const share = encodeShare({ entry: state.project.entry, files: state.project.files });

    const { backdrop, body, footer } = this.createModalBase("Share Presentation", () => {});

    if (!share.fits) {
      body.innerHTML = `
        <p>This project is too large (${Math.round(share.bytes / 1024)} KiB) to fit into a URL fragment (limit 8 KiB).</p>
        <p>To share this project, export it as a <strong>Project .zip</strong> archive instead.</p>
      `;
      const exportZipBtn = document.createElement("button");
      exportZipBtn.className = "btn btn-primary";
      exportZipBtn.textContent = "Export Project .zip";
      exportZipBtn.addEventListener("click", () => {
        backdrop.remove();
        this.exportZip();
      });
      footer.appendChild(exportZipBtn);
      return;
    }

    const desc = document.createElement("p");
    desc.textContent = "Anyone with this link can view and edit a copy of your presentation in their browser. Nothing is uploaded — everything is stored in the link fragment.";
    body.appendChild(desc);

    if (share.warn) {
      const warn = document.createElement("div");
      warn.className = "notice-banner";
      warn.style.borderRadius = "var(--radius-xs)";
      warn.textContent = `Warning: This link is ${Math.round(share.bytes / 1024)} KiB. Some chat applications or email clients may truncate long URLs.`;
      body.appendChild(warn);
    }

    const inputGroup = document.createElement("div");
    inputGroup.style.display = "flex";
    inputGroup.style.gap = "8px";

    const urlInput = document.createElement("input");
    urlInput.type = "text";
    urlInput.value = share.url;
    urlInput.readOnly = true;
    urlInput.style.flex = "1";
    inputGroup.appendChild(urlInput);

    const copyBtn = document.createElement("button");
    copyBtn.className = "btn btn-primary";
    copyBtn.textContent = "Copy link";
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(share.url);
        copyBtn.textContent = "Copied!";
        this.toast.show({ message: "Share link copied to clipboard", type: "success" });
        setTimeout(() => {
          copyBtn.textContent = "Copy link";
        }, 2000);
      } catch {
        urlInput.select();
        document.execCommand("copy");
        this.toast.show({ message: "Link selected, press Ctrl+C to copy", type: "info" });
      }
    });
    inputGroup.appendChild(copyBtn);

    body.appendChild(inputGroup);

    const sizeNote = document.createElement("p");
    sizeNote.style.fontSize = "var(--font-size-xs)";
    sizeNote.style.color = "var(--text-muted)";
    sizeNote.textContent = `Link size: ${share.bytes} bytes (${Math.round((share.bytes / 8192) * 100)}% of URL capacity)`;
    body.appendChild(sizeNote);

    const closeBtn = document.createElement("button");
    closeBtn.className = "btn";
    closeBtn.textContent = "Close";
    closeBtn.addEventListener("click", () => backdrop.remove());
    footer.appendChild(closeBtn);
  }

  showExamplesModal(onLoadExample: (exampleId: string) => void): void {
    const { backdrop, body, footer } = this.createModalBase("Examples", () => {});

    const container = document.createElement("div");
    container.className = "examples-grid";

    // Group examples by category
    const categories = new Map<string, typeof examples>();
    for (const ex of examples) {
      const list = categories.get(ex.category) ?? [];
      list.push(ex);
      categories.set(ex.category, list);
    }

    for (const [cat, list] of categories.entries()) {
      const section = document.createElement("div");

      const catTitle = document.createElement("div");
      catTitle.className = "example-category-title";
      catTitle.textContent = cat;
      section.appendChild(catTitle);

      for (const ex of list) {
        const card = document.createElement("button");
        card.className = "example-card";
        card.setAttribute("data-testid", `example-${ex.id}`);
        card.setAttribute("aria-label", `Load example: ${ex.title}`);

        const title = document.createElement("div");
        title.className = "example-card-title";
        title.textContent = ex.title;
        card.appendChild(title);

        const summary = document.createElement("div");
        summary.className = "example-card-summary";
        summary.textContent = ex.summary;
        card.appendChild(summary);

        card.addEventListener("click", () => {
          backdrop.remove();
          onLoadExample(ex.id);
        });

        section.appendChild(card);
      }

      container.appendChild(section);
    }

    body.appendChild(container);

    const closeBtn = document.createElement("button");
    closeBtn.className = "btn";
    closeBtn.textContent = "Close";
    closeBtn.addEventListener("click", () => backdrop.remove());
    footer.appendChild(closeBtn);
  }

  showHelpModal(): void {
    const { backdrop, body, footer } = this.createModalBase("Keyboard Shortcuts & Help", () => {});

    body.innerHTML = `
      <table class="shortcut-table">
        <tbody>
          <tr><td><kbd>Ctrl</kbd> / <kbd>Cmd</kbd> + <kbd>Enter</kbd></td><td>Force compile presentation</td></tr>
          <tr><td><kbd>Ctrl</kbd> / <kbd>Cmd</kbd> + <kbd>S</kbd></td><td>Save project to browser storage</td></tr>
          <tr><td><kbd>Ctrl</kbd> / <kbd>Cmd</kbd> + <kbd>K</kbd></td><td>Open Examples menu</td></tr>
          <tr><td><kbd>Ctrl</kbd> / <kbd>Cmd</kbd> + <kbd>Shift</kbd> + <kbd>E</kbd></td><td>Open Export menu</td></tr>
          <tr><td><kbd>Alt</kbd> + <kbd>&larr;</kbd> / <kbd>&rarr;</kbd></td><td>Navigate previous / next slide</td></tr>
          <tr><td><kbd>Alt</kbd> + <kbd>+</kbd> / <kbd>-</kbd> / <kbd>0</kbd></td><td>Zoom in / Zoom out / Zoom fit</td></tr>
          <tr><td><kbd>Alt</kbd> + <kbd>Enter</kbd></td><td>Toggle fullscreen presentation mode</td></tr>
          <tr><td><kbd>Ctrl</kbd> / <kbd>Cmd</kbd> + <kbd>.</kbd> or <kbd>F8</kbd></td><td>Jump to next problem diagnostic marker</td></tr>
          <tr><td><kbd>Esc</kbd>, then <kbd>Tab</kbd></td><td>Escape editor keyboard trap (accessible focus)</td></tr>
        </tbody>
      </table>
      <div style="margin-top: 12px; font-size: var(--font-size-xs); color: var(--text-muted);">
        <p>For documentation, guides and full API reference, visit <a href="../" target="_blank" rel="noopener">presentlib documentation</a>.</p>
      </div>
    `;

    const closeBtn = document.createElement("button");
    closeBtn.className = "btn";
    closeBtn.textContent = "Close";
    closeBtn.addEventListener("click", () => backdrop.remove());
    footer.appendChild(closeBtn);
  }

  showAssetsModal(): void {
    const state = this.store.getState();
    const assets = state.project.assets;
    const paths = Object.keys(assets).sort();

    const { backdrop, body, footer } = this.createModalBase("Project Assets & Fonts", () => {});

    const fileInput = document.createElement("input");
    fileInput.type = "file";
    fileInput.multiple = true;
    fileInput.accept = "image/*,.ttf,.otf";
    fileInput.style.display = "none";
    fileInput.addEventListener("change", async () => {
      const files = fileInput.files;
      if (!files) return;
      for (let i = 0; i < files.length; i++) {
        const f = files[i];
        if (f) {
          const problem = checkProjectPath(f.name);
          if (problem) {
            this.toast.show({ message: `Could not add "${f.name}": ${problem}`, type: "error" });
            continue;
          }
          const bytes = await readFileAsBytes(f);
          if (bytes) {
            const curAssets = this.store.getState().project.assets;
            const assetProblem = checkAddAssetFile({ ...this.store.getState().project, assets: curAssets }, f.name, bytes);
            if (assetProblem) {
              this.toast.show({ message: `Could not add "${f.name}": ${assetProblem}`, type: "error" });
              continue;
            }
            try {
              if (f.name.endsWith(".ttf") || f.name.endsWith(".otf")) {
                await this.client.addFont(bytes);
              } else {
                await this.client.addAsset(f.name, bytes);
              }
            } catch (err) {
              const reason = err instanceof Error ? err.message : String(err);
              this.toast.show({ message: `Could not add "${f.name}": ${reason}`, type: "error" });
              continue;
            }
            const s = this.store.getState();
            const nextAssets = { ...s.project.assets, [f.name]: bytes };
            const nextProject = { ...s.project, assets: nextAssets, updatedAt: Date.now() };
            this.store.setState({ project: nextProject });
          }
        }
      }
      backdrop.remove();
      this.showAssetsModal();
    });
    body.appendChild(fileInput);

    const uploadBtn = document.createElement("button");
    uploadBtn.className = "btn btn-primary";
    uploadBtn.textContent = "+ Upload asset or font";
    uploadBtn.addEventListener("click", () => fileInput.click());
    body.appendChild(uploadBtn);

    if (paths.length === 0) {
      const empty = document.createElement("p");
      empty.style.color = "var(--text-muted)";
      empty.style.margin = "12px 0";
      empty.textContent = "No binary assets or custom fonts in this project. Drag and drop images (.png, .jpg, .svg) or fonts (.ttf, .otf) into the editor.";
      body.appendChild(empty);
    } else {
      const table = document.createElement("table");
      table.className = "output-table";
      table.style.marginTop = "12px";

      const thead = document.createElement("thead");
      const headRow = document.createElement("tr");
      for (const heading of ["Path", "Size", "Action"]) {
        const th = document.createElement("th");
        th.textContent = heading;
        headRow.appendChild(th);
      }
      thead.appendChild(headRow);
      table.appendChild(thead);

      const tbody = document.createElement("tbody");
      for (const p of paths) {
        const b = Object.hasOwn(assets, p) ? assets[p] : undefined;
        const sizeStr = b ? `${Math.round(b.length / 1024)} KiB` : "0 KiB";
        const tr = document.createElement("tr");

        const tdPath = document.createElement("td");
        const code = document.createElement("code");
        code.textContent = p;
        tdPath.appendChild(code);

        const tdSize = document.createElement("td");
        tdSize.textContent = sizeStr;

        const tdAction = document.createElement("td");
        const btn = document.createElement("button");
        btn.className = "btn-status remove-asset-btn";
        btn.setAttribute("data-path", p);
        btn.style.color = "var(--color-error)";
        btn.style.cursor = "pointer";
        btn.textContent = "Remove";
        btn.addEventListener("click", async () => {
          await this.client.removeAsset(p);
          const s = this.store.getState();
          const nextAssets = { ...s.project.assets };
          delete nextAssets[p];
          const nextProject = { ...s.project, assets: nextAssets, updatedAt: Date.now() };
          this.store.setState({ project: nextProject });
          backdrop.remove();
          this.showAssetsModal();
        });
        tdAction.appendChild(btn);

        tr.append(tdPath, tdSize, tdAction);
        tbody.appendChild(tr);
      }
      table.appendChild(tbody);
      body.appendChild(table);
    }

    const closeBtn = document.createElement("button");
    closeBtn.className = "btn";
    closeBtn.textContent = "Done";
    closeBtn.addEventListener("click", () => backdrop.remove());
    footer.appendChild(closeBtn);
  }

  async exportPptx(): Promise<void> {
    const state = this.store.getState();
    const title = state.lastCompileResponse?.title || state.project.name || "presentation";
    const fileName = getExportFileName(title, "pptx");

    this.toast.show({ message: "Compiling PowerPoint presentation...", type: "info" });

    try {
      const res = await this.client.exportPptx({
        entry: state.project.entry,
        files: state.project.files,
        showBoxes: false,
      });

      if (!res.bytes || res.bytes.byteLength === 0) {
        this.toast.show({ message: "Export failed: PowerPoint generation returned no data", type: "error" });
        return;
      }

      downloadBlob(
        fileName,
        res.bytes,
        "application/vnd.openxmlformats-officedocument.presentationml.presentation"
      );
      this.toast.show({ message: `Downloaded ${fileName}`, type: "success" });
    } catch (err) {
      this.toast.show({
        message: `PowerPoint export failed: ${err instanceof Error ? err.message : String(err)}`,
        type: "error",
      });
    }
  }

  exportCurrentSvg(): void {
    const state = this.store.getState();
    const res = state.lastCompileResponse?.ok ? state.lastCompileResponse : state.lastSuccessfulResponse;
    if (!res || !res.svgs || res.svgs.length === 0) {
      this.toast.show({ message: "No slide SVG available to export", type: "warning" });
      return;
    }

    const idx = Math.min(state.currentSlide, res.svgs.length) - 1;
    const rawSvg = res.svgs[idx] || "";
    const sanitized = sanitizeSvg(rawSvg, { idPrefix: `s${state.currentSlide}-` });
    const title = state.lastCompileResponse?.title || state.project.name || "presentation";
    const fileName = getExportFileName(`${title}-slide-${state.currentSlide}`, "svg");

    downloadBlob(fileName, sanitized.svg, "image/svg+xml");
    this.toast.show({ message: `Downloaded ${fileName}`, type: "success" });
  }

  exportAllSvgZip(): void {
    const state = this.store.getState();
    const res = state.lastCompileResponse?.ok ? state.lastCompileResponse : state.lastSuccessfulResponse;
    if (!res || !res.svgs || res.svgs.length === 0) {
      this.toast.show({ message: "No slide SVGs available to export", type: "warning" });
      return;
    }

    const zippable: Record<string, Uint8Array> = {};
    for (let i = 0; i < res.svgs.length; i++) {
      const num = String(i + 1).padStart(2, "0");
      const raw = res.svgs[i] || "";
      const san = sanitizeSvg(raw, { idPrefix: `s${i + 1}-` });
      zippable[`slide-${num}.svg`] = strToU8(san.svg);
    }

    const zipBytes = zipSync(zippable);
    const title = state.lastCompileResponse?.title || state.project.name || "presentation";
    const fileName = getExportFileName(`${title}-svgs`, "zip");

    downloadBlob(fileName, zipBytes, "application/zip");
    this.toast.show({ message: `Downloaded ${fileName}`, type: "success" });
  }

  exportSourceHtml(): void {
    const state = this.store.getState();
    const entryContent = state.project.files[state.project.entry] ?? "";
    const title = state.lastCompileResponse?.title || state.project.name || "presentation";
    const fileName = getExportFileName(title, "html");

    downloadBlob(fileName, entryContent, "text/html;charset=utf-8");
    this.toast.show({ message: `Downloaded ${fileName}`, type: "success" });
  }

  exportZip(): void {
    const state = this.store.getState();
    try {
      const bytes = exportProjectZip(state.project);
      const title = state.lastCompileResponse?.title || state.project.name || "presentation";
      const fileName = getExportFileName(title, "zip");
      downloadBlob(fileName, bytes, "application/zip");
      this.toast.show({ message: `Downloaded ${fileName}`, type: "success" });
    } catch (err) {
      this.toast.show({
        message: `Zip export failed: ${err instanceof Error ? err.message : String(err)}`,
        type: "error",
      });
    }
  }

  async importFile(file: File): Promise<void> {
    const name = file.name;
    const bytes = await readFileAsBytes(file);
    if (!bytes) {
      this.toast.show({ message: `Could not read ${name}`, type: "error" });
      return;
    }

    if (name.endsWith(".zip")) {
      const result = importProjectZip(bytes);
      if ("error" in result) {
        this.toast.show({ message: `Import error: ${result.error}`, type: "error" });
        return;
      }
      this.showConfirm({
        title: "Import Project Zip",
        message: `Importing "${result.name}" will replace your current project. Continue?`,
        confirmLabel: "Import",
        onConfirm: () => void this.applyImportedProject(result),
      });
      return;
    }

    if (isTextPath(name)) {
      if (bytes.length > LIMITS.maxTextBytes) {
        this.toast.show({ message: `${name} exceeds 2 MiB limit`, type: "error" });
        return;
      }
      const decoder = new TextDecoder("utf-8", { fatal: true });
      let text: string;
      try {
        text = decoder.decode(bytes);
      } catch {
        this.toast.show({ message: "Invalid UTF-8 text file", type: "error" });
        return;
      }
      if (utf8Length(text) > LIMITS.maxTextBytes) {
        this.toast.show({ message: `${name} exceeds 2 MiB limit`, type: "error" });
        return;
      }

      this.showConfirm({
        title: "Import File",
        message: `Replace content of entry file (${this.store.getState().project.entry}) with "${name}"?`,
        confirmLabel: "Replace",
        onConfirm: () => {
          const state = this.store.getState();
          const nextFiles = { ...state.project.files, [state.project.entry]: text };
          const nextProject = { ...state.project, files: nextFiles, updatedAt: Date.now() };
          this.store.setState({ project: nextProject });
          this.toast.show({ message: `Imported ${name} into ${state.project.entry}`, type: "success" });
        },
      });
      return;
    }

    this.toast.show({ message: "Please select a .zip archive or .html file to import", type: "warning" });
  }

  private async applyImportedProject(project: Project): Promise<void> {
    const previous = this.store.getState().project;
    const register = async (assets: Project["assets"]) => {
      // Post the asset operations together so the WASM worker receives them in order.
      await Promise.all([
        this.client.clearAssets(),
        ...Object.entries(assets).map(([path, bytes]) => this.client.addAsset(path, bytes)),
      ]);
    };
    try {
      await register(project.assets);
    } catch (error) {
      await register(previous.assets).catch(() => {});
      this.toast.show({ message: `Could not import project assets: ${String(error)}`, type: "error" });
      return;
    }
    this.store.setState({
      project,
      activeFile: project.entry,
      currentSlide: 1,
    });
    this.toast.show({ message: `Imported project "${project.name}"`, type: "success" });
  }

  resetProject(): void {
    this.showConfirm({
      title: "Reset Project",
      message: "Reset presentation to default blank deck or original example template? Any unsaved edits will be lost.",
      confirmLabel: "Reset",
      isDanger: true,
      onConfirm: () => {
        const state = this.store.getState();
        let targetProject = defaultProject();
        if (state.project.exampleId) {
          const ex = examples.find((e) => e.id === state.project.exampleId);
          if (ex) {
            targetProject = projectFromExample(ex);
          }
        }
        this.store.setState({
          project: targetProject,
          activeFile: targetProject.entry,
          currentSlide: 1,
        });
        this.toast.show({ message: "Project reset", type: "info" });
      },
    });
  }
}
