import { ScriptExpander } from "./script-expander.js";
import type {
  BuildInfo,
  CompileResponse,
  Diagnostic,
  FontInfo,
  Inspection,
  WorkerRequest,
  WorkerResponse,
} from "../sdk/types.js";

type WasmModule = typeof import("../wasm/pkg/presentlib_wasm.js");
type CompilerInstance = InstanceType<WasmModule["Compiler"]>;

let wasmModule: WasmModule | null = null;
let compiler: CompilerInstance | null = null;
const scripts = new ScriptExpander();
let isDead = false;
let debugEnabled = false;

function isDebugActive(initDebug?: boolean, wasmUrl?: string): boolean {
  if (initDebug === true) return true;
  if (typeof self !== "undefined" && self.name === "presentlib-debug") return true;
  if (wasmUrl && (wasmUrl.includes("?debug") || wasmUrl.includes("&debug"))) return true;
  return false;
}

function isTrapError(err: unknown): boolean {
  if (typeof WebAssembly !== "undefined" && typeof WebAssembly.RuntimeError !== "undefined") {
    if (err instanceof WebAssembly.RuntimeError) return true;
  }
  if (err && typeof err === "object") {
    const errorObj = err as { name?: string; message?: string };
    if (errorObj.name === "RuntimeError") return true;
    const msg = String(errorObj.message || "").toLowerCase();
    if (
      msg.includes("unreachable") ||
      msg.includes("out of memory") ||
      msg.includes("oom") ||
      msg.includes("memory access out of bounds") ||
      msg.includes("table index out of bounds") ||
      msg.includes("null function or function signature mismatch") ||
      msg.includes("integer divide by zero") ||
      msg.includes("invalid conversion to integer")
    ) {
      return true;
    }
  }
  const str = String(err).toLowerCase();
  return str.includes("unreachable") || str.includes("runtimeerror") || str.includes("out of memory");
}

function parseDiagnostics(err: unknown): Diagnostic[] | undefined {
  const payload = typeof err === "object" && err !== null && "message" in err ? err.message : err;
  if (typeof payload !== "string") return undefined;

  try {
    const parsed: unknown = JSON.parse(payload);
    return Array.isArray(parsed) ? parsed as Diagnostic[] : undefined;
  } catch {
    return undefined;
  }
}

function postResponse(response: WorkerResponse, transfer?: Transferable[]): void {
  if (transfer && transfer.length > 0) {
    self.postMessage(response, transfer);
  } else {
    self.postMessage(response);
  }
}

async function handleInit(req: Extract<WorkerRequest, { type: "init" }>): Promise<void> {
  const start = performance.now();
  debugEnabled = isDebugActive(req.debug, req.wasmUrl);

  try {
    wasmModule = await import("../wasm/pkg/presentlib_wasm.js");
    const wasmUrl = req.wasmUrl ?? new URL("../wasm/pkg/presentlib_wasm_bg.wasm", import.meta.url).href;
    await wasmModule.default({ module_or_path: wasmUrl });
    compiler = new wasmModule.Compiler();

    const buildInfoStr = wasmModule.Compiler.buildInfo();
    const buildInfo: BuildInfo = JSON.parse(buildInfoStr);

    const fontsStr = compiler.fonts();
    const fonts: FontInfo[] = JSON.parse(fontsStr);

    const initMs = performance.now() - start;
    postResponse({
      type: "ready",
      id: req.id,
      info: buildInfo,
      sdk: JSON.parse(compiler.sdkInfo()),
      fonts,
      initMs,
    });
  } catch (err) {
    isDead = true;
    postResponse({
      type: "failure",
      id: req.id,
      kind: "load",
      message: err instanceof Error ? err.message : String(err),
    });
  }
}

