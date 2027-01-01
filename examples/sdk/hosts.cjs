// Run inside the staged package environment. Browser uses the real SDK worker.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const { createRequire } = require("node:module");

async function main() {
  const [stage, inputs, output] = process.argv.slice(2).map((p) => path.resolve(p));
  const sdk = createRequire(path.join(stage, "runner.cjs"))("@presentlib/native");
  const cases = fs
    .readdirSync(inputs)
    .filter((p) => p.endsWith(".json"))
    .sort();
  const write = (host, name, report) => {
    fs.mkdirSync(path.join(output, host), { recursive: true });
    fs.writeFileSync(path.join(output, host, name), JSON.stringify(report));
  };
  for (const name of cases) {
    const json = fs.readFileSync(path.join(inputs, name), "utf8");
    let completed = false;
    const pending = sdk.compile(JSON.parse(json)).then((result) => {
      completed = true;
      return result;
    });
    assert.equal(completed, false);
    const report = await pending;
    assert.equal(sdk.capabilities().schemaVersion, 1);
    assert.equal(sdk.capabilities().scripts, false);
    assert.equal(report.ok, !name.startsWith("bad-"), name + JSON.stringify(report.diagnostics));
    write("node", name, report);
  }
  const asyncDeck = new sdk.Presentation("Async metrics");
  const jobs = 24;
  for (let i = 0; i < jobs; i++)
    asyncDeck.addSlide("overview" + i).addTitle("title" + i, "Asynchronous metrics " + i);
  // A zero-delay timer can miss a short job on coarse Windows clocks.
  // Schedule a check-phase callback after submitting a real native request.
  const active = asyncDeck.compile({ outputs: ["svg", "layout"] });
  let progressed = false;
  const tick = setImmediate(() => { progressed = true; });
  const preview = await active.finally(() => clearImmediate(tick));
  assert.ok(preview.ok, JSON.stringify(preview.diagnostics));
  assert.equal(preview.svgs.length, jobs);
  assert.ok(progressed, "event loop stayed blocked throughout a 24-slide export");
  if (process.env.SDK_NATIVE_ONLY === "1") return;
  const workspace = path.resolve(__dirname, "../../playground");
  const tool = createRequire(path.join(workspace, "package.json"));
  const { createServer } = await import(require("node:url").pathToFileURL(tool.resolve("vite")).href);
  const server = await createServer({
    root: workspace,
    optimizeDeps: { include: ["@bjorn3/browser_wasi_shim"] },
    server: { host: "127.0.0.1", port: 0 },
  });
  await server.listen();
  let browser;
  try {
    browser = await tool("playwright").chromium.launch({
      headless: true,
      ...(process.env.SDK_CHANNEL ? { channel: process.env.SDK_CHANNEL } : {}),
    });
    const page = await browser.newPage();
    page.on("pageerror", (e) => console.error(e.message));
    page.on("console", (msg) => {
      if (msg.type() === "error") console.error(msg.text());
    });
    await page.goto(server.resolvedUrls.local[0] + "@vite/client");
    await page.evaluate(async () => {
      const { PresentlibClient } = await import("/src/sdk/client.ts");
      window.sdk = new PresentlibClient();
      await window.sdk.ready();
    });
    for (const name of cases) {
      const request = JSON.parse(fs.readFileSync(path.join(inputs, name), "utf8"));
      const report = await page.evaluate((input) => window.sdk.compileRequest(input), request);
      write("browser", name, report);
      assert.equal(report.ok, !name.startsWith("bad-"), name + JSON.stringify(report.diagnostics));
    }
    const scripts = await page.evaluate(async () => {
      const result = await window.sdk.compile({
        entry: "deck.html",
        files: {
          "deck.html": "<deck><script>const n = 12;</script><slide><p>Growth {{ n }}</p></slide></deck>",
        },
        scriptMode: "isolated",
      });
      return result.kind === "ok" && result.response.svgs[0].includes("12");
    });
    assert.ok(scripts, "isolated script control");
    console.log(cases.length + " browser and Node requests, isolated script passed");
  } finally {
    await browser?.close();
    await server.close();
  }
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
