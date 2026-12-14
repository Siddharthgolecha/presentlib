// Explicit sharing only: `#p=<base64url(deflate(JSON {v:1,entry,files}))>`. Assets are never included.
// Decoding is hostile-input safe: bounded input, bounded (streamed) inflate, strict structure checks.

import { Inflate, deflateSync, strFromU8, strToU8 } from "fflate";
import type { Project } from "../../sdk/types";
import { base64ToBytes, bytesToBase64Url, utf8Length } from "./encoding";
import { LIMITS, checkProjectPath } from "./project";

export const SHARE_PARAM = "p";
export const SHARE_VERSION = 1;
/** Fragment (including `#p=`) above which the URL is reported as not fitting. */
export const SHARE_MAX_FRAGMENT = 8 * 1024;
/** Fragment size above which the UI should warn that some chat apps/browsers may truncate it. */
export const SHARE_WARN_FRAGMENT = 6 * 1024;
/** Hard cap on the JSON produced by inflating. */
export const SHARE_MAX_INFLATED = 2 * 1024 * 1024;
/** Inputs longer than this are rejected before any decoding work. */
const SHARE_MAX_DECODE_FRAGMENT = 512 * 1024;
const INFLATE_CHUNK = 256; // deflate expands at most ~1032x, so each push yields at most ~260 KiB

export type ShareContent = Pick<Project, "entry" | "files">;

export interface ShareEncoding {
  url: string;
  /** Fragment length in bytes (ASCII), including the leading `#p=`. */
  bytes: number;
  /** `bytes <= 8 KiB`. */
  fits: boolean;
  /** `bytes > 6 KiB`: works here, but may not survive every messenger. */
  warn: boolean;
  /** The fragment, e.g. `#p=...`. */
  hash: string;
}

/** `base` (usually `location.href`) without its existing fragment, plus `hash`. */
export function shareUrl(base: string, hash: string): string {
  const i = base.indexOf("#");
  const bare = i < 0 ? base : base.slice(0, i);
  const h = hash === "" || hash.startsWith("#") ? hash : `#${hash}`;
  return bare + h;
}

function currentPageUrl(): string {
  try {
    return globalThis.location?.href ?? "";
  } catch {
    return "";
  }
}

export function encodeShare(p: ShareContent, base: string = currentPageUrl()): ShareEncoding {
  // Copy only entry/files: anything else on `p` (assets, name, ...) must never reach the URL.
  const json = JSON.stringify({ v: SHARE_VERSION, entry: p.entry, files: p.files });
  const packed = deflateSync(strToU8(json), { level: 9 });
  const hash = `#${SHARE_PARAM}=${bytesToBase64Url(packed)}`;
  const bytes = hash.length;
  return {
    url: shareUrl(base, hash),
    bytes,
    fits: bytes <= SHARE_MAX_FRAGMENT,
    warn: bytes > SHARE_WARN_FRAGMENT,
    hash,
  };
}

class CapExceeded extends Error {
  constructor() {
    super("Decompressed size exceeded cap");
    this.name = "CapExceeded";
  }
}

/** Inflate raw deflate data, failing as soon as the output would exceed `cap` bytes. */
export function inflateCapped(data: Uint8Array, cap: number): Uint8Array {
  if (data.length === 0) {
    throw new Error("empty");
  }
  const chunks: Uint8Array[] = [];
  let total = 0;
  const inflater = new Inflate((chunk) => {
    total += chunk.length;
    if (total > cap) {
      throw new CapExceeded();
    }
    chunks.push(chunk);
  });
  for (let i = 0; i < data.length; i += INFLATE_CHUNK) {
    const end = Math.min(i + INFLATE_CHUNK, data.length);
    inflater.push(data.subarray(i, end), end === data.length);
  }
  const out = new Uint8Array(total);
  let o = 0;
  for (const c of chunks) {
    out.set(c, o);
    o += c.length;
  }
  return out;
}

function fragmentParam(hash: string): string | null {
  const h = hash.startsWith("#") ? hash.slice(1) : hash;
  for (const part of h.split("&")) {
    if (part.startsWith(`${SHARE_PARAM}=`)) {
      return part.slice(SHARE_PARAM.length + 1);
    }
  }
  return null;
}

const BAD = "This share link is damaged or was not created by the playground.";

/**
 * Returns the shared project content, `{ error }` with a friendly message when the fragment is a share
 * link but is invalid, or `null` when the hash is not a share link at all.
 */
export function decodeShare(hash: string): ShareContent | { error: string } | null {
  const encoded = typeof hash === "string" ? fragmentParam(hash) : null;
  if (encoded === null) {
    return null;
  }
  if (encoded.length > SHARE_MAX_DECODE_FRAGMENT) {
    return { error: "This share link is too large to open." };
  }
  const packed = base64ToBytes(encoded);
  if (!packed || packed.length === 0) {
    return { error: BAD };
  }

  let text: string;
  try {
    text = strFromU8(inflateCapped(packed, SHARE_MAX_INFLATED));
  } catch (e) {
    return {
      error:
        e instanceof CapExceeded
          ? "This share link expands to more than 2 MiB and was not opened."
          : "This share link is truncated or corrupted.",
    };
  }

  let parsed: unknown;
  try {
    parsed = JSON.parse(text);
  } catch {
    return { error: BAD };
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    return { error: BAD };
  }
  const { v, entry, files } = parsed as Record<string, unknown>;
  if (v !== SHARE_VERSION) {
    return {
      error:
        typeof v === "number" && v > SHARE_VERSION
          ? "This share link was created by a newer version of the playground."
          : "This share link uses an unsupported format version.",
    };
  }
  if (typeof entry !== "string" || typeof files !== "object" || files === null || Array.isArray(files)) {
    return { error: BAD };
  }
  const record = files as Record<string, unknown>;
  const paths = Object.keys(record);
  if (paths.length === 0 || paths.length > LIMITS.maxTextFiles) {
    return { error: `This share link must contain between 1 and ${LIMITS.maxTextFiles} files.` };
  }
  const out: Record<string, string> = {};
  let bytes = 0;
  for (const path of paths) {
    if (checkProjectPath(path) !== null) {
      return { error: "This share link contains an invalid file path and was not opened." };
    }
    const content = record[path];
    if (typeof content !== "string") {
      return { error: BAD };
    }
    bytes += utf8Length(content);
    if (bytes > LIMITS.maxTextBytes) {
      return { error: "This share link contains more than 2 MiB of text and was not opened." };
    }
    out[path] = content;
  }
  if (checkProjectPath(entry) !== null || !Object.prototype.hasOwnProperty.call(out, entry)) {
    return { error: "This share link's main file is missing." };
  }
  return { entry, files: out };
}
