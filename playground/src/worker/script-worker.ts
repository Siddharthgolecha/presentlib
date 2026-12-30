// This worker only expands markup. QuickJS runs inside a fresh WASI instance
// with three memory-backed file descriptors and no directories or environment.
import { File, OpenFile, WASI } from "@bjorn3/browser_wasi_shim";

let wasm: Promise<WebAssembly.Module> | undefined;

interface Request {
  entry: string;
  files: Record<string, string>;
}

async function expand(request: Request): Promise<unknown> {
  let phase = "download";
  try {
    wasm ??= fetch(new URL("../wasm/pkg/presentlib-script-worker.wasm", import.meta.url))
      .then(response => {
        if (!response.ok) throw new Error(`Loading the template engine failed (${response.status})`);
        return response.arrayBuffer();
      })
      .then(bytes => WebAssembly.compile(bytes))
      .catch(error => { wasm = undefined; throw error; });
    phase = "compile";
    const module = await wasm;
    phase = "instantiate";
    const input = new File(new TextEncoder().encode(JSON.stringify(request)), { readonly: true });
    const output = new File([]);
    const stderr = new File([]);
    const wasi = new WASI([], [], [new OpenFile(input), new OpenFile(output), new OpenFile(stderr)]);
    const instance = await WebAssembly.instantiate(module, { wasi_snapshot_preview1: wasi.wasiImport });
    const { memory, _start: start } = instance.exports;
    if (!(memory instanceof WebAssembly.Memory) || typeof start !== "function") {
      throw new Error("The template engine is missing required exports");
    }
    phase = "execute";
    if (wasi.start({ exports: { memory, _start: () => start() } }) !== 0) {
      throw new Error("The template engine terminated unexpectedly");
    }
    phase = "decode output";
    return JSON.parse(new TextDecoder().decode(output.data));
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    throw new Error(`Template worker ${phase} failed: ${message}`);
  }
}

self.addEventListener("message", (event: MessageEvent<Request>) => {
  void expand(event.data).then(
    data => self.postMessage(data),
    (error: unknown) => self.postMessage({ error: error instanceof Error ? error.message : String(error) }),
  );
});
