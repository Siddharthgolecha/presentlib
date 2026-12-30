// Browser download helpers. Pure helpers (`safeFileName`) work everywhere; `downloadBlob` needs a DOM.

const RESERVED_WINDOWS = /^(con|prn|aux|nul|com[1-9]|lpt[1-9])$/i;

/** A file name that is safe on Windows, macOS, Linux and in a `download` attribute. */
export function safeFileName(title: string, ext: string): string {
  const cleanExt = ext.replace(/^\.+/, "").replace(/[^A-Za-z0-9]/g, "").slice(0, 10);
  let base = (title ?? "")
    .normalize("NFKC")
    .replace(/[\t\n\r\f\v]+/g, " ")
    // eslint-disable-next-line no-control-regex
    .replace(/[\u0000-\u001f\u007f-\u009f\u200b-\u200f\u202a-\u202e\u2066-\u2069\ufeff]/g, "")
    .replace(/[\\/:*?"<>|]+/g, "-")
    .replace(/\s+/g, " ")
    .replace(/^[\s.-]+|[\s.-]+$/g, "");
  if (base.length > 80) {
    base = base.slice(0, 80).replace(/[\s.-]+$/g, "");
  }
  if (base === "" || RESERVED_WINDOWS.test(base)) {
    base = base === "" ? "presentation" : `${base}-file`;
  }
  return cleanExt ? `${base}.${cleanExt}` : base;
}

/** Trigger a browser download. Safe to call with untrusted `name`; revokes the object URL afterwards. */
export function downloadBlob(name: string, data: Uint8Array | string, mime: string): void {
  if (typeof document === "undefined" || typeof URL === "undefined" || typeof URL.createObjectURL !== "function") {
    return;
  }
  const dot = name.lastIndexOf(".");
  const fileName = dot > 0 ? safeFileName(name.slice(0, dot), name.slice(dot + 1)) : safeFileName(name, "");
  const blob = new Blob([data as BlobPart], { type: mime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = fileName;
  a.rel = "noopener";
  a.style.display = "none";
  document.body.appendChild(a);
  try {
    a.click();
  } finally {
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 10_000);
  }
}

/** Read a `File` fully, but only when its declared size fits the caller's byte budget. */
export async function readFileAsBytes(file: File | Blob, maxBytes: number): Promise<Uint8Array | null> {
  try {
    if (!Number.isSafeInteger(maxBytes) || maxBytes < 0 || file.size > maxBytes) return null;
    if (typeof file.arrayBuffer === "function") {
      return new Uint8Array(await file.arrayBuffer());
    }
    return await new Promise<Uint8Array | null>((resolve) => {
      const reader = new FileReader();
      reader.onload = () => resolve(new Uint8Array(reader.result as ArrayBuffer));
      reader.onerror = () => resolve(null);
      reader.readAsArrayBuffer(file);
    });
  } catch {
    return null;
  }
}
