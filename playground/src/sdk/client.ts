import type { LayerMode, PlaybackArtwork } from "../../../crates/presentlib-cli/src/player/player.mjs";

import type {
  BuildInfo,
  SdkInfo,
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

type ReadyPayload = { sdk?: SdkInfo; info: BuildInfo; fonts: FontInfo[]; initMs: number };

const MAX_REPLAY_FONT_BYTES = 64 * 1024 * 1024;
const MAX_REPLAY_FONT_FILES = 64;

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
  private readyPromise: Promise<ReadyPayload> | null = null;
  private readyPayload: ReadyPayload | null = null;

  private readonly statusListeners = new Set<StatusListener>();
  private readonly crashListeners = new Set<CrashListener>();

  private readonly pendingRequests = new Map<number, PendingRequest<any>>();
  private readonly inFlightCompiles = new Map<number, InFlightCompile>();

  // Asset and font registry for crash/timeout replay
  private assets = new Map<string, Uint8Array>();
  private readonly fonts: Array<{ bytes: Uint8Array; families: FontInfo[] }> = [];
  private fontRegistration: Promise<unknown> = Promise.resolve();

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

    void this.initializeWorker("loading").catch(() => {
      // The failed status is reported by initializeWorker.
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
  async ready(): Promise<ReadyPayload> {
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
  async retry(): Promise<ReadyPayload> {
    if (this.isDisposed) throw new Error("Client is disposed");
    return this.initializeWorker("loading");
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

  /** Compile an isolated, versioned request inside the existing worker. */
  async compileRequest(request: import("../../../crates/presentlib-node/spec").SdkRequest): Promise<import("../../../crates/presentlib-node/index").SdkResult> {
    if (this.isDisposed) throw new Error("Client is disposed");
    if (this._status === "loading" || this._status === "recovering") await this.ready();
    if (this.isDisposed) throw new Error("Client is disposed");
    return this.sendRequest({ type:"sdkCompile", json:JSON.stringify(request) });
  }

  /** Transfer the decoded PPTX from the worker while retaining the JSON-compatible compileRequest API. */
  async compileBinary(request: import("../../../crates/presentlib-node/spec").SdkRequest):
    Promise<Omit<import("../../../crates/presentlib-node/index").SdkResult, "pptxBase64"> & { pptx?: Uint8Array }> {
    const json = JSON.stringify(request);
    await this.ready();
    return this.sendRequest({ type: "sdkCompile", json, binary: true });
  }

  /**
   * Compiles HTML into a binary PowerPoint (.pptx) file.
   */
  async exportPptx(req: CompileRequest | { document: unknown }): Promise<{ bytes: Uint8Array; diagnostics: Diagnostic[] }> {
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
    const copy = new Uint8Array(bytes);
    await this.updateRegistry(
      () => this.sendAsset(path, copy),
      () => this.assets.set(path, copy),
    );
  }

  /** Removes a previously registered asset. */
  async removeAsset(path: string): Promise<boolean> {
    const removed = await this.updateRegistry(
      () => this.sendRequest<boolean>({ type: "removeAsset", path }),
      () => this.assets.delete(path),
    );
    return removed ?? true;
  }

  /** Clears all registered assets. */
  async clearAssets(): Promise<void> {
    await this.updateRegistry(
      () => this.sendRequest({ type: "clearAssets" }),
      () => this.assets.clear(),
    );
  }

  /** Replaces the binary asset registry as one validated worker operation. */
  async replaceAssets(assets: Readonly<Record<string, Uint8Array>>): Promise<void> {
    const copies = new Map(Object.entries(assets).map(([path, bytes]) => [path, new Uint8Array(bytes)]));
    await this.updateRegistry(() => {
      const transfers = [...copies].map(([path, bytes]) => ({ path, bytes: new Uint8Array(bytes).buffer }));
      return this.sendRequest({ type: "replaceAssets", assets: transfers }, transfers.map(entry => entry.bytes));
    }, () => { this.assets = copies; });
  }

  /** Registers a custom font, keeping a copy for worker recovery. */
  async addFont(bytes: Uint8Array): Promise<FontInfo[]> {
    if (bytes.length > MAX_REPLAY_FONT_BYTES) throw new Error("Custom font registration exceeds the session limit");
    const copy = new Uint8Array(bytes);
    const registration = this.fontRegistration.then(async () => {
      if (this.isDisposed) throw new Error("Client is disposed");
      const last = this.fonts.at(-1);
      if (last && last.bytes.length === copy.length && last.bytes.every((byte, index) => byte === copy[index])) {
        return last.families.map((family) => ({ ...family }));
      }
      if (this.fonts.length >= MAX_REPLAY_FONT_FILES
        || copy.length + this.fonts.reduce((total, font) => total + font.bytes.length, 0) > MAX_REPLAY_FONT_BYTES) {
        throw new Error("Custom font registration exceeds the session limit");
      }
      const families = await this.updateRegistry(() => this.sendFont(copy), () => undefined) ?? [];
      this.fonts.push({ bytes: copy, families: families.map((family) => ({ ...family })) });
      return families;
    });
    this.fontRegistration = registration.catch(() => undefined);
    return registration;
  }

  async preparePlayback(revision: number, index: number, mode: LayerMode): Promise<PlaybackArtwork> {
    return this.sendRequest<PlaybackArtwork>({
      type: "preparePlayback", revision, index, mode,
    });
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

  private initializeWorker(status: "loading" | "recovering"): Promise<ReadyPayload> {
    const promise: Promise<ReadyPayload> = this.startWorker()
      .then(async (data) => {
        this.checkInitialization(promise);
        await this.replayRegistry(promise);
        this.checkInitialization(promise);
        this.readyPayload = data;
        this.setStatus("idle");
        return data;
      })
      .catch((error: unknown) => {
        if (!this.isDisposed && this.readyPromise === promise) {
          this.cleanupWorker();
          this.setStatus("failed");
        }
        throw error;
      });
    this.readyPayload = null;
    this.readyPromise = promise;
    this.setStatus(status);
    return promise;
  }

  private checkInitialization(promise: Promise<ReadyPayload>): void {
    if (this.isDisposed) throw new Error("Client is disposed");
    if (this.readyPromise !== promise) throw new Error("Compiler initialisation superseded");
  }

  private startWorker(): Promise<ReadyPayload> {
    this.cleanupWorker();

    try {
      this.worker = this.workerFactory();
    } catch (err) {
      return Promise.reject(err instanceof Error ? err : new Error(String(err)));
    }

    const worker = this.worker;
    worker.addEventListener("message", this.handleWorkerMessage);
    worker.addEventListener("error", this.handleWorkerError);
    const id = this.nextRequestId++;

    return new Promise<ReadyPayload>((resolve, reject) => {
      const timeoutTimer = setTimeout(() => {
        this.takePendingRequest(id)?.reject(
          new Error(`Worker initialisation timed out after ${this.timeoutMs}ms`),
        );
      }, this.timeoutMs);
      this.pendingRequests.set(id, { reqType: "init", resolve, reject, timeoutTimer });
      try {
        worker.postMessage({ type: "init", id, wasmUrl: this.wasmUrl, debug: this.debug });
      } catch (err) {
        this.takePendingRequest(id)?.reject(err instanceof Error ? err : new Error(String(err)));
      }
    });
  }

  private cleanupWorker(): void {
    if (this.worker) {
      this.worker.removeEventListener("message", this.handleWorkerMessage);
      this.worker.removeEventListener("error", this.handleWorkerError);
      this.worker.terminate();
      this.worker = null;
    }
  }

  private takePendingRequest(id: number): PendingRequest<any> | undefined {
    const pending = this.pendingRequests.get(id);
    if (pending) {
      if (pending.timeoutTimer) clearTimeout(pending.timeoutTimer);
      this.pendingRequests.delete(id);
    }
    return pending;
  }

  private takeInFlightCompile(id: number): InFlightCompile | undefined {
    const inFlight = this.inFlightCompiles.get(id);
    if (inFlight) {
      if (inFlight.timeoutTimer) clearTimeout(inFlight.timeoutTimer);
      this.inFlightCompiles.delete(id);
    }
    return inFlight;
  }

  private readonly handleWorkerMessage = (event: MessageEvent<WorkerResponse>): void => {
    const res = event.data;
    if (!res || typeof res !== "object" || typeof res.id !== "number") {
      return;
    }

    switch (res.type) {
      case "compiled":
        this.handleCompiled(res);
        break;
      case "failure":
        this.handleFailure(res);
        break;
      case "ready":
        this.takePendingRequest(res.id)?.resolve({
          info: res.info,
          sdk: res.sdk,
          fonts: res.fonts,
          initMs: res.initMs,
        });
        break;
      case "pptx":
        this.takePendingRequest(res.id)?.resolve({
          bytes: res.bytes,
          diagnostics: res.diagnostics,
        });
        break;
      case "inspected":
        this.takePendingRequest(res.id)?.resolve({ inspection: res.inspection });
        break;
      case "ok":
        this.takePendingRequest(res.id)?.resolve(res.data);
        break;
    }
  };

  private handleCompiled(res: Extract<WorkerResponse, { type: "compiled" }>): void {
    const inFlight = this.takeInFlightCompile(res.id);
    if (!inFlight) return;

    const outcome: CompileOutcome = res.id === this.latestCompileRequestId
      ? { kind: "ok", response: res.response, elapsedMs: res.elapsedMs, requestId: res.id }
      : { kind: "stale", requestId: res.id };
    this.finishCompile(inFlight, outcome);
  }

  private handleFailure(res: Extract<WorkerResponse, { type: "failure" }>): void {
    if (res.kind === "trap") {
      this.handleTrap(res.id, res.message, res.diagnostics);
      return;
    }
    if (res.kind === "load") {
      const pending = this.takePendingRequest(res.id);
      pending?.reject(new Error(`Failed to load WASM: ${res.message}`));
      if (pending?.reqType !== "init") this.setStatus("failed");
      return;
    }

    const inFlight = this.takeInFlightCompile(res.id);
    if (!inFlight) {
      this.takePendingRequest(res.id)?.reject(new Error(res.message));
      return;
    }
    this.finishCompile(inFlight, {
      kind: "error",
      diagnostics: res.diagnostics ?? [{
        severity: "error",
        code: "rejected",
        message: res.message,
        file: null,
        line: null,
        column: null,
        slide: null,
        nodeId: null,
      }],
      requestId: res.id,
    });
  }

  private finishCompile(inFlight: InFlightCompile, outcome: CompileOutcome): void {
    inFlight.resolve(outcome);
    if (this.inFlightCompiles.size === 0 && this._status === "compiling") {
      this.setStatus("idle");
    }
  }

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

    if (this._status === "loading" || this._status === "recovering") {
      this.cleanupWorker();
      this.setStatus("failed");
      return;
    }
    this.recover();
    // After recover() has started: status is "recovering", so a listener that recompiles waits for the new worker.
    this.emitCrash("trap");
  }

  private handleTimeout(requestId: number, reqType: string): void {
    this.crashCount++;

    // If compile timed out
    const inFlight = this.takeInFlightCompile(requestId);
    if (inFlight) {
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

    // A missing module must fail initialization rather than cause an infinite restart loop.
    if (this._status === "loading" || this._status === "recovering") {
      this.cleanupWorker();
      this.setStatus("failed");
      return;
    }
    this.recover();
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

  private recover(): void {
    if (this.isDisposed) return;
    void this.initializeWorker("recovering").catch(() => {
      // The failed status is reported by initializeWorker.
    });
  }

  private async updateRegistry<T>(send: () => Promise<T>, commit: () => void): Promise<T | undefined> {
    if (this.isDisposed) throw new Error("Client is disposed");
    let result: T | undefined;
    if (this._status !== "failed" && this.worker) {
      if (this._status === "loading" || this._status === "recovering") {
        await this.ready();
      }
      result = await send();
    }
    if (this.isDisposed) throw new Error("Client is disposed");
    commit();
    return result;
  }

  private async replayRegistry(initialization: Promise<ReadyPayload>): Promise<void> {
    for (const [path, bytes] of this.assets) {
      this.checkInitialization(initialization);
      await this.sendAsset(path, bytes);
    }
    for (const { bytes } of this.fonts) {
      this.checkInitialization(initialization);
      await this.sendFont(bytes);
    }
  }

  private sendAsset(path: string, bytes: Uint8Array): Promise<void> {
    const buffer = new Uint8Array(bytes).buffer;
    return this.sendRequest({ type: "addAsset", path, bytes: buffer }, [buffer]);
  }

  private sendFont(bytes: Uint8Array): Promise<FontInfo[]> {
    const buffer = new Uint8Array(bytes).buffer;
    return this.sendRequest({ type: "addFont", bytes: buffer }, [buffer]);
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
        this.handleTimeout(id, req.type);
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
