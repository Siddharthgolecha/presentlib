import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Project } from "../../src/sdk/types";
import {
  LOCAL_STORAGE_ASSET_LIMIT,
  createAutosaver,
  createLocalStorageStore,
  createMemoryStore,
  createPersistence,
  deserializeProject,
  migrateRecord,
  serializeProject,
  type KeyValueStore,
} from "../../src/ui/lib/persistence";
import { SCHEMA_VERSION } from "../../src/ui/lib/project";

function sample(extra: Partial<Project> = {}): Project {
  return {
    name: "Demo",
    entry: "deck.html",
    files: { "deck.html": "<deck/>", "a.css": "x{}" },
    assets: { "img/a.png": new Uint8Array([1, 2, 3, 250]) },
    exampleId: "title-slide",
    updatedAt: 1234,
    ...extra,
  };
}

/** A store whose every operation rejects, like quota exceeded / blocked / closed. */
function failingStore(kind: KeyValueStore["kind"], message = "QuotaExceededError"): KeyValueStore {
  const boom = async (): Promise<never> => {
    throw new Error(message);
  };
  return { kind, supportsBinary: kind !== "localstorage", get: boom, set: boom, delete: boom };
}

/** Fake `Storage` backed by a Map, with optional quota. */
function fakeStorage(quota = Infinity): Storage {
  const m = new Map<string, string>();
  const size = (): number => [...m].reduce((n, [k, v]) => n + k.length + v.length, 0);
  return {
    get length() {
      return m.size;
    },
    clear: () => m.clear(),
    getItem: (k) => m.get(k) ?? null,
    key: (i) => [...m.keys()][i] ?? null,
    removeItem: (k) => void m.delete(k),
    setItem: (k, v) => {
      if (size() + k.length + v.length > quota) throw new DOMException("quota", "QuotaExceededError");
      m.set(k, v);
    },
  };
}

describe("persistence with an in-memory backend", () => {
  it("round-trips a project including binary assets", async () => {
    const p = createPersistence([async () => createMemoryStore()]);
    expect(await p.loadProject()).toBeNull();
    expect(await p.saveProject(sample())).toBe(true);
    const loaded = await p.loadProject();
    expect(loaded).toEqual(sample());
    expect(loaded!.assets["img/a.png"]).toBeInstanceOf(Uint8Array);
  });

  it("clearProject removes it, and meta values round-trip", async () => {
    const p = createPersistence([async () => createMemoryStore()]);
    await p.saveProject(sample());
    expect(await p.clearProject()).toBe(true);
    expect(await p.loadProject()).toBeNull();
    expect(await p.getMeta("theme")).toBeNull();
    expect(await p.setMeta("theme", "dark")).toBe(true);
    expect(await p.getMeta("theme")).toBe("dark");
  });

  it("returns null for corrupt or future-version records instead of throwing", async () => {
    const store = createMemoryStore();
    const p = createPersistence([async () => store]);
    await store.set("projects", "current", { schemaVersion: 1, name: 5 });
    expect(await p.loadProject()).toBeNull();
    await store.set("projects", "current", { ...serializeProject(sample(), true), schemaVersion: SCHEMA_VERSION + 1 });
    expect(await p.loadProject()).toBeNull();
    await store.set("projects", "current", "garbage");
    expect(await p.loadProject()).toBeNull();
  });

  it("rejects stored projects that violate project rules (e.g. traversal paths)", async () => {
    const store = createMemoryStore();
    const p = createPersistence([async () => store]);
    await store.set("projects", "current", { ...serializeProject(sample(), true), files: { "../x.html": "", "deck.html": "" } });
    expect(await p.loadProject()).toBeNull();
  });
});

