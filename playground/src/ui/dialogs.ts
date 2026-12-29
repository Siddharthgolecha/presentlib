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
import { ARCHIVE_LIMITS, exportProjectZip, importProjectZip } from "./lib/archive";
import { downloadBlob, readFileAsBytes } from "./lib/download";
import { addProjectAsset } from "./lib/project-assets";
import { utf8Length } from "./lib/encoding";
import { zipSync, strToU8 } from "fflate";
import { sanitizeSvg } from "./lib/sanitize-svg";
import { ToastManager } from "./toast";
import { icon } from "./icons";

const FOCUSABLE = 'a[href], button:not([disabled]), input:not([disabled]):not([type="hidden"]), select, textarea, [tabindex]:not([tabindex="-1"])';

/** Keeps Tab and Shift+Tab inside an open dialog. */
function trapFocus(dialog: HTMLElement, e: KeyboardEvent): void {
  const items = [...dialog.querySelectorAll<HTMLElement>(FOCUSABLE)].filter((el) => !el.hidden && el.offsetParent !== null);
  if (items.length === 0) return;
  const first = items[0]!;
  const last = items[items.length - 1]!;
  if (e.shiftKey && (document.activeElement === first || !dialog.contains(document.activeElement))) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && document.activeElement === last) {
    e.preventDefault();
    first.focus();
  }
}
import { LIMITS, checkAddTextFile, checkProjectPath, extensionOf, isSupportedAssetPath, defaultProject, projectFromExample } from "./lib/project";

export class DialogManager {
  private readonly store: AppStore;
  private readonly client: PresentlibClient;
  private readonly toast: ToastManager;
  private projectReplacement: Promise<boolean> | null = null;

  constructor(store: AppStore, client: PresentlibClient, toast: ToastManager) {
    this.store = store;
    this.client = client;
    this.toast = toast;
  }

  /**
   * Builds a modal frame: a sentence title (with an optional muted count), a body and a footer.
   * `close()` removes the modal, its listeners and returns focus to whatever opened it.
   */
  createModalBase(
    title: string,
    onClose: () => void,
    opts: { count?: number; size?: "default" | "wide" } = {},
  ): { backdrop: HTMLElement; dialog: HTMLElement; body: HTMLElement; footer: HTMLElement; close: () => void } {
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;

    const backdrop = document.createElement("div");
    backdrop.className = "modal-backdrop";

    const dialog = document.createElement("div");
    dialog.className = `modal-dialog${opts.size === "wide" ? " modal-wide" : ""}`;
    dialog.setAttribute("role", "dialog");
    dialog.setAttribute("aria-modal", "true");
    dialog.setAttribute("aria-label", title);

    const header = document.createElement("div");
    header.className = "modal-header";

    const titleEl = document.createElement("h2");
    titleEl.className = "modal-title";
    titleEl.textContent = title;
    if (opts.count !== undefined) {
      const count = document.createElement("span");
      count.className = "modal-count num";
      count.textContent = String(opts.count);
      titleEl.appendChild(count);
    }
    header.appendChild(titleEl);

    const closeBtn = document.createElement("button");
    closeBtn.type = "button";
    closeBtn.className = "modal-close-btn";
    closeBtn.appendChild(icon("x"));
    closeBtn.setAttribute("aria-label", "Close dialog");
    header.appendChild(closeBtn);

    dialog.appendChild(header);

    const body = document.createElement("div");
    body.className = "modal-body";
    dialog.appendChild(body);

    const footer = document.createElement("div");
    footer.className = "modal-footer";
    dialog.appendChild(footer);

    backdrop.appendChild(dialog);

    let closed = false;
    const keyHandler = (e: KeyboardEvent) => {
      // Only the topmost modal answers the keyboard.
      const open = document.querySelectorAll(".modal-backdrop");
      if (open[open.length - 1] !== backdrop) return;
      if (e.key === "Escape") {
        e.preventDefault();
        close();
      } else if (e.key === "Tab") {
        trapFocus(dialog, e);
      }
    };
    const close = () => {
      if (closed) return;
      closed = true;
      document.removeEventListener("keydown", keyHandler);
      backdrop.remove();
      if (opener?.isConnected) opener.focus();
      onClose();
    };

    closeBtn.addEventListener("click", close);
    backdrop.addEventListener("click", (e) => {
      if (e.target === backdrop) close();
    });
    document.addEventListener("keydown", keyHandler);

    document.body.appendChild(backdrop);
    // Callers focus their own control after this returns; fall back to the close button.
    queueMicrotask(() => {
      if (!closed && !dialog.contains(document.activeElement)) closeBtn.focus();
    });
    return { backdrop, dialog, body, footer, close };
  }

