import type { CompileRequest, Diagnostic } from "../sdk/types.js";
import { isTextPath, normalizeAssetPath } from "../ui/lib/project.js";

const SCRIPT_WATCHDOG_MS = 4_000;
const MAX_TEXT_ASSET_BYTES = 8 * 1024 * 1024;
const TEMPLATE_INPUT = /<(?:script|template|component|include|stat|callout|legend-item|process-step)\b|<slide\b[^>]*\bsrc\s*=|<link\b[^>]*\bcomponent\b|\bp-(?:if|for)\s*=|\{\{/i;

interface ExpansionFailure {
  error: string;
  code?: string;
  file?: string | null;
  line?: number | null;
  column?: number | null;
}

export class ScriptExpander {
  private worker: Worker | undefined;
  private readonly assets = new Map<string, Uint8Array>();

  rememberAsset(path: string, bytes: Uint8Array): void {
    const key = normalizeAssetPath(path);
    if (key && isTextPath(key)) this.assets.set(key, bytes);
  }

  removeAsset(path: string): void {
    const key = normalizeAssetPath(path);
    if (key) this.assets.delete(key);
  }

  clearAssets(): void {
    this.assets.clear();
  }

  async expand(request: CompileRequest): Promise<CompileRequest & { expandedMarkup?: unknown[] }> {
    if (request.scriptMode === "disabled") return request;
    if (!Object.values(request.files).some(source => TEMPLATE_INPUT.test(source))) return request;
    try {
      const files: Record<string, string> = Object.create(null);
      const decoder = new TextDecoder("utf-8", { fatal: true });
      const normalisedSources = new Set(
        Object.keys(request.files).map(normalizeAssetPath),
      );
      let bytes = 0;
      for (const [path, content] of this.assets) {
        if (normalisedSources.has(path)) continue;
        bytes += content.byteLength;
        if (bytes > MAX_TEXT_ASSET_BYTES) throw new Error("Script text assets exceed the project byte budget");
        try {
          files[path] = decoder.decode(content);
        } catch {
          throw new Error(`Script asset '${path}' is not valid UTF-8`);
        }
      }
      Object.assign(files, request.files);
      const result = await this.run(request.entry || "deck.html", files);
      if (!Array.isArray(result)) throw result;
      return { ...request, expandedMarkup: result };
    } catch (error) {
      const failure: ExpansionFailure = error && typeof error === "object" && "error" in error
        ? error as ExpansionFailure
        : { error: error instanceof Error ? error.message : String(error) };
      const diagnostic: Diagnostic = {
        severity: "error",
        code: failure.code ?? "script-expansion",
        message: failure.error,
        file: failure.file ?? (request.entry || "deck.html"),
        line: failure.line ?? null,
        column: failure.column ?? null,
        slide: null,
        nodeId: null,
      };
      // The host already handles JSON diagnostics from compiler exports.
      throw JSON.stringify([diagnostic]);
    }
  }

  private run(entry: string, files: Record<string, string>): Promise<unknown> {
    const worker = this.worker ??= new Worker(new URL("./script-worker.ts", import.meta.url), {
      type: "module",
      name: "presentlib-template",
    });
    return new Promise((resolve, reject) => {
      const cleanup = () => {
        clearTimeout(timer);
        worker.removeEventListener("message", receive);
        worker.removeEventListener("error", fail);
        worker.removeEventListener("messageerror", fail);
      };
      const reset = (message: string) => {
        cleanup();
        worker.terminate();
        this.worker = undefined;
        reject(new Error(message));
      };
      const receive = (event: MessageEvent<unknown>) => {
        cleanup();
        if (event.data && typeof event.data === "object" &&
            "code" in event.data && event.data.code === "script-timeout") {
          worker.terminate();
          this.worker = undefined;
        }
        resolve(event.data);
      };
      const fail = () => reset("The script worker terminated unexpectedly");
      const timer = setTimeout(() => reset("Script execution exceeded its time budget"), SCRIPT_WATCHDOG_MS);
      worker.addEventListener("message", receive);
      worker.addEventListener("error", fail);
      worker.addEventListener("messageerror", fail);
      worker.postMessage({ entry, files });
    });
  }
}
