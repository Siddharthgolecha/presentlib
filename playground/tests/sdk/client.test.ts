import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { PresentlibClient } from "../../src/sdk/client.js";
import type { CompileRequest, CompilerStatus } from "../../src/sdk/types.js";
import { FakeWorker } from "./fake-worker.js";

describe("PresentlibClient with FakeWorker", () => {
  beforeEach(() => {
    FakeWorker.reset();
  });

  afterEach(() => {
    FakeWorker.reset();
  });

  function createClient(opts?: { timeoutMs?: number; debug?: boolean }): PresentlibClient {
    return new PresentlibClient({
      timeoutMs: opts?.timeoutMs ?? 200,
      debug: opts?.debug,
      workerFactory: () => new FakeWorker() as unknown as Worker,
    });
  }

  const sampleRequest: CompileRequest = {
    entry: "deck.html",
    files: {
      "deck.html": "<div class='slide'><h1>Slide 1</h1></div>",
    },
  };

  it("initializes and transitions status from loading to idle", async () => {
    const statuses: CompilerStatus[] = [];
    const client = createClient();
    client.on("status", (s) => statuses.push(s));

    const readyInfo = await client.ready();
    expect(readyInfo.info.version).toBe("0.1.0");
    expect(readyInfo.fonts.length).toBeGreaterThan(0);
    expect(client.status).toBe("idle");
    expect(statuses).toContain("idle");

    client.dispose();
  });

  it("stale-result discarding with rapid requests", async () => {
    const client = createClient();
    await client.ready();

    // Set first compile to take 80ms, but we immediately send a second compile
    const worker = FakeWorker.instances[0]!;
    worker.config.compileDelayMs = 80;

    const compilePromise1 = client.compile({
      entry: "deck.html",
      files: { "deck.html": "<h1>Old</h1>" },
    });

    // Fire second request almost immediately
    const compilePromise2 = client.compile({
      entry: "deck.html",
      files: { "deck.html": "<h1>New</h1>" },
    });

    const [outcome1, outcome2] = await Promise.all([compilePromise1, compilePromise2]);

    expect(outcome1.kind).toBe("stale");
    expect(outcome2.kind).toBe("ok");
    if (outcome2.kind === "ok") {
      expect(outcome2.response.ok).toBe(true);
    }

    client.dispose();
  });

  it("timeout -> terminate -> recreate -> replay assets and fonts", async () => {
    const crashEvents: { reason: string; count: number }[] = [];
    const statuses: CompilerStatus[] = [];

    // Worker 1 hangs on compile
    FakeWorker.nextInstanceConfig = { shouldHangOnCompile: true };
    const client = createClient({ timeoutMs: 60 });
    client.on("crash", (ev) => crashEvents.push(ev));
    client.on("status", (s) => statuses.push(s));

    await client.ready();
    const worker1 = FakeWorker.instances[0]!;

    // Register asset and font
    const assetBytes = new Uint8Array([1, 2, 3, 4]);
    const fontBytes = new Uint8Array([10, 20, 30, 40]);
    await client.addAsset("images/logo.png", assetBytes);
    await client.addFont(fontBytes);

    expect(worker1.assetRegistry.has("images/logo.png")).toBe(true);
    expect(worker1.fontRegistry.length).toBe(1);

    // Prepare next worker instance config for after timeout recovery
    FakeWorker.nextInstanceConfig = { shouldHangOnCompile: false };

    // Trigger compile which will time out
    const outcome = await client.compile(sampleRequest);

    expect(outcome.kind).toBe("error");
    if (outcome.kind === "error") {
      expect(outcome.diagnostics[0]?.code).toBe("compile-timeout");
      expect(outcome.diagnostics[0]?.severity).toBe("error");
    }

    expect(worker1.isTerminated).toBe(true);
    expect(crashEvents).toHaveLength(1);
    expect(crashEvents[0]?.reason).toBe("timeout");

    // Wait for recovery to complete
    await vi.waitFor(() => {
      expect(client.status).toBe("idle");
    });

    expect(FakeWorker.instances.length).toBe(2);
    const worker2 = FakeWorker.instances[1]!;

    // Verify assets and fonts were replayed into the recreated worker
    expect(worker2.assetRegistry.has("images/logo.png")).toBe(true);
    expect(worker2.fontRegistry.length).toBe(1);

    // Next compile on recovered worker should succeed
    const nextOutcome = await client.compile(sampleRequest);
    expect(nextOutcome.kind).toBe("ok");

    client.dispose();
  });

  it("trap recovery then successful next compile", async () => {
    const crashEvents: { reason: string; count: number }[] = [];

    // Worker 1 traps on compile
    FakeWorker.nextInstanceConfig = {
      shouldTrapOnCompile: true,
      trapErrorMessage: "unreachable executed in layout engine",
    };

    const client = createClient();
    client.on("crash", (ev) => crashEvents.push(ev));

    await client.ready();
    const worker1 = FakeWorker.instances[0]!;

    // Configure next worker to be healthy
    FakeWorker.nextInstanceConfig = { shouldTrapOnCompile: false };

    const outcome = await client.compile(sampleRequest);
    expect(outcome.kind).toBe("error");
    if (outcome.kind === "error") {
      expect(outcome.diagnostics[0]?.code).toBe("internal-panic");
      expect(outcome.diagnostics[0]?.message).toContain("unreachable");
    }

    expect(worker1.isTerminated).toBe(true);
    expect(crashEvents).toHaveLength(1);
    expect(crashEvents[0]?.reason).toBe("trap");

    // Wait for recovery
    await vi.waitFor(() => {
      expect(client.status).toBe("idle");
    });

    expect(FakeWorker.instances.length).toBe(2);
    const nextOutcome = await client.compile(sampleRequest);
    expect(nextOutcome.kind).toBe("ok");

    client.dispose();
  });

  it("replays accepted assets and fonts after worker rejections", async () => {
    const rejectRegistration = (req: { bytes: ArrayBuffer }) => new Uint8Array(req.bytes)[0] === 0;
    FakeWorker.nextInstanceConfig = { shouldTrapOnCompile: true, rejectRegistration };
    const client = createClient();
    await client.ready();
    await client.addAsset("logo.png", new Uint8Array([1]));
    await client.addFont(new Uint8Array([2]));
    await expect(client.addAsset("logo.png", new Uint8Array([0]))).rejects.toThrow("Rejected registration");
    await expect(client.addFont(new Uint8Array([0]))).rejects.toThrow("Rejected registration");

    FakeWorker.nextInstanceConfig = { rejectRegistration };
    expect((await client.compile(sampleRequest)).kind).toBe("error");
    await vi.waitFor(() => expect(client.status).toBe("idle"), { timeout: 300 });
    const worker = FakeWorker.instances[1]!;
    expect(new Uint8Array(worker.assetRegistry.get("logo.png")!)).toEqual(new Uint8Array([1]));
    expect(worker.fontRegistry.map((bytes) => [...new Uint8Array(bytes)])).toEqual([[2]]);
    client.dispose();
  });

  it("registers consecutive identical fonts once, including overlapping calls", async () => {
    const client = createClient();
    await client.ready();
    const bytes = Uint8Array.of(2);
    const [first, second] = await Promise.all([client.addFont(bytes), client.addFont(bytes)]);
    expect(second).toEqual(first);
    expect(FakeWorker.instances[0]!.fontRegistry).toHaveLength(1);
    client.dispose();
  });

  it("bounds the number of fonts kept for recovery", async () => {
    const client = createClient();
    await client.ready();
    for (let index = 1; index <= 64; index++) await client.addFont(Uint8Array.of(index));
    await expect(client.addFont(Uint8Array.of(65))).rejects.toThrow("session limit");
    expect(FakeWorker.instances[0]!.fontRegistry).toHaveLength(64);
    client.dispose();
  });

  it("waits for registry replay before recompiling after a trap", async () => {
    FakeWorker.nextInstanceConfig = { shouldTrapOnCompile: true };
    const client = createClient();
    await client.ready();
    await client.addAsset("logo.png", new Uint8Array([1]));
    await client.addFont(new Uint8Array([2]));

    FakeWorker.nextInstanceConfig = {};
    const recovered = new Promise<void>((resolve, reject) => {
      client.on("crash", () => {
        void client.compile(sampleRequest).then((outcome) => {
          expect(outcome.kind).toBe("ok");
        }).then(resolve, reject);
      });
    });
    expect((await client.compile(sampleRequest)).kind).toBe("error");
    await recovered;
    expect(FakeWorker.instances[1]!.receivedMessages.map((message) => message.type))
      .toEqual(["init", "addAsset", "addFont", "compile"]);
    client.dispose();
  });

  it("init failure then retry success", async () => {
    FakeWorker.nextInstanceConfig = {
      shouldFailInit: true,
      initErrorMessage: "Out of memory during WASM instantiation",
    };

    const client = createClient();

    await expect(client.ready()).rejects.toThrow("Out of memory during WASM instantiation");
    expect(client.status).toBe("failed");

    // Compiling should fail immediately
    await expect(client.compile(sampleRequest)).rejects.toThrow("Compiler initialisation failed");

    // Fix worker config and retry
    FakeWorker.nextInstanceConfig = { shouldFailInit: false };
    const readyData = await client.retry();

    expect(readyData.info.version).toBe("0.1.0");
    expect(client.status).toBe("idle");

    const outcome = await client.compile(sampleRequest);
    expect(outcome.kind).toBe("ok");

    client.dispose();
  });

  it("status transitions correctly through loading, idle, compiling, recovering", async () => {
    const statuses: CompilerStatus[] = [];
    const client = createClient();
    client.on("status", (s) => statuses.push(s));

    await client.ready();
    expect(client.status).toBe("idle");

    const compilePromise = client.compile(sampleRequest);
    expect(client.status).toBe("compiling");

    await compilePromise;
    expect(client.status).toBe("idle");

    expect(statuses).toEqual(["idle", "compiling", "idle"]);

    client.dispose();
  });

  it("dispose rejects all pending requests", async () => {
    FakeWorker.nextInstanceConfig = { shouldHangOnCompile: true };
    const client = createClient({ timeoutMs: 10_000 });

    await client.ready();
    const compilePromise = client.compile(sampleRequest);

    client.dispose();

    await expect(compilePromise).rejects.toThrow("Client disposed");
    expect(FakeWorker.instances[0]!.isTerminated).toBe(true);
  });

  it("maintains monotonically increasing request IDs", async () => {
    const client = createClient();
    await client.ready();

    await client.addAsset("asset1.png", new Uint8Array([1]));
    await client.compile(sampleRequest);
    await client.exportPptx(sampleRequest);
    await client.inspect(sampleRequest);

    const worker = FakeWorker.instances[0]!;
    const ids = worker.receivedMessages.map((m) => m.id);

    expect(ids.length).toBeGreaterThanOrEqual(4);
    for (let i = 1; i < ids.length; i++) {
      expect(ids[i]!).toBeGreaterThan(ids[i - 1]!);
    }

    client.dispose();
  });

  it("transferred buffers are copied and preserved for replay", async () => {
    const client = createClient();
    await client.ready();

    const originalData = new Uint8Array([100, 101, 102, 103]);
    await client.addAsset("icon.png", originalData);

    // Mutate the original buffer after adding
    originalData[0] = 255;

    // Force a trap and recovery
    FakeWorker.nextInstanceConfig = { shouldTrapOnCompile: true };
    const worker1 = FakeWorker.instances[0]!;
    worker1.config.shouldTrapOnCompile = true;

    FakeWorker.nextInstanceConfig = { shouldTrapOnCompile: false };

    await client.compile(sampleRequest);

    await vi.waitFor(() => {
      expect(client.status).toBe("idle");
    });

    const worker2 = FakeWorker.instances[1]!;
    const replayedBuffer = worker2.assetRegistry.get("icon.png")!;
    expect(replayedBuffer).toBeDefined();

    const replayedArray = new Uint8Array(replayedBuffer);
    // The replayed copy should have the original 100, not 255
    expect(replayedArray[0]).toBe(100);
    expect(replayedArray[1]).toBe(101);

    client.dispose();
  });

  it("supports PPTX export and Inspect", async () => {
    const client = createClient();
    await client.ready();

    const pptxResult = await client.exportPptx(sampleRequest);
    expect(pptxResult.bytes.byteLength).toBe(4);
    expect(pptxResult.diagnostics).toEqual([]);

    const inspection = await client.inspect(sampleRequest);
    expect(inspection.slides.length).toBe(1);
    expect(inspection.slides[0]?.nodes[0]?.id).toBe("title");

    client.dispose();
  });

  it("supports removing and clearing assets", async () => {
    const client = createClient();
    await client.ready();

    await client.addAsset("a.png", new Uint8Array([1]));
    await client.addAsset("b.png", new Uint8Array([2]));

    const worker = FakeWorker.instances[0]!;
    expect(worker.assetRegistry.size).toBe(2);

    const removed = await client.removeAsset("a.png");
    expect(removed).toBe(true);
    expect(worker.assetRegistry.size).toBe(1);

    await client.clearAssets();
    expect(worker.assetRegistry.size).toBe(0);

    client.dispose();
  });
});
