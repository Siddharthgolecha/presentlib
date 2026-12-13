import type {
  BuildInfo,
  CompileOutcome,
  CompileRequest,
  CompileResponse,
  CompilerStatus,
  Diagnostic,
  FontInfo,
  Inspection,
  WorkerRequest,
  WorkerResponse,
} from "./types.js";

export interface PresentlibClientOptions {
  /** Maximum compilation time before terminating and restarting the worker. Defaults to 10,000ms. */
  timeoutMs?: number;
  /** Injectable factory to instantiate the Web Worker. */
  workerFactory?: () => Worker;
  /** Optional custom URL or path for the .wasm binary. */
  wasmUrl?: string;
  /** Enable debug commands (debugTrap, debugHang). */
  debug?: boolean;
}

export type StatusListener = (status: CompilerStatus) => void;
export type CrashListener = (event: { reason: string; count: number }) => void;

type DistributiveOmit<T, K extends keyof any> = T extends any ? Omit<T, K> : never;
type RequestPayload = DistributiveOmit<WorkerRequest, "id">;

interface PendingRequest<T = unknown> {
  reqType: string;
  resolve: (value: T) => void;
  reject: (reason: Error) => void;
  timeoutTimer?: ReturnType<typeof setTimeout>;
}

interface InFlightCompile {
  resolve: (outcome: CompileOutcome) => void;
  reject: (reason: Error) => void;
  timeoutTimer?: ReturnType<typeof setTimeout>;
}

export class PresentlibClient {
  private readonly timeoutMs: number;
  private readonly workerFactory: () => Worker;
  private readonly wasmUrl?: string;
  private readonly debug: boolean;

  private _status: CompilerStatus = "loading";
  private nextRequestId = 1;
  private latestCompileRequestId = 0;
  private crashCount = 0;
  private isDisposed = false;

  private worker: Worker | null = null;
  private readyPromise: Promise<{ info: BuildInfo; fonts: FontInfo[]; initMs: number }> | null = null;
  private readyPayload: { info: BuildInfo; fonts: FontInfo[]; initMs: number } | null = null;

  private readonly statusListeners = new Set<StatusListener>();
  private readonly crashListeners = new Set<CrashListener>();

  private readonly pendingRequests = new Map<number, PendingRequest<any>>();
  private readonly inFlightCompiles = new Map<number, InFlightCompile>();

  // Asset and font registry for crash/timeout replay
  private readonly assets = new Map<string, Uint8Array>();
  private readonly fonts: Uint8Array[] = [];

  constructor(opts?: PresentlibClientOptions) {
    this.timeoutMs = opts?.timeoutMs ?? 10_000;
    this.wasmUrl = opts?.wasmUrl;
    this.debug = opts?.debug ?? false;

    this.workerFactory =
      opts?.workerFactory ??
      (() =>
        new Worker(new URL("../worker/worker.ts", import.meta.url), {
          type: "module",
          name: this.debug ? "presentlib-debug" : "presentlib",
        }));

    void this.startWorker().catch(() => {
      // Handled in startWorker via setStatus("failed")
    });
  }

  /** Current lifecycle status of the compiler worker. */
  get status(): CompilerStatus {
    return this._status;
  }

  /**
   * Subscribe to status changes or crash events.
   * Returns an unsubscribe function.
   */
  on(event: "status", cb: StatusListener): () => void;
  on(event: "crash", cb: CrashListener): () => void;
  on(event: "status" | "crash", cb: StatusListener | CrashListener): () => void {
    if (event === "status") {
      const listener = cb as StatusListener;
      this.statusListeners.add(listener);
      return () => this.statusListeners.delete(listener);
    } else {
      const listener = cb as CrashListener;
      this.crashListeners.add(listener);
      return () => this.crashListeners.delete(listener);
    }
  }

