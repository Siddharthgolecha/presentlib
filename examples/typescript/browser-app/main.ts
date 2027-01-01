import { categories, values } from "./sales.js";
import { BrowserCompiler, CompileError, Deck, chart, h1, image } from "@presentlib/browser";

const button = document.querySelector("button")!;
const preview = document.querySelector("img")!;
const download = document.querySelector("a")!;
const status = document.querySelector("output")!;
const heading = document.querySelector<HTMLInputElement>("#heading")!;
const logo = document.querySelector<HTMLInputElement>("#logo")!;
const compiler = new BrowserCompiler({
  workerUrl: new URL("sdk/runtime/worker.js", document.baseURI),
});

function salesChart(values: readonly number[]) {
  return chart({ categories, series: [{ name: "Revenue", values: [...values] }] },
    { id: "sales", height: 210 });
}

async function generate() {
  button.disabled = true;
  status.textContent = "Compiling...";
  for (const target of [preview, download]) {
    target.hidden = true;
    URL.revokeObjectURL(target instanceof HTMLImageElement ? target.src : target.href);
  }
  try {
    const deck = new Deck("Report");
    const slide = deck.addSlide("report").add(h1(heading.value, { id: "heading" }), salesChart(values));
    const file = logo.files?.[0];
    const assets: Record<string, Uint8Array> = {};
    if (file) {
      const path = file.type === "image/png" ? "logo.png" : "logo.jpg";
      assets[path] = new Uint8Array(await file.arrayBuffer());
      slide.add(image(path, { width: 75, height: 50 }));
    }
    const result = await deck.compile({ compiler, assets, outputs: ["svg", "pptx", "layout"] });
    preview.src = URL.createObjectURL(new Blob([result.svgs![0]], { type: "image/svg+xml" }));
    download.href = URL.createObjectURL(result.pptxBlob());
    preview.hidden = download.hidden = false;
    status.textContent = result.diagnostics.map(d => d.message).join("\n") || "Ready";
  } catch (error) {
    status.textContent = error instanceof CompileError
      ? error.diagnostics.map(d => d.message).join("\n") : String(error);
  } finally {
    button.disabled = false;
  }
}

button.onclick = generate;
compiler.ready().then(() => {
  button.disabled = false;
  status.textContent = "Ready";
}, error => { status.textContent = String(error); });
window.addEventListener("pagehide", event => { if (!event.persisted) compiler.dispose(); });
