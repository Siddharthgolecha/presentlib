import { deflateSync, strToU8 } from "fflate";
import { describe, expect, it } from "vitest";
import { bytesToBase64Url } from "../../src/ui/lib/encoding";
import {
  SHARE_MAX_FRAGMENT,
  SHARE_MAX_INFLATED,
  SHARE_WARN_FRAGMENT,
  decodeShare,
  encodeShare,
  inflateCapped,
  shareUrl,
} from "../../src/ui/lib/share";

const frag = (obj: unknown): string => `#p=${bytesToBase64Url(deflateSync(strToU8(JSON.stringify(obj))))}`;
const files = { "deck.html": "<deck><slide><h1>Hi</h1></slide></deck>", "styles.css": "h1{color:red}" };
const isError = (r: unknown): r is { error: string } => typeof r === "object" && r !== null && "error" in r;

describe("shareUrl", () => {
  it("replaces an existing hash", () => {
    expect(shareUrl("https://x.test/pg/?a=1#old", "#p=abc")).toBe("https://x.test/pg/?a=1#p=abc");
    expect(shareUrl("https://x.test/pg/", "#p=abc")).toBe("https://x.test/pg/#p=abc");
    expect(shareUrl("https://x.test/pg/#", "p=abc")).toBe("https://x.test/pg/#p=abc");
  });
});

