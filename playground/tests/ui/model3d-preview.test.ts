import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { LoadingManager } from "three";
import { isSelfContainedGlb, staticPreviewLoader } from "../../src/ui/model3d-preview";

function glb(document: object, binary: Uint8Array = new Uint8Array()): Uint8Array {
  const json = new TextEncoder().encode(JSON.stringify(document));
  const jsonLength = Math.ceil(json.length / 4) * 4;
  const binaryLength = Math.ceil(binary.length / 4) * 4;
  const hasBinary = binary.length > 0;
  const bytes = new Uint8Array(12 + 8 + jsonLength + (hasBinary ? 8 + binaryLength : 0));
  const view = new DataView(bytes.buffer);
  view.setUint32(0, 0x46546c67, true);
  view.setUint32(4, 2, true);
  view.setUint32(8, bytes.length, true);
  view.setUint32(12, jsonLength, true);
  view.setUint32(16, 0x4e4f534a, true);
  bytes.fill(0x20, 20, 20 + jsonLength);
  bytes.set(json, 20);
  if (hasBinary) {
    const chunk = 20 + jsonLength;
    view.setUint32(chunk, binaryLength, true);
    view.setUint32(chunk + 4, 0x004e4942, true);
    bytes.set(binary, chunk + 8);
  }
  return bytes;
}

describe("Playground GLB preview input", () => {
  it("loads a static scene without constructing animation clips", async () => {
    const bytes = glb({ asset: { version: "2.0" }, scenes: [{ nodes: [0] }], nodes: [{}],
      animations: [{ name: "unused", samplers: [], channels: [] }] });
    const buffer = Uint8Array.from(bytes).buffer;
    const result = await staticPreviewLoader(new LoadingManager()).parseAsync(buffer, "");
    expect(result.scene.children).toHaveLength(1);
    expect(result.animations).toEqual([]);
  });
  it("accepts the checked-in self-contained model fixture", () => {
    const bytes = new Uint8Array(readFileSync(new URL("../../../examples/model3d/cube.glb", import.meta.url)));
    expect(isSelfContainedGlb(bytes)).toBe(true);
  });

  it("rejects external resource references before invoking the glTF loader", () => {
    const bytes = glb({
      asset: { version: "2.0" },
      images: [{ uri: "https://example.invalid/texture.png" }],
    });
    expect(isSelfContainedGlb(bytes)).toBe(false);
  });

  it("rejects URI keys regardless of capitalization", () => {
    const bytes = glb({
      asset: { version: "2.0" },
      buffers: [{ URI: "data:application/octet-stream;base64,AA==" }],
    });
    expect(isSelfContainedGlb(bytes)).toBe(false);
  });

  it("rejects a small GLB that declares an excessive decoded accessor", () => {
    const bytes = glb({
      asset: { version: "2.0" },
      accessors: [{ componentType: 5126, count: 10_000_000, type: "VEC4" }],
    });
    expect(isSelfContainedGlb(bytes)).toBe(false);
  });

  it("rejects null accessors without throwing out of preview fallback handling", () => {
    const bytes = glb({ asset: { version: "2.0" }, accessors: [null] });
    expect(isSelfContainedGlb(bytes)).toBe(false);
  });

  it("includes generated instance matrices in the decoded memory budget", () => {
    const bytes = glb({
      asset: { version: "2.0" },
      accessors: [{ componentType: 5126, count: 1_000_000, type: "VEC3" }],
      meshes: [{ primitives: [{}] }],
      nodes: [{
        mesh: 0,
        extensions: { EXT_mesh_gpu_instancing: { attributes: { TRANSLATION: 0 } } },
      }],
    });
    expect(isSelfContainedGlb(bytes)).toBe(false);
  });

  it("rejects malformed lengths and unsupported GLB versions", () => {
    const valid = glb({ asset: { version: "2.0" }, scenes: [{ nodes: [] }] });
    const badLength = valid.slice();
    new DataView(badLength.buffer).setUint32(8, badLength.length - 4, true);
    const badVersion = valid.slice();
    new DataView(badVersion.buffer).setUint32(4, 1, true);
    expect(isSelfContainedGlb(badLength)).toBe(false);
    expect(isSelfContainedGlb(badVersion)).toBe(false);
  });

  it("requires the embedded binary chunk to satisfy its declared buffer length", () => {
    const bytes = glb({
      asset: { version: "2.0" },
      buffers: [{ byteLength: 8 }],
    }, new Uint8Array([1, 2, 3, 4]));
    expect(isSelfContainedGlb(bytes)).toBe(false);
  });

  it("accepts a forest with bounded scene depth", () => {
    const nodes = Array.from({ length: 64 }, (_, nodeIndex) =>
      nodeIndex < 63 ? { children: [nodeIndex + 1] } : {});
    expect(isSelfContainedGlb(glb({ asset: { version: "2.0" }, nodes, scenes: [{ nodes: [0] }] }))).toBe(true);
    expect(isSelfContainedGlb(glb({ asset: { version: "2.0" }, nodes: [{ children: [1] }, ...nodes.map((node) => (
      node.children ? { children: node.children.map((child) => child + 1) } : {}
    ))], scenes: [{ nodes: [0] }] }))).toBe(false);
  });

  it("checks scene references before preview", () => {
    const asset = { version: "2.0" };
    expect(isSelfContainedGlb(glb({ asset, nodes: [{}], scenes: [{ nodes: [0] }] }))).toBe(true);
    expect(isSelfContainedGlb(glb({ asset, nodes: [{}], scenes: [{ nodes: [1] }] }))).toBe(false);
  });

  it("checks skin joint references before preview", () => {
    const asset = { version: "2.0" };
    expect(isSelfContainedGlb(glb({ asset, nodes: [{}], skins: [{ joints: [0] }] }))).toBe(true);
    expect(isSelfContainedGlb(glb({ asset, nodes: [{}], skins: [{ joints: [1] }] }))).toBe(false);
  });

  it("accounts for repeated draws of a shared mesh across the scene", () => {
    const asset = { version: "2.0" };
    const accessors = [{ componentType: 5126, count: 1_000_000, type: "VEC3" }];
    const meshes = [{ primitives: [{ attributes: { POSITION: 0 } }] }];
    const nodes = Array.from({ length: 5 }, () => ({ mesh: 0 }));
    expect(isSelfContainedGlb(glb({ asset, accessors, meshes, nodes, scenes: [{ nodes: [0, 1, 2, 3] }] }))).toBe(true);
    expect(isSelfContainedGlb(glb({ asset, accessors, meshes, nodes, scenes: [{ nodes: [0, 1, 2, 3, 4] }] }))).toBe(false);
  });

  it("accepts an embedded PNG with a matching image type and buffer view", () => {
    const png = Uint8Array.from(Buffer.from(
      "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a5xkAAAAASUVORK5CYII=",
      "base64",
    ));
    const document = {
      asset: { version: "2.0" },
      buffers: [{ byteLength: png.length }],
      bufferViews: [{ buffer: 0, byteLength: png.length }],
      textures: [{ source: 0 }],
    };
    expect(isSelfContainedGlb(glb({ ...document, images: [{ bufferView: 0, mimeType: "image/png" }] }, png))).toBe(true);
    expect(isSelfContainedGlb(glb({ ...document, images: [{ bufferView: 0, mimeType: "image/jpeg" }] }, png))).toBe(false);
  });
});