  private footerButton(footer: HTMLElement, label: string, onClick: () => void, variant = ""): HTMLButtonElement {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = variant ? `btn ${variant}` : "btn";
    btn.textContent = label;
    btn.addEventListener("click", onClick);
    footer.appendChild(btn);
    return btn;
  }

  showConfirm(opts: { title: string; message: string; confirmLabel?: string; onConfirm: () => void; isDanger?: boolean }): void {
    const { body, footer, close } = this.createModalBase(opts.title, () => {});

    const msg = document.createElement("p");
    msg.textContent = opts.message;
    body.appendChild(msg);

    this.footerButton(footer, "Cancel", close);
    const confirmBtn = this.footerButton(footer, opts.confirmLabel ?? "Confirm", () => {
      close();
      opts.onConfirm();
    }, opts.isDanger ? "btn-danger" : "btn-primary");

    confirmBtn.focus();
  }

  showPrompt(opts: { title: string; label: string; defaultValue?: string; placeholder?: string; onConfirm: (val: string) => void }): void {
    const { body, footer, close } = this.createModalBase(opts.title, () => {});

    const inputId = `prompt-${Date.now()}`;
    const label = document.createElement("label");
    label.className = "modal-label";
    label.htmlFor = inputId;
    label.textContent = opts.label;
    body.appendChild(label);

    const input = document.createElement("input");
    input.type = "text";
    input.id = inputId;
    input.className = "modal-input";
    input.value = opts.defaultValue ?? "";
    input.placeholder = opts.placeholder ?? "";
    body.appendChild(input);

    const errorMsg = document.createElement("p");
    errorMsg.className = "modal-error";
    errorMsg.hidden = true;
    body.appendChild(errorMsg);

    const submit = () => {
      const val = input.value.trim();
      const problem = checkProjectPath(val);
      if (problem) {
        errorMsg.textContent = problem;
        errorMsg.hidden = false;
        input.setAttribute("aria-invalid", "true");
        return;
      }
      close();
      opts.onConfirm(val);
    };

    this.footerButton(footer, "Cancel", close);
    this.footerButton(footer, "OK", submit, "btn-primary");
    input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") submit();
    });

    input.focus();
  }

  showShareModal(): void {
    const state = this.store.getState();
    const share = encodeShare({ entry: state.project.entry, files: state.project.files });

    const { body, footer, close } = this.createModalBase("Share this presentation", () => {});

    if (!share.fits) {
      const tooLarge = document.createElement("p");
      tooLarge.textContent = `This project is ${Math.round(share.bytes / 1024)} KiB, too large for a link (the limit is 8 KiB).`;
      const instead = document.createElement("p");
      instead.textContent = "Export it as a project .zip and send the file instead.";
      body.append(tooLarge, instead);
      this.footerButton(footer, "Close", close);
      this.footerButton(footer, "Export project .zip", () => {
        close();
        this.exportZip();
      }, "btn-primary");
      return;
    }

    const desc = document.createElement("p");
    desc.textContent = "Anyone with this link can open and edit a copy in their browser. Nothing is uploaded: the whole project lives in the part of the link after the #.";
    body.appendChild(desc);

    if (share.warn) {
      const warn = document.createElement("p");
      warn.className = "modal-callout";
      warn.append(icon("alert-triangle", 14), document.createTextNode(
        `This link is ${Math.round(share.bytes / 1024)} KiB. Some chat and email apps cut long links short.`,
      ));
      body.appendChild(warn);
    }

    const inputGroup = document.createElement("div");
    inputGroup.className = "share-row";

    const urlInput = document.createElement("input");
    urlInput.type = "text";
    urlInput.className = "modal-input share-url num";
    urlInput.value = share.url;
    urlInput.readOnly = true;
    urlInput.setAttribute("aria-label", "Share link");
    inputGroup.appendChild(urlInput);

    const copyBtn = document.createElement("button");
    copyBtn.type = "button";
    copyBtn.className = "btn btn-primary";
    copyBtn.textContent = "Copy link";
    copyBtn.addEventListener("click", async () => {
      try {
        await navigator.clipboard.writeText(share.url);
        copyBtn.textContent = "Copied";
        this.toast.show({ message: "Share link copied to the clipboard.", type: "success" });
        setTimeout(() => {
          copyBtn.textContent = "Copy link";
        }, 2000);
      } catch {
        urlInput.select();
        document.execCommand("copy");
        this.toast.show({ message: "Link selected. Press Ctrl+C to copy it.", type: "info" });
      }
    });
    inputGroup.appendChild(copyBtn);

    body.appendChild(inputGroup);

    const sizeNote = document.createElement("p");
    sizeNote.className = "modal-note num";
    sizeNote.textContent = `${share.bytes} bytes, ${Math.round((share.bytes / 8192) * 100)}% of the 8 KiB link limit`;
    body.appendChild(sizeNote);

    this.footerButton(footer, "Close", close);
    urlInput.select();
    copyBtn.focus();
  }

  showExamplesModal(onLoadExample: (exampleId: string) => void): void {
    const { body, footer, close } = this.createModalBase("Examples", () => {}, { count: examples.length, size: "wide" });
    const currentId = this.store.getState().project.exampleId;

    const filterWrap = document.createElement("div");
    filterWrap.className = "examples-filter";
    const filter = document.createElement("input");
    filter.type = "search";
    filter.className = "modal-input";
    filter.placeholder = "Filter by name, topic or category";
    filter.setAttribute("aria-label", "Filter examples");
    filter.setAttribute("data-testid", "examples-filter");
    filter.autocomplete = "off";
    filter.spellcheck = false;
    filterWrap.append(icon("search", 14), filter);
    body.appendChild(filterWrap);

    const list = document.createElement("div");
    list.className = "examples-list";
    body.appendChild(list);

    const empty = document.createElement("p");
    empty.className = "examples-empty";
    empty.hidden = true;
    body.appendChild(empty);

    // Group examples by category, keeping the catalogue order.
    const categories = new Map<string, typeof examples>();
    for (const ex of examples) {
      const group = categories.get(ex.category) ?? [];
      group.push(ex);
      categories.set(ex.category, group);
    }

    const rows: { el: HTMLButtonElement; text: string }[] = [];
    const groups: { el: HTMLElement; rows: HTMLButtonElement[] }[] = [];
    for (const [cat, group] of categories.entries()) {
      const section = document.createElement("section");
      section.className = "example-group";
      section.setAttribute("aria-label", cat);

      const catTitle = document.createElement("h3");
      catTitle.className = "example-category-title";
      catTitle.textContent = cat;
      section.appendChild(catTitle);

      const groupRows: HTMLButtonElement[] = [];
      for (const ex of group) {
        const row = document.createElement("button");
        row.type = "button";
        row.className = `example-row${ex.id === currentId ? " current" : ""}`;
        row.setAttribute("data-testid", `example-${ex.id}`);
        row.setAttribute("aria-label", `Load example: ${ex.title}`);
        if (ex.id === currentId) row.setAttribute("aria-current", "true");

        const text = document.createElement("span");
        text.className = "example-row-text";
        const title = document.createElement("span");
        title.className = "example-row-title";
        title.textContent = ex.title;
        const summary = document.createElement("span");
        summary.className = "example-row-summary";
        summary.textContent = ex.summary;
        text.append(title, summary);
        row.appendChild(text);

        if (ex.id === currentId) {
          const note = document.createElement("span");
          note.className = "example-row-note";
          note.textContent = "Open now";
          row.appendChild(note);
        }

        row.addEventListener("click", () => {
          close();
          onLoadExample(ex.id);
        });

        section.appendChild(row);
        groupRows.push(row);
        rows.push({ el: row, text: `${ex.title} ${ex.summary} ${ex.category} ${ex.id}`.toLowerCase() });
      }

      list.appendChild(section);
      groups.push({ el: section, rows: groupRows });
    }

    const visibleRows = () => rows.filter((r) => !r.el.hidden).map((r) => r.el);

    filter.addEventListener("input", () => {
      const terms = filter.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
      for (const row of rows) row.el.hidden = !terms.every((t) => row.text.includes(t));
      for (const group of groups) group.el.hidden = group.rows.every((r) => r.hidden);
      const matches = visibleRows().length;
      empty.hidden = matches > 0;
      empty.textContent = `No examples match “${filter.value.trim()}”.`;
    });

    // Arrow keys walk the visible rows; Enter in the filter opens the first match.
    body.addEventListener("keydown", (e) => {
      const visible = visibleRows();
      if (visible.length === 0) return;
      const at = visible.indexOf(document.activeElement as HTMLButtonElement);
      if (e.key === "ArrowDown") {
        e.preventDefault();
        visible[at < 0 ? 0 : Math.min(at + 1, visible.length - 1)]?.focus();
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        if (at <= 0) filter.focus();
        else visible[at - 1]?.focus();
      } else if (e.key === "Enter" && e.target === filter) {
        e.preventDefault();
        visible[0]?.click();
      }
    });

    const hint = document.createElement("p");
    hint.className = "modal-footer-note";
    hint.textContent = "Loading an example replaces the current project.";
    footer.appendChild(hint);
    this.footerButton(footer, "Close", close);

    filter.focus();
  }

  showHelpModal(): void {
    const { body, footer, close } = this.createModalBase("Keyboard shortcuts", () => {});

    const mod = /Mac|iPhone|iPad/.test(navigator.platform) ? "Cmd" : "Ctrl";
    // Each row: the key combinations, what they do, and the word between the combinations.
    const shortcuts: [string[][], string, string?][] = [
      [[[mod, "Enter"]], "Compile now"],
      [[[mod, "S"]], "Save the project in this browser"],
      [[[mod, "K"]], "Open the examples"],
      [[[mod, "Shift", "E"]], "Open the export menu"],
      [[["Alt", "←"], ["Alt", "→"]], "Previous or next slide"],
      [[["Alt", "+"], ["Alt", "-"], ["Alt", "0"]], "Zoom in, zoom out, fit"],
      [[["Alt", "Enter"]], "Present fullscreen"],
      [[[mod, "."], ["F8"]], "Go to the next problem"],
      [[["Esc"], ["Tab"]], "Leave the editor with the keyboard", "then"],
    ];

    const list = document.createElement("dl");
    list.className = "shortcut-list";
    for (const [combos, action, joiner = "or"] of shortcuts) {
      const keys = document.createElement("dt");
      combos.forEach((combo, i) => {
        if (i > 0) keys.appendChild(document.createTextNode(` ${joiner} `));
        const group = document.createElement("span");
        group.className = "shortcut-combo";
        for (const key of combo) {
          const kbd = document.createElement("kbd");
          kbd.textContent = key;
          group.appendChild(kbd);
        }
        keys.appendChild(group);
      });
      const desc = document.createElement("dd");
      desc.textContent = action;
      list.append(keys, desc);
    }
    body.appendChild(list);

    const more = document.createElement("p");
    more.className = "modal-note";
    const link = document.createElement("a");
    link.href = "../";
    link.target = "_blank";
    link.rel = "noopener";
    link.textContent = "presentlib documentation";
    more.append(document.createTextNode("Guides and the full element reference are in the "), link, document.createTextNode("."));
    body.appendChild(more);

    this.footerButton(footer, "Close", close);
  }

  showAssetsModal(): void {
    const generation = this.store.getProjectGeneration();
    const state = this.store.getState();
    const assets = state.project.assets;
    const paths = Object.keys(assets).sort();

    const { body, footer, close } = this.createModalBase("Assets and fonts", () => {}, { count: paths.length });

    const fileInput = document.createElement("input");
    fileInput.type = "file";
    fileInput.multiple = true;
    fileInput.accept = "image/*,audio/*,video/*,.pptx,.potx,.glb,.vtt,.ttf,.otf,.js,.mjs,.csv,.json";
    fileInput.hidden = true;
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
          if (!isSupportedAssetPath(f.name)) {
            this.toast.show({ message: `Could not add "${f.name}": unsupported asset type`, type: "error" });
            continue;
          }
          const bytes = await readFileAsBytes(f, LIMITS.maxAssetBytes);
          if (!bytes) {
            const reason = f.size > LIMITS.maxAssetBytes
              ? `${f.name} exceeds 16 MiB per-asset limit`
              : `Could not read "${f.name}"`;
            this.toast.show({ message: reason, type: "error" });
          } else {
            try {
              if (!await addProjectAsset(this.store, this.client, generation, f.name, bytes)) return;
            } catch (err) {
              const reason = err instanceof Error ? err.message : String(err);
              this.toast.show({ message: `Could not add "${f.name}": ${reason}`, type: "error" });
              continue;
            }
          }
        }
      }
      close();
      this.showAssetsModal();
    });
    body.appendChild(fileInput);

    if (paths.length === 0) {
      const empty = document.createElement("p");
      empty.className = "modal-note";
      empty.textContent = "This project has no assets yet. Add images, media, PowerPoint templates or fonts here, or drop them onto the editor.";
      body.appendChild(empty);
    } else {
      const table = document.createElement("table");
      table.className = "output-table modal-table";

      const thead = document.createElement("thead");
      const headRow = document.createElement("tr");
      for (const heading of ["Path", "Size", ""]) {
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
        tdSize.className = "num";
        tdSize.textContent = sizeStr;

        const tdAction = document.createElement("td");
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "btn-text-danger remove-asset-btn";
        btn.setAttribute("data-path", p);
        btn.setAttribute("aria-label", `Remove ${p}`);
        btn.textContent = "Remove";
        btn.addEventListener("click", async () => {
          try {
            const removed = await this.store.runProjectMutation(async () => {
              if (this.store.getProjectGeneration() !== generation) return false;
              await this.client.removeAsset(p);
              const { project } = this.store.getState();
              const assets = { ...project.assets };
              delete assets[p];
              this.store.setState({ project: { ...project, assets, updatedAt: Date.now() } });
              return true;
            });
            if (removed) {
              close();
              this.showAssetsModal();
            }
          } catch (error) {
            this.toast.show({ message: `Could not remove "${p}": ${String(error)}`, type: "error" });
          }
        });
        tdAction.appendChild(btn);

        tr.append(tdPath, tdSize, tdAction);
        tbody.appendChild(tr);
      }
      table.appendChild(tbody);
      body.appendChild(table);
    }

    const addBtn = document.createElement("button");
    addBtn.type = "button";
    addBtn.className = "btn";
    addBtn.append(icon("plus", 14), document.createTextNode("Add assets"));
    addBtn.addEventListener("click", () => fileInput.click());
    footer.appendChild(addBtn);
    const spacer = document.createElement("span");
    spacer.className = "modal-footer-spacer";
    footer.appendChild(spacer);
    this.footerButton(footer, "Done", close, "btn-primary");
  }

  async exportPptx(): Promise<void> {
    await this.waitForProjectReplacement();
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
    const generation = this.store.getProjectGeneration();
    const name = file.name;
    const isZip = name.toLowerCase().endsWith(".zip");
    const isText = extensionOf(name) === "html" || extensionOf(name) === "htm";
    if (!isZip && !isText) {
      this.toast.show({ message: "Please select a .zip archive or .html/.htm file to import", type: "warning" });
      return;
    }
    const maxBytes = isZip ? ARCHIVE_LIMITS.maxTotalBytes : LIMITS.maxTextBytes;
    const bytes = await readFileAsBytes(file, maxBytes);
    if (!bytes) {
      const limit = isZip ? "64 MiB archive" : "2 MiB text file";
      const message = file.size > maxBytes ? `${name} exceeds the ${limit} limit` : `Could not read ${name}`;
      this.toast.show({ message, type: "error" });
      return;
    }

    if (isZip) {
      const result = importProjectZip(bytes);
      if ("error" in result) {
        this.toast.show({ message: `Import error: ${result.error}`, type: "error" });
        return;
      }
      this.showConfirm({
        title: "Import this project?",
        message: `Importing "${result.name}" replaces the current project.`,
        confirmLabel: "Import",
        onConfirm: () => void this.applyImportedProject(result),
      });
      return;
    }

    if (isText) {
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

      if (this.store.getProjectGeneration() !== generation) return;
      const project = this.store.getState().project;
      const entry = project.entry;
      const limitProblem = checkAddTextFile(project, project.entry, text);
      if (limitProblem) {
        this.toast.show({ message: limitProblem, type: "error" });
        return;
      }

      this.showConfirm({
        title: "Replace the entry file?",
        message: `The contents of ${entry} will be replaced with "${name}".`,
        confirmLabel: "Replace",
        onConfirm: () => void this.store.runProjectMutation(() => {
          const state = this.store.getState();
          if (this.store.getProjectGeneration() !== generation || state.project.entry !== entry) {
            this.toast.show({ message: "The project entry changed. Import the file again to replace it.", type: "warning" });
            return;
          }
          const currentLimitProblem = checkAddTextFile(state.project, entry, text);
          if (currentLimitProblem) {
            this.toast.show({ message: currentLimitProblem, type: "error" });
            return;
          }
          const nextFiles = { ...state.project.files, [entry]: text };
          const nextProject = { ...state.project, files: nextFiles, updatedAt: Date.now() };
          this.store.setState({ project: nextProject });
          this.toast.show({ message: `Imported ${name} into ${state.project.entry}`, type: "success" });
        }),
      });
      return;
    }

    this.toast.show({ message: "Please select a .zip archive or .html/.htm file to import", type: "warning" });
  }

  async waitForProjectReplacement(): Promise<void> {
    while (this.projectReplacement) await this.projectReplacement;
  }

  replaceProject(project: Project): Promise<boolean> {
    const replacement = this.store.runProjectMutation(() => this.applyProjectReplacement(project));
    this.projectReplacement = replacement;
    void replacement.then(() => {
      if (this.projectReplacement === replacement) this.projectReplacement = null;
    });
    return replacement;
  }

  private async applyProjectReplacement(project: Project): Promise<boolean> {
    try {
      await this.client.replaceAssets(project.assets);
    } catch (error) {
      this.toast.show({ message: `Could not load project assets: ${String(error)}`, type: "error" });
      return false;
    }
    this.store.installProject(project);
    return true;
  }

  private async applyImportedProject(project: Project): Promise<void> {
    if (await this.replaceProject(project)) {
      this.toast.show({ message: `Imported project "${project.name}"`, type: "success" });
    }
  }

  resetProject(): void {
    this.showConfirm({
      title: "Reset to the original?",
      message: "This puts back the example you started from, or the welcome deck, and discards your edits.",
      confirmLabel: "Reset",
      isDanger: true,
      onConfirm: async () => {
        const state = this.store.getState();
        let targetProject = defaultProject();
        if (state.project.exampleId) {
          const ex = examples.find((e) => e.id === state.project.exampleId);
          if (ex) {
            targetProject = projectFromExample(ex);
          }
        }
        if (await this.replaceProject(targetProject)) {
          this.toast.show({ message: "Project reset", type: "info" });
        }
      },
    });
  }
}
