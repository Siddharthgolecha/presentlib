// Project export/import as a .zip (fflate). Import treats the archive as hostile: every limit is checked
// against the central-directory `originalSize` BEFORE anything is inflated, and the inflated size is
// verified afterwards.

import { strFromU8, strToU8, zipSync, type Zippable } from "fflate";
import type { Project } from "../../sdk/types";
import { SCHEMA_VERSION, LIMITS, MANIFEST_PATH, checkProjectPath, isTextPath, normalizeAssetPath, validateProject } from "./project";
import { inflateCapped } from "./share";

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
    if (path === MANIFEST_PATH || Object.hasOwn(zippable, path)) {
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
  compSize: number;
  compression: number;
  checksum: number;
  dataStart: number;
  dataEnd: number;
  cap: number;
  text: boolean;
}

const CRC32_TABLE = Uint32Array.from({ length: 256 }, (_, index) => {
  let remainder = index;
  for (let bit = 0; bit < 8; bit++) {
    remainder = (remainder >>> 1) ^ (remainder & 1 ? 0xedb88320 : 0);
  }
  return remainder;
});

function crc32(bytes: Uint8Array): number {
  let checksum = 0xffffffff;
  for (let index = 0; index < bytes.length; index++) {
    checksum = (checksum >>> 8) ^ CRC32_TABLE[(checksum ^ bytes[index]!) & 0xff]!;
  }
  return (checksum ^ 0xffffffff) >>> 0;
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

function findEocd(bytes: Uint8Array, dv: DataView): number {
  const minOffset = Math.max(0, bytes.length - 65557);
  for (let i = bytes.length - 22; i >= minOffset; i--) {
    if (dv.getUint32(i, true) === 0x06054b50 && i + 22 + dv.getUint16(i + 20, true) === bytes.length) {
      return i;
    }
  }
  return -1;
}

export function importProjectZip(bytes: Uint8Array): Project | { error: string } {
  if (!(bytes instanceof Uint8Array) || bytes.length < 22) {
    return { error: "This file is not a valid .zip archive." };
  }
  if (bytes.length > ARCHIVE_LIMITS.maxTotalBytes) {
    return { error: "This archive is larger than 64 MiB." };
  }
  const invalidArchive = "This file is not a valid or complete .zip archive.";
  const dv = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const eocd = findEocd(bytes, dv);
  if (eocd < 0) {
    return { error: invalidArchive };
  }
  const disk = dv.getUint16(eocd + 4, true);
  const cdDisk = dv.getUint16(eocd + 6, true);
  const diskEntries = dv.getUint16(eocd + 8, true);
  const totalEntries = dv.getUint16(eocd + 10, true);
  const cdSize = dv.getUint32(eocd + 12, true);
  const cdOffset = dv.getUint32(eocd + 16, true);
  if (
    disk !== 0 ||
    cdDisk !== 0 ||
    diskEntries !== totalEntries ||
    totalEntries === 0xffff ||
    cdSize === 0xffffffff ||
    cdOffset === 0xffffffff ||
    cdOffset + cdSize > eocd
  ) {
    return { error: invalidArchive };
  }
  if (totalEntries > ARCHIVE_LIMITS.maxEntries) {
    return { error: `This archive has more than ${ARCHIVE_LIMITS.maxEntries} entries.` };
  }

  const accepted: Accepted[] = [];
  const seenPaths = new Set<string>();
  const usedRanges: [number, number][] = [];
  let totalDeclared = 0;
  let totalCompressed = 0;
  let manifestName: string | null = null;
  let pos = cdOffset;
  const cdEnd = cdOffset + cdSize;
  const nameDecoder = new TextDecoder("utf-8", { fatal: false });

  for (let i = 0; i < totalEntries; i++) {
    if (pos + 46 > cdEnd || dv.getUint32(pos, true) !== 0x02014b50) {
      return { error: invalidArchive };
    }
    const compression = dv.getUint16(pos + 10, true);
    const checksum = dv.getUint32(pos + 16, true);
    const compSize = dv.getUint32(pos + 20, true);
    const origSize = dv.getUint32(pos + 24, true);
    const nameLen = dv.getUint16(pos + 28, true);
    const extraLen = dv.getUint16(pos + 30, true);
    const commentLen = dv.getUint16(pos + 32, true);
    const extAttrs = dv.getUint32(pos + 38, true);
    const localOffset = dv.getUint32(pos + 42, true);
    const nextPos = pos + 46 + nameLen + extraLen + commentLen;
    if (nextPos > cdEnd) {
      return { error: invalidArchive };
    }
    const name = nameDecoder.decode(bytes.subarray(pos + 46, pos + 46 + nameLen));
    pos = nextPos;

    const mode = unixMode(3, extAttrs);
    const fileType = mode === null ? null : mode & 0o170000;

    if (name.endsWith("/")) {
      if (origSize !== 0 || compSize > 2) {
        return { error: `Archive entry "${shown(name)}" is a directory with data.` };
      }
      continue;
    }
    if (junk(name)) {
      continue;
    }
    if (fileType === 0o120000) {
      return { error: `Archive entry "${shown(name)}" is a symbolic link, which is not allowed.` };
    }
    if (fileType !== null && fileType !== 0o100000) {
      return { error: `Archive entry "${shown(name)}" is not a regular file.` };
    }
    if (compression !== 0 && compression !== 8) {
      return { error: `Archive entry "${shown(name)}" uses an unsupported compression method.` };
    }
    if (compSize === 0xffffffff || origSize === 0xffffffff || localOffset === 0xffffffff) {
      return { error: invalidArchive };
    }

    const slashed = name.replace(/\\/g, "/");
    if (slashed.split("/").includes("..")) {
      return { error: `Archive entry "${shown(name)}" tries to leave the project folder.` };
    }
    const path = normalizeAssetPath(name);
    if (path === null) {
      return { error: `Archive entry "${shown(name)}" has an invalid path.` };
    }
    if (seenPaths.has(path)) {
      return { error: `Archive contains the path "${shown(path)}" more than once.` };
    }
    seenPaths.add(path);

    const isManifest = path === MANIFEST_PATH;
    const text = isManifest || isTextPath(path);
    const cap = isManifest
      ? ARCHIVE_LIMITS.maxManifestBytes
      : text
        ? ARCHIVE_LIMITS.maxTextFileBytes
        : ARCHIVE_LIMITS.maxAssetBytes;
    if (origSize > cap) {
      return {
        error: `"${shown(path)}" is larger than ${cap / (1024 * 1024) >= 1 ? `${cap / (1024 * 1024)} MiB` : `${cap / 1024} KiB`}.`,
      };
    }
    totalDeclared += origSize;
    if (totalDeclared > ARCHIVE_LIMITS.maxTotalBytes) {
      return { error: "This archive expands to more than 64 MiB." };
    }
    if (!isManifest) {
      const problem = checkProjectPath(path);
      if (problem) {
        return { error: `Archive entry rejected: ${problem}.` };
      }
    } else {
      manifestName = name;
    }

    if (localOffset + 30 > cdOffset || dv.getUint32(localOffset, true) !== 0x04034b50) {
      return { error: invalidArchive };
    }
    const lfNameLen = dv.getUint16(localOffset + 26, true);
    const lfExtraLen = dv.getUint16(localOffset + 28, true);
    const dataStart = localOffset + 30 + lfNameLen + lfExtraLen;
    const dataEnd = dataStart + compSize;
    if (dataStart > dataEnd || dataEnd > cdOffset) {
      return { error: invalidArchive };
    }
    if (compression === 0 && compSize !== origSize) {
      return { error: `Archive entry "${shown(path)}" does not match its declared size.` };
    }
    totalCompressed += compSize;
    if (totalCompressed > bytes.length) {
      return { error: invalidArchive };
    }
    if (compSize > 0) {
      for (const [s, e] of usedRanges) {
        if (dataStart < e && s < dataEnd) {
          return { error: invalidArchive };
        }
      }
      usedRanges.push([dataStart, dataEnd]);
    }
    accepted.push({ raw: name, path, size: origSize, compSize, compression, checksum, dataStart, dataEnd, cap, text });
  }
  if (pos !== cdEnd) {
    return { error: invalidArchive };
  }

  const files: Record<string, string> = {};
  const assets: Record<string, Uint8Array> = {};
  let manifestBytes: Uint8Array | null = null;
  let totalInflated = 0;
  const decoder = new TextDecoder("utf-8", { fatal: true });

  for (const meta of accepted) {
    let data: Uint8Array;
    if (meta.compression === 0 || (meta.compSize === 0 && meta.size === 0)) {
      data = bytes.slice(meta.dataStart, meta.dataEnd);
    } else {
      const entryCap = Math.min(meta.cap, ARCHIVE_LIMITS.maxTotalBytes - totalInflated);
      try {
        data = inflateCapped(bytes.subarray(meta.dataStart, meta.dataEnd), entryCap);
      } catch (err) {
        if (err instanceof Error && err.name === "CapExceeded") {
          return { error: `Archive entry "${shown(meta.path)}" exceeds its size limit.` };
        }
        return { error: invalidArchive };
      }
    }
    if (data.length !== meta.size) {
      return { error: `Archive entry "${shown(meta.path)}" does not match its declared size.` };
    }
    if (crc32(data) !== meta.checksum) {
      return { error: `Archive entry "${shown(meta.path)}" is corrupted (checksum mismatch).` };
    }
    totalInflated += data.length;
    if (totalInflated > ARCHIVE_LIMITS.maxTotalBytes) {
      return { error: "This archive expands to more than 64 MiB." };
    }
    if (meta.raw === manifestName) {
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