describe("persistence fallback and never-throw", () => {
  it("falls back to the next backend when the first fails to open", async () => {
    const p = createPersistence([
      async () => {
        throw new Error("IndexedDB blocked");
      },
      async () => createMemoryStore(),
    ]);
    expect(await p.saveProject(sample())).toBe(true);
    expect(await p.loadProject()).toEqual(sample());
  });

  it("falls back when writes fail with quota exceeded", async () => {
    const good = createMemoryStore();
    const p = createPersistence([async () => failingStore("indexeddb"), async () => good]);
    expect(await p.saveProject(sample())).toBe(true);
    expect(p.backend()).toBe("memory");
    expect(await good.get("projects", "current")).toBeDefined();
    expect(await p.loadProject()).toEqual(sample());
  });

  it("never throws when every backend fails, even the factory list is hostile", async () => {
    const p = createPersistence([async () => failingStore("indexeddb"), async () => failingStore("localstorage"), async () => null]);
    // The built-in memory store is always the last resort, so saving still succeeds in memory.
    expect(await p.saveProject(sample())).toBe(true);
    expect(p.backend()).toBe("memory");
    expect(await p.loadProject()).toEqual(sample());
    expect(await p.clearProject()).toBe(false); // failing stores reject deletes; reported, not thrown
    expect(await p.setMeta("k", "v")).toBe(true);
  });

  it("reports false/null (not exceptions) for unserialisable input", async () => {
    const p = createPersistence([async () => createMemoryStore()]);
    const circular = sample();
    (circular as unknown as { self: unknown }).self = circular;
    await expect(p.saveProject(circular)).resolves.toBeTypeOf("boolean");
    await expect(p.saveProject(null as unknown as Project)).resolves.toBe(false);
    await expect(p.loadProject()).resolves.toBeDefined();
  });

  it("prefers the first working backend and removes stale copies from the others", async () => {
    const first = createMemoryStore();
    const second = createMemoryStore();
    await second.set("projects", "current", serializeProject(sample({ name: "old" }), true));
    const p = createPersistence([async () => ({ ...first, kind: "indexeddb" as const }), async () => second]);
    expect(await p.saveProject(sample({ name: "new" }))).toBe(true);
    expect(await second.get("projects", "current")).toBeUndefined();
    expect((await p.loadProject())!.name).toBe("new");
  });

  it("a failing read falls through to the next backend", async () => {
    const good = createMemoryStore();
    await good.set("projects", "current", serializeProject(sample(), true));
    const p = createPersistence([async () => failingStore("indexeddb"), async () => good]);
    expect(await p.loadProject()).toEqual(sample());
  });
});

describe("localStorage fallback", () => {
  it("is unavailable when storage throws on write", () => {
    const s = fakeStorage(0);
    expect(createLocalStorageStore(s)).toBeNull();
    expect(createLocalStorageStore(undefined)).toBeNull();
  });

  it("stores text files and small assets as base64", async () => {
    const storage = fakeStorage();
    const p = createPersistence([async () => createLocalStorageStore(storage)]);
    expect(await p.saveProject(sample())).toBe(true);
    expect(p.backend()).toBe("localstorage");
    const raw = [...Array(storage.length).keys()].map((i) => storage.key(i)!);
    expect(raw.some((k) => k.includes("projects:current"))).toBe(true);
    const loaded = await p.loadProject();
    expect(loaded).toEqual(sample());
  });

  it("drops assets whose base64 exceeds 1 MiB but keeps the text", () => {
    const big = new Uint8Array(Math.ceil(LOCAL_STORAGE_ASSET_LIMIT * 0.75) + 10);
    const stored = serializeProject(sample({ assets: { "big.png": big, "small.png": new Uint8Array(10) } }), false);
    expect(stored.assets).toBeUndefined();
    expect(Object.keys(stored.assetsBase64!)).toEqual(["small.png"]);
    expect(stored.files["deck.html"]).toBe("<deck/>");
    const back = deserializeProject(JSON.parse(JSON.stringify(stored)));
    expect(back!.assets["big.png"]).toBeUndefined();
    expect(back!.assets["small.png"]!.length).toBe(10);
  });

  it("falls through to memory when localStorage quota is exceeded after opening", async () => {
    const storage = fakeStorage(600); // enough for the probe, not for the project
    const p = createPersistence([async () => createLocalStorageStore(storage)]);
    const bigText = sample({ files: { "deck.html": "x".repeat(2000) } });
    expect(await p.saveProject(bigText)).toBe(true);
    expect(p.backend()).toBe("memory");
    expect(await p.loadProject()).toEqual(bigText);
  });
});

