// Project export/import as a .zip (fflate). Import treats the archive as hostile: every limit is checked
// against the central-directory `originalSize` BEFORE anything is inflated, and the inflated size is
// verified afterwards.

import { strFromU8, strToU8, unzipSync, zipSync, type Zippable } from "fflate";
import type { Project } from "../../sdk/types";
import { SCHEMA_VERSION, LIMITS, MANIFEST_PATH, checkProjectPath, isTextPath, normalizeAssetPath, validateProject } from "./project";

export const ARCHIVE_LIMITS = {
  maxEntries: 512,
  maxTextFileBytes: 2 * 1024 * 1024,
  maxAssetBytes: 16 * 1024 * 1024,
  maxTotalBytes: 64 * 1024 * 1024,
  maxManifestBytes: 64 * 1024,
} as const;

export const MANIFEST_FORMAT = "presentlib-playground-project";

export interface ProjectManifest {
  format: typeof MANIFEST_FORMAT;
  schemaVersion: number;
  name: string;
  entry: string;
  exampleId: string | null;
}

/** Extensions whose payload is already compressed; stored instead of deflated. */
const INCOMPRESSIBLE = new Set(["png", "jpg", "jpeg", "gif", "webp", "woff", "woff2", "zip", "mp4", "webm"]);
const FIXED_MTIME = new Date(2000, 0, 1, 0, 0, 0);

export function exportProjectZip(p: Project): Uint8Array {
  const zippable: Zippable = {};
  const manifest: ProjectManifest = {
    format: MANIFEST_FORMAT,
    schemaVersion: SCHEMA_VERSION,
    name: p.name,
    entry: p.entry,
    exampleId: p.exampleId,
  };
  zippable[MANIFEST_PATH] = [strToU8(`${JSON.stringify(manifest, null, 2)}\n`), { level: 6, mtime: FIXED_MTIME }];
  for (const path of Object.keys(p.files).sort()) {
    if (path === MANIFEST_PATH) {
      throw new Error(`"${MANIFEST_PATH}" is reserved and cannot be a project file`);
    }
    zippable[path] = [strToU8(p.files[path]!), { level: 6, mtime: FIXED_MTIME }];
  }
  for (const path of Object.keys(p.assets).sort()) {
    if (path === MANIFEST_PATH || path in zippable) {
      throw new Error(`Asset path "${path}" collides with another project file`);
    }
    const ext = path.slice(path.lastIndexOf(".") + 1).toLowerCase();
    zippable[path] = [p.assets[path]!, { level: INCOMPRESSIBLE.has(ext) ? 0 : 6, mtime: FIXED_MTIME }];
  }
  return zipSync(zippable);
}

interface Accepted {
  raw: string;
  path: string;
  size: number;
  text: boolean;
}

/** Unix st_mode file-type bits are the top 16 bits of the external attributes when created on Unix/macOS. */
function unixMode(os: number, attrs: number): number | null {
  // fflate does not expose `os`; zips from Unix/macOS carry st_mode in the high half. Windows zips have 0 there.
  void os;
  const mode = (attrs >>> 16) & 0xffff;
  return mode === 0 ? null : mode;
}

function junk(name: string): boolean {
  return name.startsWith("__MACOSX/") || name.endsWith("/.DS_Store") || name === ".DS_Store";
}

