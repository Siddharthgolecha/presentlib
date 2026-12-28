import type {
  BuildInfo,
  CompileResponse,
  FontInfo,
  Inspection,
  WorkerRequest,
  WorkerResponse,
} from "../../src/sdk/types.js";

export interface FakeWorkerConfig {
  shouldFailInit?: boolean;
  initErrorMessage?: string;
  initDelayMs?: number;
  compileDelayMs?: number;
  shouldTrapOnCompile?: boolean;
  trapErrorMessage?: string;
  shouldHangOnCompile?: boolean;
  customCompileResponse?: (req: WorkerRequest) => CompileResponse;
  rejectRegistration?: (req: Extract<WorkerRequest, { type: "addAsset" | "addFont" }>) => boolean;
}

export class FakeWorker implements EventTarget {
  static instances: FakeWorker[] = [];
  static nextInstanceConfig: FakeWorkerConfig = {};

  readonly id: number;
  readonly config: FakeWorkerConfig;
  readonly receivedMessages: WorkerRequest[] = [];
  readonly assetRegistry = new Map<string, ArrayBuffer>();
  readonly fontRegistry: ArrayBuffer[] = [];

  isTerminated = false;

  private messageListeners = new Set<(ev: MessageEvent<WorkerResponse>) => void>();
  private errorListeners = new Set<(ev: ErrorEvent) => void>();

  constructor() {
    this.id = FakeWorker.instances.length + 1;
    this.config = { ...FakeWorker.nextInstanceConfig };
    FakeWorker.instances.push(this);
  }

  static reset(): void {
    FakeWorker.instances = [];
    FakeWorker.nextInstanceConfig = {};
  }

  addEventListener(type: string, listener: EventListenerOrEventListenerObject): void {
    if (type === "message") {
      this.messageListeners.add(listener as (ev: MessageEvent<WorkerResponse>) => void);
    } else if (type === "error") {
      this.errorListeners.add(listener as (ev: ErrorEvent) => void);
    }
  }

  removeEventListener(type: string, listener: EventListenerOrEventListenerObject): void {
    if (type === "message") {
      this.messageListeners.delete(listener as (ev: MessageEvent<WorkerResponse>) => void);
    } else if (type === "error") {
      this.errorListeners.delete(listener as (ev: ErrorEvent) => void);
    }
  }

  dispatchEvent(_event: Event): boolean {
    return true;
  }

  postMessage(message: WorkerRequest, _transfer?: Transferable[]): void {
    if (this.isTerminated) return;
    this.receivedMessages.push(message);

    this.processRequest(message);
  }

  terminate(): void {
    this.isTerminated = true;
  }

  emitMessage(data: WorkerResponse): void {
    if (this.isTerminated) return;
    const event = new MessageEvent("message", { data });
    for (const listener of this.messageListeners) {
      listener(event);
    }
  }

  emitError(message: string): void {
    if (this.isTerminated) return;
    const event = new ErrorEvent("error", { message });
    for (const listener of this.errorListeners) {
      listener(event);
    }
  }

