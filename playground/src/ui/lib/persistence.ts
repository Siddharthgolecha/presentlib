// Persistence: IndexedDB -> localStorage -> memory, behind a small `KeyValueStore` interface.
// Every exported function resolves (never rejects/throws); failures are reported as false/null.

import type { Project } from "../../sdk/types";
import { base64ToBytes, bytesToBase64 } from "./encoding";
import { SCHEMA_VERSION, checkProjectPath, validateProject } from "./project";

export const DB_NAME = "presentlib-playground";
export const PROJECT_STORE = "projects";
export const META_STORE = "meta";
export const PROJECT_KEY = "current";
export const LOCAL_STORAGE_PREFIX = "presentlib-playground:";
/** Base64 assets above this are not written to localStorage. */
export const LOCAL_STORAGE_ASSET_LIMIT = 1024 * 1024;

export type StoreName = typeof PROJECT_STORE | typeof META_STORE;

/** Minimal async storage. Implementations may reject; callers in this module always catch. */
export interface KeyValueStore {
  readonly kind: "indexeddb" | "localstorage" | "memory";
  /** True when values may contain `Uint8Array`s (structured clone). */
  readonly supportsBinary: boolean;
  get(store: StoreName, key: string): Promise<unknown>;
  set(store: StoreName, key: string, value: unknown): Promise<void>;
  delete(store: StoreName, key: string): Promise<void>;
}

/* ---------------------------------------------------------------------------------------------- */
/* Backends                                                                                        */
/* ---------------------------------------------------------------------------------------------- */

export function createMemoryStore(): KeyValueStore {
  const data = new Map<string, unknown>();
  return {
    kind: "memory",
    supportsBinary: true,
    async get(store, key) {
      return data.get(`${store}/${key}`);
    },
    async set(store, key, value) {
      data.set(`${store}/${key}`, value);
    },
    async delete(store, key) {
      data.delete(`${store}/${key}`);
    },
  };
}

function req<T>(r: IDBRequest<T>): Promise<T> {
  return new Promise((resolve, reject) => {
    r.onsuccess = () => resolve(r.result);
    r.onerror = () => reject(r.error ?? new Error("IndexedDB request failed"));
  });
}

function txDone(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error("IndexedDB transaction failed"));
    tx.onabort = () => reject(tx.error ?? new Error("IndexedDB transaction aborted"));
  });
}

/** Opens the database; rejects when IndexedDB is missing, blocked or errors. */
export function createIndexedDbStore(idb: IDBFactory | undefined = globalThis.indexedDB): Promise<KeyValueStore> {
  return new Promise((resolve, reject) => {
    if (!idb) {
      reject(new Error("IndexedDB unavailable"));
      return;
    }
    let open: IDBOpenDBRequest;
    try {
      open = idb.open(DB_NAME, 1);
    } catch (e) {
      reject(e);
      return;
    }
    open.onupgradeneeded = () => {
      const db = open.result;
      for (const name of [PROJECT_STORE, META_STORE]) {
        if (!db.objectStoreNames.contains(name)) {
          db.createObjectStore(name);
        }
      }
    };
    open.onblocked = () => reject(new Error("IndexedDB blocked"));
    open.onerror = () => reject(open.error ?? new Error("IndexedDB open failed"));
    open.onsuccess = () => {
      const db = open.result;
      db.onversionchange = () => db.close();
      resolve({
        kind: "indexeddb",
        supportsBinary: true,
        async get(store, key) {
          const tx = db.transaction(store, "readonly");
          return req(tx.objectStore(store).get(key));
        },
        async set(store, key, value) {
          const tx = db.transaction(store, "readwrite");
          tx.objectStore(store).put(value, key);
          await txDone(tx);
        },
        async delete(store, key) {
          const tx = db.transaction(store, "readwrite");
          tx.objectStore(store).delete(key);
          await txDone(tx);
        },
      });
    };
  });
}

/** localStorage-backed store; values are JSON, so it does NOT support binary. */
export function createLocalStorageStore(storage: Storage | undefined): KeyValueStore | null {
  if (!storage) {
    return null;
  }
  try {
    const probe = `${LOCAL_STORAGE_PREFIX}probe`;
    storage.setItem(probe, "1");
    storage.removeItem(probe);
  } catch {
    return null;
  }
  const k = (store: StoreName, key: string): string => `${LOCAL_STORAGE_PREFIX}${store}:${key}`;
  return {
    kind: "localstorage",
    supportsBinary: false,
    async get(store, key) {
      const raw = storage.getItem(k(store, key));
      return raw === null ? undefined : JSON.parse(raw);
    },
    async set(store, key, value) {
      storage.setItem(k(store, key), JSON.stringify(value));
    },
    async delete(store, key) {
      storage.removeItem(k(store, key));
    },
  };
}