  /**
   * Resolves once the compiler is ready and fonts are loaded.
   */
  async ready(): Promise<{ info: BuildInfo; fonts: FontInfo[]; initMs: number }> {
    if (this.isDisposed) {
      throw new Error("Client is disposed");
    }
    if (this._status === "failed") {
      throw new Error("Compiler initialisation failed. Call retry() to reload.");
    }
    if (this.readyPayload && this._status !== "loading" && this._status !== "recovering") {
      return this.readyPayload;
    }
    if (this.readyPromise) {
      return this.readyPromise;
    }
    throw new Error("Compiler worker is not available");
  }

  /**
   * Retries worker initialization after a "failed" status.
   */
  async retry(): Promise<{ info: BuildInfo; fonts: FontInfo[]; initMs: number }> {
    if (this.isDisposed) {
      throw new Error("Client is disposed");
    }
    this.setStatus("loading");
    try {
      const readyData = await this.startWorker();
      await this.replayRegistry();
      this.setStatus("idle");
      return readyData;
    } catch (err) {
      this.setStatus("failed");
      throw err;
    }
  }

  /**
   * Compiles HTML/CSS source into SVGs and diagnostics.
   * A newer in-flight compile request automatically supersedes older ones ({ kind: 'stale' }).
   */
  async compile(req: CompileRequest): Promise<CompileOutcome> {
    if (this.isDisposed) {
      throw new Error("Client is disposed");
    }
    if (this._status === "failed") {
      throw new Error("Compiler initialisation failed. Call retry() to reload.");
    }

    // Wait until ready if currently loading or recovering
    if (this._status === "loading" || this._status === "recovering") {
      await this.ready();
    }

    if (this.isDisposed) {
      throw new Error("Client is disposed");
    }

    const id = this.nextRequestId++;
    this.latestCompileRequestId = id;

    // Supersede any older in-flight compile requests immediately
    for (const [prevId, inFlight] of this.inFlightCompiles.entries()) {
      if (prevId < id) {
        if (inFlight.timeoutTimer) {
          clearTimeout(inFlight.timeoutTimer);
        }
        inFlight.resolve({ kind: "stale", requestId: prevId });
        this.inFlightCompiles.delete(prevId);
      }
    }

    if (this._status === "idle") {
      this.setStatus("compiling");
    }

    return new Promise<CompileOutcome>((resolve, reject) => {
      const timeoutTimer = setTimeout(() => {
        this.handleTimeout(id, "compile");
      }, this.timeoutMs);

      this.inFlightCompiles.set(id, { resolve, reject, timeoutTimer });

      const message: WorkerRequest = {
        type: "compile",
        id,
        request: req,
      };

      try {
        this.worker?.postMessage(message);
      } catch (err) {
        clearTimeout(timeoutTimer);
        this.inFlightCompiles.delete(id);
        reject(err instanceof Error ? err : new Error(String(err)));
      }
    });
  }

  /**
   * Compiles HTML into a binary PowerPoint (.pptx) file.
   */
  async exportPptx(req: CompileRequest): Promise<{ bytes: Uint8Array; diagnostics: Diagnostic[] }> {
    if (this.isDisposed) throw new Error("Client is disposed");
    if (this._status === "loading" || this._status === "recovering") {
      await this.ready();
    }
    if (this.isDisposed) throw new Error("Client is disposed");
    const res = await this.sendRequest<{ bytes: ArrayBuffer; diagnostics: Diagnostic[] }>({
      type: "pptx",
      request: req,
    });
    return {
      bytes: new Uint8Array(res.bytes),
      diagnostics: res.diagnostics ?? [],
    };
  }