  private processRequest(req: WorkerRequest): void {
    if (req.type === "init") {
      const delay = this.config.initDelayMs ?? 0;
      setTimeout(() => {
        if (this.isTerminated) return;
        if (this.config.shouldFailInit) {
          this.emitMessage({
            type: "failure",
            id: req.id,
            kind: "load",
            message: this.config.initErrorMessage ?? "Failed to instantiate WebAssembly module",
          });
        } else {
          const info: BuildInfo = {
            version: "0.1.0",
            commit: "abcdef1",
            profile: "release",
            target: "wasm32-unknown-unknown",
          };
          const fonts: FontInfo[] = [
            {
              family: "Liberation Sans",
              weight: 400,
              italic: false,
              monospaced: false,
              source: "bundled",
              bytes: 12345,
            },
          ];
          this.emitMessage({
            type: "ready",
            id: req.id,
            info,
            fonts,
            initMs: 15.5,
          });
        }
      }, delay);
      return;
    }

    if (req.type === "compile") {
      if (this.config.shouldHangOnCompile) {
        // Never respond
        return;
      }

      const delay = this.config.compileDelayMs ?? 0;
      setTimeout(() => {
        if (this.isTerminated) return;
        if (this.config.shouldTrapOnCompile) {
          this.emitMessage({
            type: "failure",
            id: req.id,
            kind: "trap",
            message: this.config.trapErrorMessage ?? "unreachable executed",
          });
          return;
        }

        const defaultResponse: CompileResponse = {
          ok: true,
          svgs: ["<svg><text>Slide 1</text></svg>"],
          diagnostics: [],
          slideCount: 1,
          width: 960,
          height: 540,
          title: "Test Deck",
          timings: {
            parseMs: 1,
            styleMs: 2,
            layoutMs: 3,
            svgMs: 4,
            totalMs: 10,
          },
          fonts: {
            used: ["Liberation Sans"],
            substituted: [],
          },
        };

        const response = this.config.customCompileResponse
          ? this.config.customCompileResponse(req)
          : defaultResponse;

        this.emitMessage({
          type: "compiled",
          id: req.id,
          response,
          elapsedMs: 12.3,
        });
      }, delay);
      return;
    }

    if ((req.type === "addAsset" || req.type === "addFont") && this.config.rejectRegistration?.(req)) {
      this.emitMessage({ type: "failure", id: req.id, kind: "rejected", message: "Rejected registration" });
      return;
    }

    if (req.type === "addAsset") {
      this.assetRegistry.set(req.path, req.bytes);
      setTimeout(() => {
        if (this.isTerminated) return;
        this.emitMessage({
          type: "ok",
          id: req.id,
        });
      }, 0);
      return;
    }

    if (req.type === "removeAsset") {
      const removed = this.assetRegistry.delete(req.path);
      setTimeout(() => {
        if (this.isTerminated) return;
        this.emitMessage({
          type: "ok",
          id: req.id,
          data: removed,
        });
      }, 0);
      return;
    }

    if (req.type === "clearAssets") {
      this.assetRegistry.clear();
      setTimeout(() => {
        if (this.isTerminated) return;
        this.emitMessage({
          type: "ok",
          id: req.id,
        });
      }, 0);
      return;
    }

    if (req.type === "addFont") {
      this.fontRegistry.push(req.bytes);
      const fontInfo: FontInfo = {
        family: "CustomFont",
        weight: 400,
        italic: false,
        monospaced: false,
        source: "user",
        bytes: req.bytes.byteLength,
      };
      setTimeout(() => {
        if (this.isTerminated) return;
        this.emitMessage({
          type: "ok",
          id: req.id,
          data: [fontInfo],
        });
      }, 0);
      return;
    }

    if (req.type === "pptx") {
      setTimeout(() => {
        if (this.isTerminated) return;
        const dummyBuffer = new Uint8Array([80, 75, 3, 4]).buffer;
        this.emitMessage({
          type: "pptx",
          id: req.id,
          bytes: dummyBuffer,
          diagnostics: [],
        });
      }, 0);
      return;
    }

    if (req.type === "inspect") {
      setTimeout(() => {
        if (this.isTerminated) return;
        const inspection: Inspection = {
          slides: [
            {
              index: 0,
              width: 960,
              height: 540,
              nodes: [
                {
                  id: "title",
                  tag: "h1",
                  line: 1,
                  column: 1,
                  x: 50,
                  y: 50,
                  width: 400,
                  height: 60,
                  kind: "heading",
                },
              ],
            },
          ],
        };
        this.emitMessage({
          type: "inspected",
          id: req.id,
          inspection,
        });
      }, 0);
      return;
    }

    if (req.type === "debugTrap") {
      this.emitMessage({
        type: "failure",
        id: req.id,
        kind: "trap",
        message: "unreachable",
      });
      return;
    }

    if (req.type === "debugHang") {
      // simulate hang
      return;
    }
  }
}
