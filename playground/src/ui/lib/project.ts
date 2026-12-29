// Project model helpers: construction from examples and validation with hard caps.
// Path rules mirror `normalize_asset_path` in crates/presentlib-ir/src/assets.rs exactly.

import type { ExampleProject, Project } from "../../sdk/types";
import { utf8Length } from "./encoding";

export type { Project };

/** Bump when the persisted/exported project shape changes; see `migrateRecord` in persistence.ts. */
export const SCHEMA_VERSION = 1;

export const LIMITS = {
  /** Total UTF-8 bytes of all text files (matches the Rust 2 MiB source limit). */
  maxTextBytes: 2 * 1024 * 1024,
  maxTextFiles: 64,
  maxAssetBytes: 16 * 1024 * 1024,
  maxAssetTotalBytes: 64 * 1024 * 1024,
  maxAssets: 512,
  maxPathLength: 240,
} as const;

/** Name of the manifest inside exported zips; a project cannot use it as a file path. */
export const MANIFEST_PATH = "project.json";

export const TEXT_EXTENSIONS: ReadonlySet<string> = new Set(["html", "htm", "css", "svg", "txt", "md", "json", "js", "mjs", "csv"]);

/** Lower-case extension without the dot, or "". */
export function extensionOf(path: string): string {
  const base = path.slice(path.lastIndexOf("/") + 1);
  const dot = base.lastIndexOf(".");
  return dot <= 0 ? "" : base.slice(dot + 1).toLowerCase();
}

export function isTextPath(path: string): boolean {
  return TEXT_EXTENSIONS.has(extensionOf(path));
}

const ASSET_UPLOAD_EXTENSIONS = new Set([
  "png", "jpg", "jpeg", "webp", "gif", "svg", "pptx", "potx", "glb",
  "wav", "mp3", "m4a", "aac", "ogg", "oga", "mp4", "m4v", "mov", "webm", "ogv", "vtt",
  "ttf", "otf", "js", "mjs", "csv", "json",
]);

/** Whether the assets dialog accepts a path as a text or binary asset upload. */
export function isSupportedAssetPath(path: string): boolean {
  return ASSET_UPLOAD_EXTENSIONS.has(extensionOf(path));
}

/**
 * Port of `presentlib_ir::assets::normalize_asset_path`: `\` becomes `/`, `.` and empty segments
 * disappear, `..` pops a segment. Absolute paths, drive letters, URL schemes, NUL bytes and paths that
 * climb out of the project (or normalise to nothing) return `null`.
 */
export function normalizeAssetPath(path: string): string | null {
  if (path.length === 0 || path.includes("\0")) {
    return null;
  }
  const p = path.replace(/\\/g, "/");
  if (p.startsWith("/") || p.includes("://") || p.startsWith("data:")) {
    return null;
  }
  const parts: string[] = [];
  const segments = p.split("/");
  for (let i = 0; i < segments.length; i++) {
    const segment = segments[i]!;
    if (segment === "" || segment === ".") {
      continue;
    }
    if (segment === "..") {
      if (parts.pop() === undefined) {
        return null;
      }
      continue;
    }
    // Rust: `i == 0 && s.len() == 2 && s.ends_with(':')`; len() is bytes, so the first char is ASCII.
    if (i === 0 && segment.length === 2 && segment.endsWith(":") && segment.charCodeAt(0) < 128) {
      return null;
    }
    parts.push(segment);
  }
  return parts.length > 0 ? parts.join("/") : null;
}

/**
 * Stricter check for paths a project may actually contain: must already be in normalised form (no `.`,
 * `..`, `\`, empty segments), not reserved, not absurdly long, and not a prototype-poisoning key.
 * Returns an error message or `null` when valid.
 */
const RESERVED_SEGMENTS = new Set(["__proto__", "constructor", "prototype"]);

export function checkProjectPath(path: string): string | null {
  const normalised = normalizeAssetPath(path);
  if (normalised === null) {
    return `"${show(path)}" is not a valid project-relative path`;
  }
  if (normalised !== path) {
    return `"${show(path)}" is not normalised (use "${show(normalised)}")`;
  }
  if (path.length > LIMITS.maxPathLength) {
    return `"${show(path.slice(0, 40))}…" is longer than ${LIMITS.maxPathLength} characters`;
  }
  if (path.split("/").some((seg) => RESERVED_SEGMENTS.has(seg))) {
    return `"${show(path)}" uses a reserved name`;
  }
  if (path === MANIFEST_PATH) {
    return `"${MANIFEST_PATH}" is reserved for the zip manifest`;
  }
  return null;
}

function show(s: string): string {
  return s.length > 80 ? `${s.slice(0, 80)}…` : s.replace(/[\u0000-\u001f]/g, "?");
}

/** A fresh, deep-copied project for an example. */
export function projectFromExample(ex: ExampleProject): Project {
  return {
    name: ex.title,
    entry: ex.entry,
    files: { ...ex.files },
    assets: {},
    exampleId: ex.id,
    updatedAt: Date.now(),
  };
}

const BLANK_DECK = `<deck title="Untitled">
  <slide>
    <h1>Hello presentlib</h1>
  </slide>
</deck>
`;

/** The project shown on first load: the given example, or a minimal blank deck when none is available. */
export function defaultProject(example?: ExampleProject | null): Project {
  if (example) {
    return projectFromExample(example);
  }
  return {
    name: "Untitled",
    entry: "deck.html",
    files: { "deck.html": BLANK_DECK },
    assets: {},
    exampleId: null,
    updatedAt: Date.now(),
  };
}

