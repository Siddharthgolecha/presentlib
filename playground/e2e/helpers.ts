import { expect, type Page, type Download } from "@playwright/test";
import { readFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { unzipSync, strFromU8 } from "fflate";

/** Opens the app and waits until the real WASM compiler reports Ready and a slide is rendered. */
export async function openApp(page: Page, query = ""): Promise<void> {
  await page.goto(`./${query}`);
  await waitReady(page);
}

export async function waitReady(page: Page): Promise<void> {
  await expect(page.getByTestId("compiler-status")).toContainText("Ready", { timeout: 30_000 });
  await expect(page.getByTestId("preview").locator("svg").first()).toBeVisible({ timeout: 30_000 });
}

/** Replaces the active editor document with `text` (one input event, like a paste). */
export async function setSource(page: Page, text: string): Promise<void> {
  const content = page.getByTestId("editor").locator(".cm-content");
  await content.click();
  await page.keyboard.press("ControlOrMeta+A");
  await page.keyboard.insertText(text);
}

export async function editorText(page: Page): Promise<string> {
  return (await page.getByTestId("editor").locator(".cm-content").innerText()).replace(/\u00a0/g, " ");
}

export async function slideCount(page: Page): Promise<number> {
  const label = (await page.getByTestId("slide-label").innerText()).trim();
  const m = /\/\s*(\d+)/.exec(label);
  return m ? Number(m[1]) : 0;
}

export function deck(slides: string[], css = ""): string {
  return `<!doctype html>\n<deck title="t" size="16:9">\n${css ? `<style>${css}</style>\n` : ""}${slides
    .map((s, i) => `<slide name="s${i + 1}">${s}</slide>`)
    .join("\n")}\n</deck>\n`;
}

/** Opens the export menu and clicks an item; returns the download it triggered. */
export async function exportVia(page: Page, testId: string): Promise<Download> {
  const downloadPromise = page.waitForEvent("download");
  await page.getByTestId("export-menu").click();
  await page.getByTestId(testId).click();
  return downloadPromise;
}

export async function readDownload(d: Download): Promise<Uint8Array> {
  const path = await d.path();
  return new Uint8Array(await readFile(path));
}

export interface PptxSummary {
  slideCount: number;
  entries: string[];
  texts: string[];
  nativeCharts: number;
  nativeTables: number;
  pictures: number;
  contentTypes: string;
}

/** Structural summary of a .pptx: ZIP validity, slide parts, native text runs, charts, tables. */
export function inspectPptx(bytes: Uint8Array): PptxSummary {
  const files = unzipSync(bytes);
  const entries = Object.keys(files).sort();
  const slides = entries.filter((e) => /^ppt\/slides\/slide\d+\.xml$/.test(e));
  const texts: string[] = [];
  let tables = 0;
  let pictures = 0;
  for (const s of slides) {
    const xml = strFromU8(files[s]!);
    for (const m of xml.matchAll(/<a:t>([^<]*)<\/a:t>/g)) texts.push(m[1]!);
    tables += (xml.match(/<a:tbl>/g) ?? []).length;
    pictures += (xml.match(/<p:pic>/g) ?? []).length;
  }
  return {
    slideCount: slides.length,
    entries,
    texts,
    nativeCharts: entries.filter((e) => /^ppt\/charts\/chart\d+\.xml$/.test(e)).length,
    nativeTables: tables,
    pictures,
    contentTypes: strFromU8(files["[Content_Types].xml"]!),
  };
}

export function isZip(bytes: Uint8Array): boolean {
  return bytes[0] === 0x50 && bytes[1] === 0x4b && bytes[2] === 0x03 && bytes[3] === 0x04;
}

/** Example ids shipped by the playground (kept in sync with src/examples/index.ts by a test). */
export const EXAMPLE_IDS = [
  "welcome",
  "title-slide",
  "flexbox",
  "grid",
  "charts",
  "tables",
  "shapes-diagrams",
  "math",
  "multi-slide-deck",
  "shuttle-rehearsal",
  "morph-tabs",
  "cinematic-timeline",
  "presentlib-trailer",
  "corporate",
  "research",
  "code-blocks",
  "dark-theme",
] as const;

/** Opens the examples dialog and loads one, accepting the "replace edits?" confirmation if shown. */
export async function loadExample(page: Page, id: string): Promise<void> {
  await page.getByTestId("examples-button").click();
  await page.getByTestId(`example-${id}`).click();
  const confirm = page.getByRole("button", { name: "Load Example", exact: true });
  if (await confirm.isVisible().catch(() => false)) await confirm.click();
  await expect(page.locator(".modal-backdrop")).toHaveCount(0);
}

/** Number of `<slide>` elements in an example's own deck.html (read from disk, not from the virtualised editor). */
export function exampleSlideCount(id: string): number {
  const src = readFileSync(new URL(`../src/examples/${id}/deck.html`, import.meta.url), "utf8");
  return (src.match(/<slide[\s>]/g) ?? []).length;
}