export function importProjectZip(bytes: Uint8Array): Project | { error: string } {
  if (!(bytes instanceof Uint8Array) || bytes.length < 22) {
    return { error: "This file is not a valid .zip archive." };
  }
  if (bytes.length > ARCHIVE_LIMITS.maxTotalBytes) {
    return { error: "This archive is larger than 64 MiB." };
  }

  let error: string | null = null;
  const fail = (msg: string): false => {
    error ??= msg;
    return false;
  };

  const accepted = new Map<string, Accepted>(); // by raw name
  const seenPaths = new Set<string>();
  let entries = 0;
  let total = 0;
  let manifestName: string | null = null;

  let extracted: Record<string, Uint8Array>;
  try {
    extracted = unzipSync(bytes, {
      filter(info) {
        if (error !== null) {
          return false;
        }
        if (++entries > ARCHIVE_LIMITS.maxEntries) {
          return fail(`This archive has more than ${ARCHIVE_LIMITS.maxEntries} entries.`);
        }
        const name = info.name;
        const mode = unixMode(3, info.attrs);
        const fileType = mode === null ? null : mode & 0o170000;

        if (name.endsWith("/")) {
          // Directory entry: harmless when empty, an oddity otherwise.
          if (info.originalSize !== 0) {
            return fail(`Archive entry "${shown(name)}" is a directory with data.`);
          }
          return false;
        }
        if (junk(name)) {
          return false;
        }
        if (fileType === 0o120000) {
          return fail(`Archive entry "${shown(name)}" is a symbolic link, which is not allowed.`);
        }
        if (fileType !== null && fileType !== 0o100000) {
          return fail(`Archive entry "${shown(name)}" is not a regular file.`);
        }
        if (info.compression !== 0 && info.compression !== 8) {
          return fail(`Archive entry "${shown(name)}" uses an unsupported compression method.`);
        }

        // Path rules: reject traversal/absolute outright, then normalise and reject duplicates.
        const slashed = name.replace(/\\/g, "/");
        if (slashed.split("/").includes("..")) {
          return fail(`Archive entry "${shown(name)}" tries to leave the project folder.`);
        }
        const path = normalizeAssetPath(name);
        if (path === null) {
          return fail(`Archive entry "${shown(name)}" has an invalid path.`);
        }
        if (seenPaths.has(path)) {
          return fail(`Archive contains the path "${shown(path)}" more than once.`);
        }
        seenPaths.add(path);

        const isManifest = path === MANIFEST_PATH;
        const text = isManifest || isTextPath(path);
        const cap = isManifest
          ? ARCHIVE_LIMITS.maxManifestBytes
          : text
            ? ARCHIVE_LIMITS.maxTextFileBytes
            : ARCHIVE_LIMITS.maxAssetBytes;
        if (info.originalSize > cap) {
          return fail(
            `"${shown(path)}" is larger than ${cap / (1024 * 1024) >= 1 ? `${cap / (1024 * 1024)} MiB` : `${cap / 1024} KiB`}.`,
          );
        }
        total += info.originalSize;
        if (total > ARCHIVE_LIMITS.maxTotalBytes) {
          return fail("This archive expands to more than 64 MiB.");
        }
        if (!isManifest) {
          const problem = checkProjectPath(path);
          if (problem) {
            return fail(`Archive entry rejected: ${problem}.`);
          }
        } else {
          manifestName = name;
        }
        accepted.set(name, { raw: name, path, size: info.originalSize, text });
        return true;
      },
    });
  } catch {
    return { error: error ?? "This file is not a valid or complete .zip archive." };
  }
  if (error !== null) {
    return { error };
  }

  const files: Record<string, string> = {};
  const assets: Record<string, Uint8Array> = {};
  let manifestBytes: Uint8Array | null = null;
  const decoder = new TextDecoder("utf-8", { fatal: true });
  for (const [name, data] of Object.entries(extracted)) {
    const meta = accepted.get(name);
    if (!meta) {
      continue; // cannot happen (filtered), but never trust
    }
    if (data.length !== meta.size) {
      return { error: `Archive entry "${shown(meta.path)}" does not match its declared size.` };
    }
    if (name === manifestName) {
      manifestBytes = data;
    } else if (meta.text) {
      try {
        files[meta.path] = decoder.decode(data);
      } catch {
        return { error: `"${shown(meta.path)}" is not valid UTF-8 text.` };
      }
    } else {
      assets[meta.path] = data;
    }
  }

  let name = "Imported project";
  let entry: string | null = null;
  let exampleId: string | null = null;
  if (manifestBytes !== null) {
    let m: unknown;
    try {
      m = JSON.parse(strFromU8(manifestBytes));
    } catch {
      return { error: "The archive's project.json is not valid JSON." };
    }
    if (typeof m !== "object" || m === null || Array.isArray(m)) {
      return { error: "The archive's project.json is not valid." };
    }
    const man = m as Record<string, unknown>;
    if (typeof man.schemaVersion === "number" && man.schemaVersion > SCHEMA_VERSION) {
      return { error: "This archive was created by a newer version of the playground." };
    }
    if (typeof man.name === "string" && man.name.length <= 200) {
      name = man.name;
    }
    if (typeof man.entry === "string") {
      entry = normalizeAssetPath(man.entry);
    }
    if (typeof man.exampleId === "string" && man.exampleId.length <= 200) {
      exampleId = man.exampleId;
    }
  }
  if (entry === null || !Object.prototype.hasOwnProperty.call(files, entry)) {
    entry = Object.prototype.hasOwnProperty.call(files, "deck.html")
      ? "deck.html"
      : (Object.keys(files)
          .sort()
          .find((p) => /\.html?$/i.test(p)) ?? null);
  }
  if (entry === null) {
    return { error: "The archive does not contain an HTML file to use as the deck." };
  }

  const checked = validateProject({ name, entry, files, assets, exampleId, updatedAt: Date.now() });
  if (!checked.ok) {
    return { error: checked.error };
  }
  return checked.project;
}

function shown(s: string): string {
  return s.length > 80 ? `${s.slice(0, 80)}…` : s.replace(/[\u0000-\u001f]/g, "?");
}

// Re-exported for callers that want the same caps in messages.
export { LIMITS };
