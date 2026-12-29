import { describe, expect, it, vi } from "vitest";
import { AppStore } from "../../src/ui/state";
import type { PresentlibClient } from "../../src/sdk/client";
import { DialogManager } from "../../src/ui/dialogs";
import type { ToastManager } from "../../src/ui/toast";
import { ARCHIVE_LIMITS } from "../../src/ui/lib/archive";
import { LIMITS, defaultProject } from "../../src/ui/lib/project";

function managerWithToast() {
  const toast = { show: vi.fn() } as unknown as ToastManager;
  const store = new AppStore();
  const setState = vi.spyOn(store, "setState");
  const manager = new DialogManager(store, {} as PresentlibClient, toast);
  return { manager, toast, store, setState };
}

function textFile(name: string, text: string): File {
  const bytes = new TextEncoder().encode(text);
  const contents = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  return { name, size: bytes.byteLength, arrayBuffer: async () => contents } as unknown as File;
}

describe("dialog file imports", () => {
  it.each(["program.exe", "metrics.csv"])("rejects unsupported type %s before reading it", async (name) => {
    const { manager, toast } = managerWithToast();
    const arrayBuffer = vi.fn(async () => new ArrayBuffer(1));
    const file = { name, size: 1, arrayBuffer } as unknown as File;

    await manager.importFile(file);

    expect(arrayBuffer).not.toHaveBeenCalled();
    expect(toast.show).toHaveBeenCalledWith(expect.objectContaining({ type: "warning" }));
  });

  it("rejects an oversized zip before reading it", async () => {
    const { manager, toast } = managerWithToast();
    const arrayBuffer = vi.fn(async () => new ArrayBuffer(1));
    const file = {
      name: "project.zip",
      size: ARCHIVE_LIMITS.maxTotalBytes + 1,
      arrayBuffer,
    } as unknown as File;

    await manager.importFile(file);

    expect(arrayBuffer).not.toHaveBeenCalled();
    expect(toast.show).toHaveBeenCalledWith(expect.objectContaining({
      type: "error",
      message: expect.stringContaining("64 MiB archive"),
    }));
  });

  it("checks aggregate text limits when replacing the entry, including at confirmation", async () => {
    const { manager, setState, store, toast } = managerWithToast();
    const project = store.getState().project;
    const entry = project.entry;
    const oldText = project.files[entry]!;
    const replacement = "r".repeat(oldText.length);
    project.files["styles.css"] = "s".repeat(LIMITS.maxTextBytes - oldText.length - 3);
    let confirm: (() => void) | undefined;
    manager.showConfirm = ({ onConfirm }) => { confirm = onConfirm; };

    await manager.importFile(textFile("replacement.html", replacement));
    expect(confirm).toBeTypeOf("function");

    // A project edit while the confirmation is open must be included in the final check.
    project.files["styles.css"] += "extra";
    confirm!();
    await store.runProjectMutation(() => undefined);
    expect(setState).not.toHaveBeenCalled();
    expect(toast.show).toHaveBeenCalledWith(expect.objectContaining({ type: "error" }));

    project.files["styles.css"] = "s".repeat(LIMITS.maxTextBytes - oldText.length);
    await manager.importFile(textFile("replacement.html", replacement));
    expect(confirm).toBeTypeOf("function");
    confirm!();
    await store.runProjectMutation(() => undefined);
    expect(store.getState().project.files[entry]).toBe(replacement);
    expect(setState).toHaveBeenCalledTimes(1);
  });

  it("does not apply an entry confirmation to a replacement project", async () => {
    const { manager, store, toast } = managerWithToast();
    let confirm: (() => void) | undefined;
    manager.showConfirm = ({ onConfirm }) => { confirm = onConfirm; };
    await manager.importFile(textFile("replacement.html", "New text"));

    const replacement = defaultProject();
    store.installProject(replacement);
    confirm!();
    await store.runProjectMutation(() => undefined);

    expect(store.getState().project).toBe(replacement);
    expect(toast.show).toHaveBeenCalledWith(expect.objectContaining({ type: "warning" }));
  });
});
