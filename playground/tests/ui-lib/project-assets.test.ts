import { describe, expect, it, vi } from "vitest";
import type { PresentlibClient } from "../../src/sdk/client";
import { addProjectAsset } from "../../src/ui/lib/project-assets";
import { defaultProject, LIMITS } from "../../src/ui/lib/project";
import { AppStore, createInitialState } from "../../src/ui/state";

describe("project asset mutations", () => {
  it("checks the budget after the previous upload commits", async () => {
    const project = defaultProject();
    const bytes = Uint8Array.of(1);
    project.assets = Object.fromEntries(Array.from({ length: LIMITS.maxAssets - 1 }, (_, index) => [`asset-${index}.png`, bytes]));
    const store = new AppStore(createInitialState(project));
    let finishRegistration!: () => void;
    const registered = new Promise<void>((resolve) => { finishRegistration = resolve; });
    const addAsset = vi.fn(() => registered);
    const client = { addAsset } as unknown as PresentlibClient;
    const generation = store.getProjectGeneration();

    const first = addProjectAsset(store, client, generation, "first.png", bytes);
    const second = addProjectAsset(store, client, generation, "second.png", bytes);
    const rejected = expect(second).rejects.toThrow("Too many assets");
    finishRegistration();
    await first;
    await rejected;
    expect(addAsset).toHaveBeenCalledExactlyOnceWith("first.png", bytes);
    expect(Object.keys(store.getState().project.assets)).toHaveLength(LIMITS.maxAssets);
  });

  it("discards uploads from an earlier project and continues after rejection", async () => {
    const store = new AppStore();
    const bytes = Uint8Array.of(1);
    const generation = store.getProjectGeneration();
    const addAsset = vi.fn().mockRejectedValueOnce(new Error("Registration rejected")).mockResolvedValue(undefined);
    const client = { addAsset } as unknown as PresentlibClient;

    await store.runProjectMutation(() => store.installProject(defaultProject()));
    await expect(addProjectAsset(store, client, generation, "stale.png", bytes)).resolves.toBeNull();
    const active = store.getProjectGeneration();
    await expect(addProjectAsset(store, client, active, "rejected.png", bytes)).rejects.toThrow("Registration rejected");
    await expect(addProjectAsset(store, client, active, "current.png", bytes)).resolves.toEqual([]);
    expect(addAsset.mock.calls.map(([path]) => path)).toEqual(["rejected.png", "current.png"]);
    expect(store.getState().project.assets["current.png"]).toBe(bytes);
  });
});