  /**
   * Registers a binary asset (image, etc.) under the given path.
   * Bytes are copied before sending to allow worker replay.
   */
  async addAsset(path: string, bytes: Uint8Array): Promise<void> {
    if (this.isDisposed) throw new Error("Client is disposed");
    const copy = new Uint8Array(bytes);
    this.assets.set(path, copy);

    if (this._status !== "failed" && this.worker) {
      if (this._status === "loading" || this._status === "recovering") {
        await this.ready();
      }
      if (this.isDisposed) throw new Error("Client is disposed");
      const buffer = copy.buffer.slice(copy.byteOffset, copy.byteOffset + copy.byteLength) as ArrayBuffer;
      await this.sendRequest(
        {
          type: "addAsset",
          path,
          bytes: buffer,
        },
        [buffer]
      );
    }
  }

  /**
   * Removes a previously registered asset.
   */
  async removeAsset(path: string): Promise<boolean> {
    if (this.isDisposed) throw new Error("Client is disposed");
    this.assets.delete(path);
    if (this._status !== "failed" && this.worker) {
      if (this._status === "loading" || this._status === "recovering") {
        await this.ready();
      }
      if (this.isDisposed) throw new Error("Client is disposed");
      const res = await this.sendRequest<boolean | undefined>({
        type: "removeAsset",
        path,
      });
      return res ?? true;
    }
    return true;
  }

  /**
   * Clears all registered assets.
   */
  async clearAssets(): Promise<void> {
    if (this.isDisposed) throw new Error("Client is disposed");
    this.assets.clear();
    if (this._status !== "failed" && this.worker) {
      if (this._status === "loading" || this._status === "recovering") {
        await this.ready();
      }
      if (this.isDisposed) throw new Error("Client is disposed");
      await this.sendRequest({
        type: "clearAssets",
      });
    }
  }

  /**
   * Registers a custom font from bytes.
   * Bytes are copied before sending to allow worker replay.
   */
  async addFont(bytes: Uint8Array): Promise<FontInfo[]> {
    if (this.isDisposed) throw new Error("Client is disposed");
    const copy = new Uint8Array(bytes);
    this.fonts.push(copy);

    if (this._status !== "failed" && this.worker) {
      if (this._status === "loading" || this._status === "recovering") {
        await this.ready();
      }
      if (this.isDisposed) throw new Error("Client is disposed");
      const buffer = copy.buffer.slice(copy.byteOffset, copy.byteOffset + copy.byteLength) as ArrayBuffer;
      const res = await this.sendRequest<FontInfo[]>(
        {
          type: "addFont",
          bytes: buffer,
        },
        [buffer]
      );
      return res ?? [];
    }
    return [];
  }

  /**
   * Inspects layout geometry and slide node correspondence.
   */
  async inspect(req: CompileRequest): Promise<Inspection> {
    if (this.isDisposed) throw new Error("Client is disposed");
    if (this._status === "loading" || this._status === "recovering") {
      await this.ready();
    }
    if (this.isDisposed) throw new Error("Client is disposed");
    const res = await this.sendRequest<{ inspection: Inspection }>({
      type: "inspect",
      request: req,
    });
    return res.inspection;
  }

  /**
   * Crash test helper: sends debugTrap request to worker.
   */
  async debugTrap(): Promise<void> {
    const id = this.nextRequestId++;
    this.worker?.postMessage({ type: "debugTrap", id });
  }

  /**
   * Timeout test helper: sends debugHang request to worker.
   */
  async debugHang(): Promise<void> {
    const id = this.nextRequestId++;
    this.worker?.postMessage({ type: "debugHang", id });
  }

  /**
   * Disposes the client, terminates the worker, and rejects all in-flight requests.
   */
  dispose(): void {
    if (this.isDisposed) return;
    this.isDisposed = true;

    this.cleanupWorker();

    for (const [, pending] of this.pendingRequests.entries()) {
      if (pending.timeoutTimer) {
        clearTimeout(pending.timeoutTimer);
      }
      pending.reject(new Error("Client disposed"));
    }
    this.pendingRequests.clear();

    for (const [, inFlight] of this.inFlightCompiles.entries()) {
      if (inFlight.timeoutTimer) {
        clearTimeout(inFlight.timeoutTimer);
      }
      inFlight.reject(new Error("Client disposed"));
    }
    this.inFlightCompiles.clear();

    this.statusListeners.clear();
    this.crashListeners.clear();
    this.assets.clear();
    this.fonts.length = 0;
  }