function safeLocalStorage(): Storage | undefined {
  try {
    return globalThis.localStorage;
  } catch {
    return undefined; // access can throw (blocked cookies / sandboxed iframe)
  }
}

/* ---------------------------------------------------------------------------------------------- */
/* Serialisation                                                                                   */
/* ---------------------------------------------------------------------------------------------- */

export interface StoredProject {
  schemaVersion: number;
  name: string;
  entry: string;
  files: Record<string, string>;
  /** Native bytes (IndexedDB / memory). */
  assets?: Record<string, Uint8Array>;
  /** Base64 assets (localStorage fallback). */
  assetsBase64?: Record<string, string>;
  exampleId: string | null;
  updatedAt: number;
}

export function serializeProject(p: Project, binary: boolean): StoredProject {
  const base: StoredProject = {
    schemaVersion: SCHEMA_VERSION,
    name: p.name,
    entry: p.entry,
    files: { ...p.files },
    exampleId: p.exampleId,
    updatedAt: p.updatedAt,
  };
  if (binary) {
    base.assets = { ...p.assets };
  } else {
    const encoded: Record<string, string> = {};
    for (const [path, bytes] of Object.entries(p.assets)) {
      if (bytes.length <= LOCAL_STORAGE_ASSET_LIMIT * 0.75) {
        const b64 = bytesToBase64(bytes);
        if (b64.length <= LOCAL_STORAGE_ASSET_LIMIT) {
          encoded[path] = b64;
        }
      }
    }
    base.assetsBase64 = encoded;
  }
  return base;
}

/**
 * Migration hook: upgrade a stored record of an older `schemaVersion` to the current shape. Returns
 * `null` for records from the future or that cannot be understood.
 */
export function migrateRecord(raw: unknown): StoredProject | null {
  if (typeof raw !== "object" || raw === null) {
    return null;
  }
  const rec = raw as Record<string, unknown>;
  const version = typeof rec.schemaVersion === "number" ? rec.schemaVersion : 0;
  if (version > SCHEMA_VERSION) {
    return null;
  }
  // v0 (no schemaVersion) had the same shape; add real migrations here as `if (version < N)` steps.
  return { ...(rec as unknown as StoredProject), schemaVersion: SCHEMA_VERSION };
}

export function deserializeProject(raw: unknown): Project | null {
  const rec = migrateRecord(raw);
  if (!rec) {
    return null;
  }
  const assets: Record<string, Uint8Array> = Object.create(null) as Record<string, Uint8Array>;
  if (rec.assets && typeof rec.assets === "object") {
    for (const [path, bytes] of Object.entries(rec.assets as Record<string, unknown>)) {
      if (checkProjectPath(path) !== null) {
        continue;
      }
      if (bytes instanceof Uint8Array) {
        assets[path] = bytes;
      } else if (bytes instanceof ArrayBuffer) {
        assets[path] = new Uint8Array(bytes);
      }
    }
  }
  if (rec.assetsBase64 && typeof rec.assetsBase64 === "object") {
    for (const [path, b64] of Object.entries(rec.assetsBase64 as Record<string, unknown>)) {
      if (checkProjectPath(path) !== null) {
        continue;
      }
      const bytes = typeof b64 === "string" ? base64ToBytes(b64) : null;
      if (bytes) {
        assets[path] = bytes;
      }
    }
  }
  if (rec.files && typeof rec.files === "object") {
    for (const path of Object.keys(rec.files)) delete assets[path];
  }
  const checked = validateProject({
    name: rec.name,
    entry: rec.entry,
    files: rec.files,
    assets,
    exampleId: rec.exampleId ?? null,
    updatedAt: rec.updatedAt,
  });
  return checked.ok ? checked.project : null;
}

/* ---------------------------------------------------------------------------------------------- */
/* Persistence facade                                                                              */
/* ---------------------------------------------------------------------------------------------- */

export interface Persistence {
  /** Which backend is currently serving requests. */
  readonly backend: () => KeyValueStore["kind"];
  saveProject(p: Project): Promise<boolean>;
  loadProject(): Promise<Project | null>;
  clearProject(): Promise<boolean>;
  getMeta(key: string): Promise<string | null>;
  setMeta(key: string, value: string): Promise<boolean>;
}

/**
 * Build a persistence facade over an ordered list of backends. A write falls through to the next
 * backend when one fails; reads try each backend in order. Never throws.
 */