export type ValidationResult = { ok: true; project: Project } | { ok: false; error: string };

function isPlainRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}

/**
 * Validate an untrusted value as a `Project` (structure, path rules, caps). On success returns a
 * defensive copy that is safe to hand to the compiler SDK.
 */
export function validateProject(p: unknown): ValidationResult {
  const fail = (error: string): ValidationResult => ({ ok: false, error });
  if (!isPlainRecord(p)) {
    return fail("Project is not an object");
  }
  const { name, entry, files, assets, exampleId, updatedAt } = p;
  if (typeof name !== "string" || name.length > 200) {
    return fail("Project name must be a string of at most 200 characters");
  }
  if (typeof entry !== "string") {
    return fail("Project entry must be a string");
  }
  if (!isPlainRecord(files)) {
    return fail("Project files must be an object");
  }
  if (!isPlainRecord(assets)) {
    return fail("Project assets must be an object");
  }
  if (exampleId !== null && typeof exampleId !== "string") {
    return fail("Project exampleId must be a string or null");
  }
  if (typeof updatedAt !== "number" || !Number.isFinite(updatedAt)) {
    return fail("Project updatedAt must be a number");
  }

  const filePaths = Object.keys(files);
  if (filePaths.length > LIMITS.maxTextFiles) {
    return fail(`Too many files: ${filePaths.length} (limit ${LIMITS.maxTextFiles})`);
  }
  const outFiles: Record<string, string> = {};
  let textBytes = 0;
  for (const path of filePaths) {
    const problem = checkProjectPath(path);
    if (problem) {
      return fail(problem);
    }
    const content = files[path];
    if (typeof content !== "string") {
      return fail(`File "${show(path)}" must contain text`);
    }
    textBytes += utf8Length(content);
    if (textBytes > LIMITS.maxTextBytes) {
      return fail(`Text files exceed the ${LIMITS.maxTextBytes / (1024 * 1024)} MiB limit`);
    }
    outFiles[path] = content;
  }

  const assetPaths = Object.keys(assets);
  if (assetPaths.length > LIMITS.maxAssets) {
    return fail(`Too many assets: ${assetPaths.length} (limit ${LIMITS.maxAssets})`);
  }
  const outAssets: Record<string, Uint8Array> = {};
  let assetBytes = 0;
  for (const path of assetPaths) {
    const problem = checkProjectPath(path);
    if (problem) {
      return fail(problem);
    }
    if (Object.hasOwn(outFiles, path)) {
      return fail(`Asset "${show(path)}" conflicts with a text file`);
    }
    const bytes = assets[path];
    if (!(bytes instanceof Uint8Array)) {
      return fail(`Asset "${show(path)}" must be binary data`);
    }
    if (bytes.length > LIMITS.maxAssetBytes) {
      return fail(`Asset "${show(path)}" is over the ${LIMITS.maxAssetBytes / (1024 * 1024)} MiB per-asset limit`);
    }
    assetBytes += bytes.length;
    if (assetBytes > LIMITS.maxAssetTotalBytes) {
      return fail(`Assets exceed the ${LIMITS.maxAssetTotalBytes / (1024 * 1024)} MiB total limit`);
    }
    outAssets[path] = bytes;
  }

  if (!Object.prototype.hasOwnProperty.call(outFiles, entry)) {
    return fail(`Entry file "${show(entry)}" is not part of the project`);
  }

  return {
    ok: true,
    project: { name, entry, files: outFiles, assets: outAssets, exampleId, updatedAt },
  };
}

/** Validate aggregate project text file count & byte limits before adding/replacing `path`. */
export function checkAddTextFile(project: Project, path: string, content: string): string | null {
  const pathProblem = checkProjectPath(path);
  if (pathProblem) return pathProblem;
  if (Object.hasOwn(project.assets, path)) return `File "${show(path)}" conflicts with an asset`;
  const existingKeys = Object.keys(project.files);
  if (!Object.hasOwn(project.files, path) && existingKeys.length >= LIMITS.maxTextFiles) {
    return `Too many text files (max ${LIMITS.maxTextFiles})`;
  }
  let totalBytes = utf8Length(content);
  for (const [k, v] of Object.entries(project.files)) {
    if (k !== path) totalBytes += utf8Length(v);
  }
  if (totalBytes > LIMITS.maxTextBytes) {
    return `Total text files exceed ${LIMITS.maxTextBytes / (1024 * 1024)} MiB limit`;
  }
  return null;
}

/** Validate aggregate project asset count & byte limits before adding/replacing `path`. */
export function checkAddAssetFile(project: Project, path: string, bytes: Uint8Array): string | null {
  const pathProblem = checkProjectPath(path);
  if (pathProblem) return pathProblem;
  if (Object.hasOwn(project.files, path)) return `Asset "${show(path)}" conflicts with a text file`;
  const existingKeys = Object.keys(project.assets);
  if (!Object.hasOwn(project.assets, path) && existingKeys.length >= LIMITS.maxAssets) {
    return `Too many assets (max ${LIMITS.maxAssets})`;
  }
  if (bytes.length > LIMITS.maxAssetBytes) {
    return `${show(path)} exceeds ${LIMITS.maxAssetBytes / (1024 * 1024)} MiB per-asset limit`;
  }
  let totalBytes = bytes.length;
  for (const [k, v] of Object.entries(project.assets)) {
    if (k !== path) totalBytes += v.length;
  }
  if (totalBytes > LIMITS.maxAssetTotalBytes) {
    return `Total assets exceed ${LIMITS.maxAssetTotalBytes / (1024 * 1024)} MiB limit`;
  }
  return null;
}