  // --- Private Helpers ---

  private setStatus(newStatus: CompilerStatus): void {
    if (this._status !== newStatus) {
      this._status = newStatus;
      for (const listener of this.statusListeners) {
        try {
          listener(newStatus);
        } catch {
          // ignore listener errors
        }
      }
    }
  }

  private startWorker(): Promise<{ info: BuildInfo; fonts: FontInfo[]; initMs: number }> {
    this.cleanupWorker();

    try {
      this.worker = this.workerFactory();
    } catch (err) {
      this.setStatus("failed");
      return Promise.reject(err instanceof Error ? err : new Error(String(err)));
    }

    this.worker.addEventListener("message", this.handleWorkerMessage);
    this.worker.addEventListener("error", this.handleWorkerError);

    const initId = this.nextRequestId++;
    this.readyPromise = new Promise<{ info: BuildInfo; fonts: FontInfo[]; initMs: number }>((resolve, reject) => {
      const timeoutTimer = setTimeout(() => {
        this.pendingRequests.delete(initId);
        this.setStatus("failed");
        reject(new Error(`Worker initialisation timed out after ${this.timeoutMs}ms`));
      }, this.timeoutMs);

      this.pendingRequests.set(initId, {
        reqType: "init",
        resolve: (data: any) => {
          clearTimeout(timeoutTimer);
          this.readyPayload = data;
          this.setStatus("idle");
          resolve(data);
        },
        reject: (err: Error) => {
          clearTimeout(timeoutTimer);
          this.setStatus("failed");
          reject(err);
        },
      });
    });

    const initMessage: WorkerRequest = {
      type: "init",
      id: initId,
      wasmUrl: this.wasmUrl,
      debug: this.debug,
    };

    try {
      this.worker.postMessage(initMessage);
    } catch (err) {
      this.setStatus("failed");
      const error = err instanceof Error ? err : new Error(String(err));
      this.pendingRequests.get(initId)?.reject(error);
      this.pendingRequests.delete(initId);
    }

    return this.readyPromise;
  }

  private cleanupWorker(): void {
    if (this.worker) {
      this.worker.removeEventListener("message", this.handleWorkerMessage);
      this.worker.removeEventListener("error", this.handleWorkerError);
      this.worker.terminate();
      this.worker = null;
    }
  }