describe("encodeShare / decodeShare", () => {
  it("round-trips entry and files", () => {
    const enc = encodeShare({ entry: "deck.html", files }, "https://x.test/pg/#old");
    expect(enc.url.startsWith("https://x.test/pg/#p=")).toBe(true);
    expect(enc.url).not.toContain("#old");
    expect(enc.hash).toMatch(/^#p=[A-Za-z0-9_-]+$/);
    expect(enc.bytes).toBe(enc.hash.length);
    expect(enc.fits).toBe(true);
    expect(enc.warn).toBe(false);
    expect(decodeShare(enc.hash)).toEqual({ entry: "deck.html", files });
    expect(decodeShare(enc.hash.slice(1))).toEqual({ entry: "deck.html", files });
  });

  it("round-trips non-ASCII text", () => {
    const f = { "deck.html": "<deck>日本語 — émoji 🎉</deck>" };
    expect(decodeShare(encodeShare({ entry: "deck.html", files: f }, "").hash)).toEqual({ entry: "deck.html", files: f });
  });

  it("never includes assets or other project fields", () => {
    const p = { entry: "deck.html", files, assets: { "a.png": new Uint8Array([9, 9, 9]) }, name: "SECRET-NAME" };
    const enc = encodeShare(p as never, "");
    const decoded = decodeShare(enc.hash) as Record<string, unknown>;
    expect(Object.keys(decoded).sort()).toEqual(["entry", "files"]);
    expect(JSON.stringify(decoded)).not.toContain("SECRET-NAME");
  });

  it("reports fits and warn by fragment size", () => {
    // Incompressible text so the fragment size tracks the input.
    let seed = 1;
    const rnd = (): string => {
      let s = "";
      for (let i = 0; i < 1000; i++) {
        seed = (seed * 1103515245 + 12345) & 0x7fffffff;
        s += String.fromCharCode(33 + (seed % 90));
      }
      return s;
    };
    const mid = encodeShare({ entry: "deck.html", files: { "deck.html": rnd().repeat(1) + rnd() + rnd() + rnd() + rnd() + rnd() + rnd() } }, "");
    expect(mid.bytes).toBeGreaterThan(SHARE_WARN_FRAGMENT);
    expect(mid.warn).toBe(true);
    expect(mid.fits).toBe(true);
    let big = "";
    for (let i = 0; i < 12; i++) big += rnd();
    const over = encodeShare({ entry: "deck.html", files: { "deck.html": big } }, "");
    expect(over.bytes).toBeGreaterThan(SHARE_MAX_FRAGMENT);
    expect(over.fits).toBe(false);
  });

  it("returns null for hashes that are not share links", () => {
    for (const h of ["", "#", "#slide-3", "#q=1", "#pp=abc"]) expect(decodeShare(h)).toBeNull();
  });

  it("finds p= among other fragment params", () => {
    const enc = encodeShare({ entry: "deck.html", files }, "");
    expect(decodeShare(`#x=1&${enc.hash.slice(1)}&y=2`)).toEqual({ entry: "deck.html", files });
  });
});

describe("decodeShare rejects hostile or broken input with a friendly error", () => {
  it("zip bomb: tiny compressed, huge inflated, is stopped at the 2 MiB cap", () => {
    const bomb = deflateSync(new Uint8Array(64 * 1024 * 1024)); // 64 MiB of zeros
    expect(bomb.length).toBeLessThan(100 * 1024);
    const r = decodeShare(`#p=${bytesToBase64Url(bomb)}`);
    expect(isError(r) && r.error).toMatch(/2 MiB/);
  });

  it("zip bomb inside valid JSON is rejected before parsing", () => {
    const json = `{"v":1,"entry":"deck.html","files":{"deck.html":"${"a".repeat(3 * 1024 * 1024)}"}}`;
    const r = decodeShare(`#p=${bytesToBase64Url(deflateSync(strToU8(json)))}`);
    expect(isError(r) && r.error).toMatch(/2 MiB/);
  });

  it("inflateCapped enforces the cap without producing more than a chunk of overshoot", () => {
    const data = deflateSync(new Uint8Array(10 * 1024 * 1024));
    expect(() => inflateCapped(data, SHARE_MAX_INFLATED)).toThrow();
    expect(inflateCapped(deflateSync(new Uint8Array(1000)), 1000).length).toBe(1000);
  });

  it("truncated input", () => {
    const enc = encodeShare({ entry: "deck.html", files: { "deck.html": "<deck>".repeat(500) } }, "").hash;
    for (const cut of [8, 12, Math.floor(enc.length / 2), enc.length - 6]) {
      const r = decodeShare(enc.slice(0, cut));
      expect(isError(r), `cut ${cut}`).toBe(true);
    }
  });

  it("garbage base64 and empty payload", () => {
    for (const h of ["#p=", "#p=!!!!", "#p=A", "#p=AAAA", "#p=%%%", "#p=" + "A".repeat(50)]) {
      const r = decodeShare(h);
      expect(isError(r), h).toBe(true);
    }
  });

  it("oversized fragment is refused before decoding", () => {
    const r = decodeShare(`#p=${"A".repeat(600 * 1024)}`);
    expect(isError(r) && r.error).toMatch(/too large/);
  });

  it("not JSON / not an object", () => {
    for (const body of ["hello", "[]", "123", "null"]) {
      const r = decodeShare(`#p=${bytesToBase64Url(deflateSync(strToU8(body)))}`);
      expect(isError(r), body).toBe(true);
    }
  });

  it("wrong or missing version", () => {
    expect((decodeShare(frag({ v: 2, entry: "deck.html", files })) as { error: string }).error).toMatch(/newer version/);
    expect((decodeShare(frag({ v: 0, entry: "deck.html", files })) as { error: string }).error).toMatch(/unsupported/);
    expect(isError(decodeShare(frag({ entry: "deck.html", files })))).toBe(true);
    expect(isError(decodeShare(frag({ v: "1", entry: "deck.html", files })))).toBe(true);
  });

  it("bad structure", () => {
    for (const bad of [
      { v: 1, entry: 5, files },
      { v: 1, entry: "deck.html", files: [] },
      { v: 1, entry: "deck.html", files: null },
      { v: 1, entry: "deck.html", files: { "deck.html": 5 } },
      { v: 1, entry: "deck.html", files: {} },
      { v: 1, entry: "missing.html", files },
      { v: 1, files },
    ]) {
      expect(isError(decodeShare(frag(bad))), JSON.stringify(bad).slice(0, 60)).toBe(true);
    }
  });

  it("path traversal and non-normalised keys", () => {
    for (const key of ["../evil.html", "/abs.html", "a/../../b.html", "C:/x.html", "a\\b.html", "./deck.html", "a//b.html", "http://x/y.html", "project.json", "__proto__/x.html"]) {
      const r = decodeShare(frag({ v: 1, entry: "deck.html", files: { "deck.html": "x", [key]: "y" } }));
      expect(isError(r) && r.error, key).toMatch(/invalid file path/);
    }
    expect(isError(decodeShare(frag({ v: 1, entry: "../deck.html", files: { "../deck.html": "x" } })))).toBe(true);
  });

  it("__proto__ as an own JSON key cannot pollute the result", () => {
    const body = '{"v":1,"entry":"deck.html","files":{"deck.html":"x"},"__proto__":{"polluted":true}}';
    const r = decodeShare(`#p=${bytesToBase64Url(deflateSync(strToU8(body)))}`);
    expect(isError(r)).toBe(false);
    expect(({} as Record<string, unknown>).polluted).toBeUndefined();
    expect(Object.keys(r as object).sort()).toEqual(["entry", "files"]);
  });

  it("too many files and too much text", () => {
    const many: Record<string, string> = {};
    for (let i = 0; i < 65; i++) many[`f${i}.html`] = "";
    expect(isError(decodeShare(frag({ v: 1, entry: "f0.html", files: many })))).toBe(true);
    const text = { v: 1, entry: "deck.html", files: { "deck.html": "a".repeat(1024 * 1024), "b.css": "a".repeat(1024 * 1024 + 1) } };
    expect((decodeShare(frag(text)) as { error: string }).error).toMatch(/2 MiB/);
  });
});