async function handleMessage(event: MessageEvent<WorkerRequest>): Promise<void> {
  const req = event.data;
  if (!req || typeof req !== "object" || typeof req.id !== "number") {
    return;
  }

  if (isDead) {
    postResponse({
      type: "failure",
      id: req.id,
      kind: "trap",
      message: "Worker is dead after previous runtime trap",
    });
    return;
  }

  if (req.type === "init") {
    await handleInit(req);
    return;
  }

  if (!compiler || !wasmModule) {
    postResponse({
      type: "failure",
      id: req.id,
      kind: "load",
      message: "Compiler is not initialized. Send init request first.",
    });
    return;
  }

  try {
    switch (req.type) {
      case "compile": {
        const start = performance.now();
        const responseJson = compiler.compile(JSON.stringify(await scripts.expand(req.request)));
        const response: CompileResponse = JSON.parse(responseJson);
        const elapsedMs = performance.now() - start;
        postResponse({
          type: "compiled",
          id: req.id,
          response,
          elapsedMs,
        });
        break;
      }

      case "preparePlayback": {
        const prepared = compiler.preparePlayback(req.revision, req.index, JSON.stringify(req.mode));
        postResponse({type: "ok", id: req.id, data: JSON.parse(prepared)});
        break;
      }

      case "sdkCompile": {
        const data = JSON.parse(compiler.compileRequest(req.json));
        const transfers: ArrayBuffer[] = [];
        if (req.binary && data.pptxBase64) {
          const decoded = atob(data.pptxBase64);
          const bytes = new Uint8Array(decoded.length);
          for (let i = 0; i < decoded.length; i++) bytes[i] = decoded.charCodeAt(i);
          delete data.pptxBase64;
          data.pptx = bytes;
          transfers.push(bytes.buffer);
        }
        postResponse({ type: "ok", id: req.id, data }, transfers);
        break;
      }
      case "pptx": {
        const bytes = "document" in req.request
          ? compiler.compileDocument(JSON.stringify(req.request.document))
          : compiler.compilePptx(JSON.stringify(await scripts.expand(req.request)));
        const copy = new Uint8Array(bytes.byteLength);
        copy.set(bytes);
        const buffer = copy.buffer as ArrayBuffer;
        postResponse(
          {
            type: "pptx",
            id: req.id,
            bytes: buffer,
            diagnostics: [],
          },
          [buffer]
        );
        break;
      }

      case "addAsset": {
        const bytes = new Uint8Array(req.bytes);
        compiler.addAsset(req.path, bytes);
        scripts.rememberAsset(req.path, bytes);
        postResponse({
          type: "ok",
          id: req.id,
        });
        break;
      }

      case "removeAsset": {
        const removed = compiler.removeAsset(req.path);
        scripts.removeAsset(req.path);
        postResponse({
          type: "ok",
          id: req.id,
          data: removed,
        });
        break;
      }

      case "clearAssets": {
        compiler.clearAssets();
        scripts.clearAssets();
        postResponse({
          type: "ok",
          id: req.id,
        });
        break;
      }

      case "replaceAssets": {
        const batch = new wasmModule.AssetBatch();
        try {
          for (const { path, bytes } of req.assets) batch.addAsset(path, new Uint8Array(bytes));
        } catch (error) {
          batch.free();
          throw error;
        }
        compiler.replaceAssets(batch);
        scripts.clearAssets();
        for (const { path, bytes } of req.assets) {
          scripts.rememberAsset(path, new Uint8Array(bytes));
        }
        postResponse({ type: "ok", id: req.id });
        break;
      }

      case "addFont": {
        const fontsJson = compiler.addFont(new Uint8Array(req.bytes));
        const fonts: FontInfo[] = JSON.parse(fontsJson);
        postResponse({
          type: "ok",
          id: req.id,
          data: fonts,
        });
        break;
      }

      case "inspect": {
        const inspectJson = compiler.inspect(JSON.stringify(await scripts.expand(req.request)));
        const inspection: Inspection = JSON.parse(inspectJson);
        postResponse({
          type: "inspected",
          id: req.id,
          inspection,
        });
        break;
      }

      case "debugTrap": {
        if (!debugEnabled) {
          postResponse({
            type: "failure",
            id: req.id,
            kind: "rejected",
            message: "debugTrap is only permitted when debug mode is enabled",
          });
          return;
        }
        // A genuine wasm abort (the module is built with the `debug-hooks` feature for the dev
        // playground), so crash recovery is tested against a real trap and not a simulated one.
        const hook = (compiler as unknown as { debugTrap?: () => void }).debugTrap;
        if (typeof hook !== "function") {
          // A release build (no `debug-hooks`): refuse instead of faking a crash.
          postResponse({
            type: "failure",
            id: req.id,
            kind: "rejected",
            message: "debugTrap is not compiled into this build",
          });
          return;
        }
        hook.call(compiler);
        throw new WebAssembly.RuntimeError("unreachable");
      }

      case "debugHang": {
        if (!debugEnabled) {
          postResponse({
            type: "failure",
            id: req.id,
            kind: "rejected",
            message: "debugHang is only permitted when debug mode is enabled",
          });
          return;
        }
        // Intentional infinite busy loop for e2e timeout tests
        while (true) {
          // busy wait
        }
      }

      default: {
        const unknownReq = req as { type: string; id: number };
        postResponse({
          type: "failure",
          id: unknownReq.id,
          kind: "rejected",
          message: `Unknown request type: ${unknownReq.type}`,
        });
        break;
      }
    }
  } catch (err) {
    const isTrap = isTrapError(err);
    if (isTrap) {
      isDead = true;
    }
    const diagnostics = parseDiagnostics(err);
    const message = err instanceof Error ? err.message : String(err);
    postResponse({
      type: "failure",
      id: req.id,
      kind: isTrap ? "trap" : "rejected",
      message,
      ...(diagnostics ? { diagnostics } : {}),
    });
  }
}

// The script worker adds an asynchronous phase. Keep asset changes, exports,
// and playback requests in the same order as messages from the client.
let queue: Promise<void> = Promise.resolve();
self.addEventListener("message", (event: MessageEvent<WorkerRequest>) => {
  queue = queue.then(() => handleMessage(event));
});