  private readonly handleWorkerMessage = (event: MessageEvent<WorkerResponse>): void => {
    const res = event.data;
    if (!res || typeof res !== "object" || typeof res.id !== "number") {
      return;
    }

    // 1. Check if it's a compile response
    if (res.type === "compiled") {
      const inFlight = this.inFlightCompiles.get(res.id);
      if (inFlight) {
        if (inFlight.timeoutTimer) {
          clearTimeout(inFlight.timeoutTimer);
        }
        this.inFlightCompiles.delete(res.id);

        if (res.id === this.latestCompileRequestId) {
          inFlight.resolve({
            kind: "ok",
            response: res.response,
            elapsedMs: res.elapsedMs,
            requestId: res.id,
          });
        } else {
          inFlight.resolve({
            kind: "stale",
            requestId: res.id,
          });
        }

        if (this.inFlightCompiles.size === 0 && this._status === "compiling") {
          this.setStatus("idle");
        }
      }
      return;
    }

    // 2. Check if it's a failure response
    if (res.type === "failure") {
      if (res.kind === "trap") {
        this.handleTrap(res.id, res.message, res.diagnostics);
        return;
      }

      if (res.kind === "load") {
        const pending = this.pendingRequests.get(res.id);
        if (pending) {
          if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
          this.pendingRequests.delete(res.id);
          pending.reject(new Error(`Failed to load WASM: ${res.message}`));
        }
        this.setStatus("failed");
        return;
      }

      // kind === "rejected"
      const inFlightCompile = this.inFlightCompiles.get(res.id);
      if (inFlightCompile) {
        if (inFlightCompile.timeoutTimer) clearTimeout(inFlightCompile.timeoutTimer);
        this.inFlightCompiles.delete(res.id);
        inFlightCompile.resolve({
          kind: "error",
          diagnostics: res.diagnostics ?? [
            {
              severity: "error",
              code: "rejected",
              message: res.message,
              file: null,
              line: null,
              column: null,
              slide: null,
              nodeId: null,
            },
          ],
          requestId: res.id,
        });
        if (this.inFlightCompiles.size === 0 && this._status === "compiling") {
          this.setStatus("idle");
        }
        return;
      }

      const pending = this.pendingRequests.get(res.id);
      if (pending) {
        if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
        this.pendingRequests.delete(res.id);
        pending.reject(new Error(res.message));
      }
      return;
    }

    // 3. Handle ready response
    if (res.type === "ready") {
      const pending = this.pendingRequests.get(res.id);
      if (pending) {
        this.pendingRequests.delete(res.id);
        pending.resolve({
          info: res.info,
          fonts: res.fonts,
          initMs: res.initMs,
        });
      }
      return;
    }

    // 4. Handle pptx response
    if (res.type === "pptx") {
      const pending = this.pendingRequests.get(res.id);
      if (pending) {
        if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
        this.pendingRequests.delete(res.id);
        pending.resolve({
          bytes: res.bytes,
          diagnostics: res.diagnostics,
        });
      }
      return;
    }

    // 5. Handle inspected response
    if (res.type === "inspected") {
      const pending = this.pendingRequests.get(res.id);
      if (pending) {
        if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
        this.pendingRequests.delete(res.id);
        pending.resolve({
          inspection: res.inspection,
        });
      }
      return;
    }

    // 6. Handle generic ok response
    if (res.type === "ok") {
      const pending = this.pendingRequests.get(res.id);
      if (pending) {
        if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
        this.pendingRequests.delete(res.id);
        pending.resolve(res.data);
      }
      return;
    }
  };

  private readonly handleWorkerError = (event: ErrorEvent): void => {
    this.handleTrap(0, event.message || "Web Worker error");
  };

  private handleTrap(requestId: number, message: string, diagnostics?: Diagnostic[]): void {
    this.crashCount++;

    // Resolve any compile requests that were in flight
    for (const [id, inFlight] of this.inFlightCompiles.entries()) {
      if (inFlight.timeoutTimer) {
        clearTimeout(inFlight.timeoutTimer);
      }
      if (id === requestId || id === this.latestCompileRequestId) {
        inFlight.resolve({
          kind: "error",
          diagnostics: diagnostics && diagnostics.length > 0 ? diagnostics : [
            {
              severity: "error",
              code: "internal-panic",
              message: message || "WebAssembly runtime trap (internal panic)",
              file: null,
              line: null,
              column: null,
              slide: null,
              nodeId: null,
            },
          ],
          requestId: id,
        });
      } else {
        inFlight.resolve({ kind: "stale", requestId: id });
      }
    }
    this.inFlightCompiles.clear();

    // Reject other pending requests
    for (const [, pending] of this.pendingRequests.entries()) {
      if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
      pending.reject(new Error(`Worker trapped: ${message}`));
    }
    this.pendingRequests.clear();

    // Trigger recovery
    void this.recover("trap");
    // After recover() has started: status is "recovering", so a listener that recompiles waits for the new worker.
    this.emitCrash("trap");
  }

