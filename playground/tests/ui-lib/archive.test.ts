import { deflateSync, strFromU8, strToU8, unzipSync, zipSync, type Zippable } from "fflate";
import { describe, expect, it } from "vitest";
import { exportProjectZip, importProjectZip } from "../../src/ui/lib/archive";
import { projectFromExample } from "../../src/ui/lib/project";
import type { Project } from "../../src/sdk/types";

const isError = (r: unknown): r is { error: string } => typeof r === "object" && r !== null && "error" in r;
const ok = (r: Project | { error: string }): Project => {
  if (isError(r)) throw new Error(r.error);
  return r;
};
const err = (r: Project | { error: string }): string => {
  if (!isError(r)) throw new Error("expected an error");
  return r.error;
};
const manifest = (extra: object = {}): Uint8Array =>
  strToU8(JSON.stringify({ format: "presentlib-playground-project", schemaVersion: 1, name: "N", entry: "deck.html", exampleId: null, ...extra }));
const deck = strToU8("<deck/>");

function sample(): Project {
  return {
    name: "Round trip ✓",
    entry: "deck.html",
    files: { "deck.html": "<deck>é</deck>", "css/a.css": "a{}", "data.json": "{}", "notes.md": "# n", "pic.svg": "<svg/>" },
    assets: { "img/a.png": new Uint8Array([137, 80, 78, 71, 0, 255]), "fonts/f.woff2": new Uint8Array(1000).fill(7), "blob.bin": new Uint8Array(0) },
    exampleId: "title-slide",
    updatedAt: 1,
  };
}

describe("archive round trip", () => {
  it("exports and re-imports everything", () => {
    const p = sample();
    const back = ok(importProjectZip(exportProjectZip(p)));
    expect(back.name).toBe(p.name);
    expect(back.entry).toBe(p.entry);
    expect(back.exampleId).toBe("title-slide");
    expect(back.files).toEqual(p.files);
    expect(Object.keys(back.assets).sort()).toEqual(Object.keys(p.assets).sort());
    for (const k of Object.keys(p.assets)) expect([...back.assets[k]!]).toEqual([...p.assets[k]!]);
    expect(back.updatedAt).toBeGreaterThan(0);
  });

  it("includes a project.json manifest and classifies by extension", () => {
    const entries = unzipSync(exportProjectZip(sample()));
    const m = JSON.parse(strFromU8(entries["project.json"]!));
    expect(m).toMatchObject({ name: "Round trip ✓", entry: "deck.html", exampleId: "title-slide", schemaVersion: 1 });
    expect(Object.keys(entries).sort()).toEqual(
      ["blob.bin", "css/a.css", "data.json", "deck.html", "fonts/f.woff2", "img/a.png", "notes.md", "pic.svg", "project.json"].sort(),
    );
  });

  it("is deterministic", () => {
    expect([...exportProjectZip(sample())]).toEqual([...exportProjectZip(sample())]);
  });

  it("works for an example project", () => {
    const p = projectFromExample({ id: "e", title: "E", summary: "", category: "", entry: "deck.html", files: { "deck.html": "<deck/>" } });
    expect(ok(importProjectZip(exportProjectZip(p))).files).toEqual(p.files);
  });

  it("rejects exporting colliding or reserved paths", () => {
    expect(() => exportProjectZip({ ...sample(), files: { "deck.html": "", "project.json": "" } })).toThrow();
    expect(() => exportProjectZip({ ...sample(), assets: { "deck.html": new Uint8Array(1) } })).toThrow();
  });

  it("imports zips without a manifest by guessing the entry", () => {
    const p = ok(importProjectZip(zipSync({ "deck.html": deck, "a.png": new Uint8Array([1]) })));
    expect(p.entry).toBe("deck.html");
    expect(p.name).toBe("Imported project");
    const q = ok(importProjectZip(zipSync({ "slides/main.html": deck })));
    expect(q.entry).toBe("slides/main.html");
    expect(err(importProjectZip(zipSync({ "a.css": strToU8("x") })))).toMatch(/HTML file/);
  });

  it("ignores macOS junk and empty directory entries", () => {
    const z = zipSync({ "deck.html": deck, "__MACOSX/._deck.html": new Uint8Array(4), ".DS_Store": new Uint8Array(4), "img/": new Uint8Array(0) });
    const p = ok(importProjectZip(z));
    expect(Object.keys(p.files)).toEqual(["deck.html"]);
    expect(p.assets).toEqual({});
  });

  it("rejects a manifest from a newer version and invalid manifest JSON", () => {
    expect(err(importProjectZip(zipSync({ "project.json": manifest({ schemaVersion: 99 }), "deck.html": deck })))).toMatch(/newer version/);
    expect(err(importProjectZip(zipSync({ "project.json": strToU8("{nope"), "deck.html": deck })))).toMatch(/project.json/);
  });

  it("falls back from a manifest entry that is missing or traversing", () => {
    expect(ok(importProjectZip(zipSync({ "project.json": manifest({ entry: "../deck.html" }), "deck.html": deck }))).entry).toBe("deck.html");
    expect(ok(importProjectZip(zipSync({ "project.json": manifest({ entry: "gone.html" }), "deck.html": deck }))).entry).toBe("deck.html");
  });

  it("rejects non-UTF-8 text files", () => {
    expect(err(importProjectZip(zipSync({ "deck.html": new Uint8Array([0xff, 0xfe, 0xfd]) })))).toMatch(/UTF-8/);
  });

  it("rejects accidental corruption of stored entry contents", () => {
    const bytes = zipSync({ "deck.html": [strToU8("<deck/>"), { level: 0 }] });
    const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
    const dataStart = 30 + view.getUint16(26, true) + view.getUint16(28, true);
    bytes[dataStart + 1] = "x".charCodeAt(0);
    expect(err(importProjectZip(bytes))).toMatch(/checksum mismatch/);
  });
});