export function createPersistence(backends: Array<() => Promise<KeyValueStore | null>>): Persistence {
  const memory = createMemoryStore();
  let resolved: KeyValueStore[] | null = null;
  let resolving: Promise<KeyValueStore[]> | null = null;

  async function stores(): Promise<KeyValueStore[]> {
    if (resolved) {
      return resolved;
    }
    resolving ??= (async () => {
      const list: KeyValueStore[] = [];
      for (const make of backends) {
        try {
          const s = await make();
          if (s) {
            list.push(s);
          }
        } catch {
          // unavailable: try the next backend
        }
      }
      list.push(memory);
      resolved = list;
      return list;
    })();
    return resolving;
  }

  let active: KeyValueStore["kind"] = "memory";

  async function writeThrough(op: (s: KeyValueStore) => Promise<void>): Promise<boolean> {
    const list = await stores();
    for (const s of list) {
      try {
        await op(s);
        active = s.kind;
        return true;
      } catch {
        // quota exceeded, blocked, closed connection, ...: fall through
      }
    }
    return false;
  }

  return {
    backend: () => active,
    async saveProject(p) {
      try {
        const list = await stores();
        let written: KeyValueStore | null = null;
        for (const s of list) {
          try {
            await s.set(PROJECT_STORE, PROJECT_KEY, serializeProject(p, s.supportsBinary));
            written = s;
            break;
          } catch {
            // quota exceeded, blocked, closed connection, ...: fall through to the next backend
          }
        }
        if (!written) {
          return false;
        }
        active = written.kind;
        // Best effort: drop copies in other backends so a later load cannot resurrect an older project.
        for (const s of list) {
          if (s !== written) {
            try {
              await s.delete(PROJECT_STORE, PROJECT_KEY);
            } catch {
              // ignore
            }
          }
        }
        return true;
      } catch {
        return false;
      }
    },
    async loadProject() {
      try {
        for (const s of await stores()) {
          try {
            const raw = await s.get(PROJECT_STORE, PROJECT_KEY);
            if (raw !== undefined && raw !== null) {
              const project = deserializeProject(raw);
              if (project) {
                active = s.kind;
                return project;
              }
            }
          } catch {
            // corrupt or unreadable: try the next backend
          }
        }
      } catch {
        // ignore
      }
      return null;
    },
    async clearProject() {
      let all = true;
      try {
        for (const s of await stores()) {
          try {
            await s.delete(PROJECT_STORE, PROJECT_KEY);
          } catch {
            all = false;
          }
        }
      } catch {
        return false;
      }
      return all;
    },
    async getMeta(key) {
      try {
        for (const s of await stores()) {
          try {
            const v = await s.get(META_STORE, key);
            if (typeof v === "string") {
              return v;
            }
          } catch {
            // try next
          }
        }
      } catch {
        // ignore
      }
      return null;
    },
    async setMeta(key, value) {
      try {
        return await writeThrough((s) => s.set(META_STORE, key, value));
      } catch {
        return false;
      }
    },
  };
}

/** The default facade used by the app: IndexedDB, then localStorage, then memory. */
export function createDefaultPersistence(): Persistence {
  return createPersistence([() => createIndexedDbStore(), async () => createLocalStorageStore(safeLocalStorage())]);
}

let shared: Persistence | null = null;
function persistence(): Persistence {
  shared ??= createDefaultPersistence();
  return shared;
}

export async function saveProject(p: Project): Promise<void> {
  await persistence().saveProject(p);
}

export async function loadProject(): Promise<Project | null> {
  return persistence().loadProject();
}

export async function clearProject(): Promise<void> {
  await persistence().clearProject();
}

export function loadMeta(key: string): Promise<string | null> {
  return persistence().getMeta(key);
}

export async function saveMeta(key: string, value: string): Promise<boolean> {
  return persistence().setMeta(key, value);
}

/* ---------------------------------------------------------------------------------------------- */
/* Autosave                                                                                        */
/* ---------------------------------------------------------------------------------------------- */

export interface Autosaver<T> {
  /** Schedule a save of `value`; later calls within `ms` replace earlier ones. */
  schedule(value: T): void;
  /** Save any pending value now. Resolves after the save completes (never rejects). */
  flush(): Promise<void>;
  /** Drop any pending value. */
  cancel(): void;
  readonly pending: boolean;
}

export function createAutosaver<T>(save: (value: T) => unknown, ms: number): Autosaver<T> {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let has = false;
  let latest: T;
  let inflight: Promise<void> = Promise.resolve();

  const run = (): Promise<void> => {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    if (!has) {
      return inflight;
    }
    has = false;
    const value = latest;
    inflight = inflight.then(async () => {
      try {
        await save(value);
      } catch {
        // never throws
      }
    });
    return inflight;
  };

  return {
    schedule(value) {
      latest = value;
      has = true;
      if (timer !== null) {
        clearTimeout(timer);
      }
      timer = setTimeout(() => {
        timer = null;
        void run();
      }, ms);
    },
    flush: run,
    cancel() {
      if (timer !== null) {
        clearTimeout(timer);
        timer = null;
      }
      has = false;
    },
    get pending() {
      return has;
    },
  };
}