  private handleTimeout(requestId: number, reqType: string): void {
    this.crashCount++;

    // If compile timed out
    const inFlight = this.inFlightCompiles.get(requestId);
    if (inFlight) {
      if (inFlight.timeoutTimer) clearTimeout(inFlight.timeoutTimer);
      this.inFlightCompiles.delete(requestId);

      inFlight.resolve({
        kind: "error",
        diagnostics: [
          {
            severity: "error",
            code: "compile-timeout",
            message: `Compilation timed out after ${this.timeoutMs}ms`,
            file: null,
            line: null,
            column: null,
            slide: null,
            nodeId: null,
          },
        ],
        requestId,
      });
    }

    // Resolve any older compiles as stale
    for (const [id, olderInFlight] of this.inFlightCompiles.entries()) {
      if (olderInFlight.timeoutTimer) clearTimeout(olderInFlight.timeoutTimer);
      olderInFlight.resolve({ kind: "stale", requestId: id });
    }
    this.inFlightCompiles.clear();

    // Reject other pending requests
    for (const [, pending] of this.pendingRequests.entries()) {
      if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
      pending.reject(new Error(`Request ${reqType} timed out after ${this.timeoutMs}ms`));
    }
    this.pendingRequests.clear();

    // Trigger recovery
    void this.recover("timeout");
    this.emitCrash("timeout");
  }

  private emitCrash(reason: string): void {
    for (const listener of this.crashListeners) {
      try {
        listener({ reason, count: this.crashCount });
      } catch {
        // ignore listener errors
      }
    }
  }

  private async recover(reason: string): Promise<void> {
    if (this.isDisposed) return;
    this.setStatus("recovering");

    try {
      await this.startWorker();
      await this.replayRegistry();
      this.setStatus("idle");
    } catch {
      this.setStatus("failed");
    }
  }

  private async replayRegistry(): Promise<void> {
    // Replay all registered assets
    for (const [path, bytes] of this.assets.entries()) {
      const copy = new Uint8Array(bytes);
      const buffer = copy.buffer.slice(copy.byteOffset, copy.byteOffset + copy.byteLength) as ArrayBuffer;
      await this.sendRequest(
        {
          type: "addAsset",
          path,
          bytes: buffer,
        },
        [buffer]
      );
    }

    // Replay all registered fonts
    for (const fontBytes of this.fonts) {
      const copy = new Uint8Array(fontBytes);
      const buffer = copy.buffer.slice(copy.byteOffset, copy.byteOffset + copy.byteLength) as ArrayBuffer;
      await this.sendRequest(
        {
          type: "addFont",
          bytes: buffer,
        },
        [buffer]
      );
    }
  }

  private sendRequest<T>(
    req: RequestPayload,
    transfer?: Transferable[]
  ): Promise<T> {
    if (this.isDisposed) {
      return Promise.reject(new Error("Client disposed"));
    }
    if (!this.worker) {
      return Promise.reject(new Error("Worker not available"));
    }

    const id = this.nextRequestId++;
    const fullRequest = { ...req, id } as WorkerRequest;

    return new Promise<T>((resolve, reject) => {
      const timeoutTimer = setTimeout(() => {
        this.pendingRequests.delete(id);
        reject(new Error(`Request ${req.type} timed out after ${this.timeoutMs}ms`));
      }, this.timeoutMs);

      this.pendingRequests.set(id, {
        reqType: req.type,
        resolve: (val: T) => {
          clearTimeout(timeoutTimer);
          resolve(val);
        },
        reject: (err: Error) => {
          clearTimeout(timeoutTimer);
          reject(err);
        },
        timeoutTimer,
      });

      try {
        if (transfer && transfer.length > 0) {
          this.worker?.postMessage(fullRequest, transfer);
        } else {
          this.worker?.postMessage(fullRequest);
        }
      } catch (err) {
        clearTimeout(timeoutTimer);
        this.pendingRequests.delete(id);
        reject(err instanceof Error ? err : new Error(String(err)));
      }
    });
  }
}