describe("schema versioning", () => {
  it("keeps text and unrelated assets when upgrading a saved path collision", () => {
    const project = sample();
    const stored = serializeProject({ ...project, assets: { ...project.assets, "deck.html": Uint8Array.of(1) } }, true);
    expect(deserializeProject(stored)).toEqual(project);
  });
  it("adds the current schemaVersion to records without one", () => {
    const { schemaVersion: _drop, ...legacy } = serializeProject(sample(), true);
    expect(migrateRecord(legacy)!.schemaVersion).toBe(SCHEMA_VERSION);
    expect(deserializeProject(legacy)).toEqual(sample());
  });

  it("refuses records from the future and non-objects", () => {
    expect(migrateRecord({ schemaVersion: SCHEMA_VERSION + 1 })).toBeNull();
    expect(migrateRecord(null)).toBeNull();
    expect(migrateRecord("x")).toBeNull();
  });

  it("writes the schemaVersion", () => {
    expect(serializeProject(sample(), true).schemaVersion).toBe(SCHEMA_VERSION);
  });
});

describe("createAutosaver", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("debounces: only the last value within the window is saved", async () => {
    const save = vi.fn();
    const a = createAutosaver<number>(save, 500);
    a.schedule(1);
    await vi.advanceTimersByTimeAsync(300);
    a.schedule(2);
    await vi.advanceTimersByTimeAsync(300);
    expect(save).not.toHaveBeenCalled();
    expect(a.pending).toBe(true);
    await vi.advanceTimersByTimeAsync(300);
    expect(save).toHaveBeenCalledTimes(1);
    expect(save).toHaveBeenCalledWith(2);
    expect(a.pending).toBe(false);
  });

  it("flush saves immediately and cancel drops pending work", async () => {
    const save = vi.fn();
    const a = createAutosaver<string>(save, 1000);
    a.schedule("x");
    await a.flush();
    expect(save).toHaveBeenCalledWith("x");
    a.schedule("y");
    a.cancel();
    await vi.advanceTimersByTimeAsync(2000);
    expect(save).toHaveBeenCalledTimes(1);
    await a.flush();
    expect(save).toHaveBeenCalledTimes(1);
  });

  it("swallows errors from save (sync and async) and keeps working", async () => {
    const save = vi
      .fn()
      .mockImplementationOnce(() => {
        throw new Error("sync");
      })
      .mockImplementationOnce(() => Promise.reject(new Error("async")))
      .mockImplementation(() => undefined);
    const a = createAutosaver<number>(save, 10);
    a.schedule(1);
    await vi.advanceTimersByTimeAsync(20);
    a.schedule(2);
    await vi.advanceTimersByTimeAsync(20);
    a.schedule(3);
    await vi.advanceTimersByTimeAsync(20);
    expect(save).toHaveBeenCalledTimes(3);
  });

  it("serialises overlapping saves", async () => {
    const order: string[] = [];
    let release!: () => void;
    const gate = new Promise<void>((r) => (release = r));
    const save = vi.fn(async (v: number) => {
      order.push(`start${v}`);
      if (v === 1) await gate;
      order.push(`end${v}`);
    });
    const a = createAutosaver<number>(save, 10);
    a.schedule(1);
    await vi.advanceTimersByTimeAsync(20);
    a.schedule(2);
    await vi.advanceTimersByTimeAsync(20);
    expect(order).toEqual(["start1"]);
    release();
    await a.flush();
    expect(order).toEqual(["start1", "end1", "start2", "end2"]);
  });
});