describe("archive rejects hostile input", () => {
  it("garbage and tiny inputs", () => {
    expect(isError(importProjectZip(new Uint8Array(0)))).toBe(true);
    expect(isError(importProjectZip(new Uint8Array(100).fill(7)))).toBe(true);
    expect(isError(importProjectZip(exportProjectZip(sample()).subarray(0, 60)))).toBe(true);
    const z = exportProjectZip(sample());
    expect(isError(importProjectZip(z.subarray(0, z.length - 30)))).toBe(true);
  });

  it.each([
    ["parent traversal", "../evil.html"],
    ["nested traversal", "a/../../evil.html"],
    ["absolute", "/etc/passwd.html"],
    ["backslash traversal", "..\\evil.html"],
    ["drive letter", "C:/evil.html"],
    ["url scheme", "http://evil/x.html"],
    ["reserved manifest in subdir is fine but dotdot hidden", "a/b/../../../x.html"],
  ])("rejects %s", (_label, name) => {
    const r = importProjectZip(zipSync({ "deck.html": deck, [name]: strToU8("x") }));
    expect(isError(r), name).toBe(true);
  });

  it("rejects duplicates after normalisation", () => {
    for (const dup of ["./deck.html", "deck.html/", "x/../deck.html", "deck.html/./", "a//../deck.html"]) {
      const r = importProjectZip(zipSync({ "deck.html": deck, [dup]: strToU8("y") } as Zippable));
      expect(isError(r), dup).toBe(true);
    }
    const r = importProjectZip(zipSync({ "deck.html": deck, ".\\deck.html": strToU8("y") }));
    expect(err(r)).toMatch(/more than once/);
  });

  it("rejects symlinks and other non-regular files by mode bits", () => {
    const attrs = (mode: number): number => (mode << 16) >>> 0;
    const symlink: Zippable = { "deck.html": deck, "link.html": [strToU8("/etc/passwd"), { os: 3, attrs: attrs(0o120777) }] };
    expect(err(importProjectZip(zipSync(symlink)))).toMatch(/symbolic link/);
    for (const mode of [0o040755, 0o020666, 0o060660, 0o010644, 0o140755]) {
      const z: Zippable = { "deck.html": deck, "odd.html": [strToU8("x"), { os: 3, attrs: attrs(mode) }] };
      expect(err(importProjectZip(zipSync(z))), mode.toString(8)).toMatch(/not a regular file/);
    }
    const regular: Zippable = { "deck.html": [deck, { os: 3, attrs: attrs(0o100644) }] };
    expect(isError(importProjectZip(zipSync(regular)))).toBe(false);
  });

  it("rejects directory entries that carry data", () => {
    expect(err(importProjectZip(zipSync({ "deck.html": deck, "dir/": strToU8("data") } as Zippable)))).toMatch(/directory/);
  });

  it("zip bomb: a text file inflating past 2 MiB is rejected from the header, before inflating", () => {
    const z = zipSync({ "deck.html": deck, "huge.txt": new Uint8Array(3 * 1024 * 1024) }, { level: 9 });
    expect(z.length).toBeLessThan(10_000);
    expect(err(importProjectZip(z))).toMatch(/huge\.txt.*larger than 2 MiB/);
  });

  it("zip bomb: an asset past 16 MiB", () => {
    const z = zipSync({ "deck.html": deck, "big.bin": new Uint8Array(17 * 1024 * 1024) }, { level: 9 });
    expect(z.length).toBeLessThan(40_000);
    expect(err(importProjectZip(z))).toMatch(/big\.bin.*16 MiB/);
  });

  it("zip bomb: many assets each under the per-file cap but over 64 MiB in total", () => {
    const entries: Zippable = { "deck.html": deck };
    for (let i = 0; i < 5; i++) entries[`a${i}.bin`] = new Uint8Array(15 * 1024 * 1024);
    const z = zipSync(entries, { level: 9 });
    expect(z.length).toBeLessThan(200_000);
    expect(err(importProjectZip(z))).toMatch(/64 MiB/);
  });

  it("rejects more than 512 entries", () => {
    const entries: Zippable = { "deck.html": deck };
    for (let i = 0; i < 512; i++) entries[`a${i}.bin`] = new Uint8Array(1);
    expect(err(importProjectZip(zipSync(entries)))).toMatch(/512 entries/);
  });

  it("rejects more than 64 text files via project validation", () => {
    const entries: Zippable = { "deck.html": deck };
    for (let i = 0; i < 64; i++) entries[`t${i}.txt`] = strToU8("x");
    expect(err(importProjectZip(zipSync(entries)))).toMatch(/Too many files/);
  });

  it("rejects an oversized manifest", () => {
    expect(err(importProjectZip(zipSync({ "deck.html": deck, "project.json": new Uint8Array(100 * 1024) })))).toMatch(/project\.json.*larger/);
  });

  it("rejects a central directory that lies about the uncompressed size", () => {
    // Build a stored (uncompressed) entry, then patch its central-directory uncompressed size to claim less.
    const z = zipSync({ "deck.html": [new Uint8Array(1000).fill(65), { level: 0 }] });
    const dv = new DataView(z.buffer, z.byteOffset, z.byteLength);
    let cd = -1;
    for (let i = z.length - 22; i >= 0; i--) {
      if (dv.getUint32(i, true) === 0x06054b50) {
        cd = dv.getUint32(i + 16, true);
        break;
      }
    }
    expect(cd).toBeGreaterThan(0);
    dv.setUint32(cd + 24, 10, true);
    expect(isError(importProjectZip(z))).toBe(true);
  });

  it("rejects unsupported compression via fflate without throwing", () => {
    const z = zipSync({ "deck.html": deck });
    const dv = new DataView(z.buffer, z.byteOffset, z.byteLength);
    for (let i = z.length - 22; i >= 0; i--) {
      if (dv.getUint32(i, true) === 0x06054b50) {
        dv.setUint16(dv.getUint32(i + 16, true) + 10, 12, true); // bzip2
        break;
      }
    }
    expect(isError(importProjectZip(z))).toBe(true);
  });

  it("raw deflate data pretending to be a zip does not throw", () => {
    expect(isError(importProjectZip(deflateSync(strToU8("PK".repeat(100)))))).toBe(true);
  });

  it("rejects deflated entries with tampered low originalSize", () => {
    const z = zipSync({ "deck.html": [new Uint8Array(5000).fill(65), { level: 9 }] });
    const dv = new DataView(z.buffer, z.byteOffset, z.byteLength);
    let cd = -1;
    for (let i = z.length - 22; i >= 0; i--) {
      if (dv.getUint32(i, true) === 0x06054b50) {
        cd = dv.getUint32(i + 16, true);
        break;
      }
    }
    expect(cd).toBeGreaterThan(0);
    dv.setUint32(cd + 24, 10, true);
    expect(isError(importProjectZip(z))).toBe(true);
  });

  it("rejects overlapping zip entry data offsets", () => {
    const z = zipSync({
      "deck.html": [strToU8("<deck/>"), { level: 0 }],
      "a.txt": [strToU8("hello!!"), { level: 0 }],
    });
    const dv = new DataView(z.buffer, z.byteOffset, z.byteLength);
    let cd = -1;
    for (let i = z.length - 22; i >= 0; i--) {
      if (dv.getUint32(i, true) === 0x06054b50) {
        cd = dv.getUint32(i + 16, true);
        break;
      }
    }
    expect(cd).toBeGreaterThan(0);
    const firstNameLen = dv.getUint16(cd + 28, true);
    const firstExtraLen = dv.getUint16(cd + 30, true);
    const firstCommentLen = dv.getUint16(cd + 32, true);
    const secondCd = cd + 46 + firstNameLen + firstExtraLen + firstCommentLen;
    // Point second entry's local header offset at the first entry (offset 0)
    dv.setUint32(secondCd + 42, 0, true);
    expect(isError(importProjectZip(z))).toBe(true);
  });
});
