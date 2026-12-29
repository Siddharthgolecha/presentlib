import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { withinBinaryBudget, withinSceneBudget, type GlbSceneData } from "./lib/glb-budget";
import { normalizeAssetPath } from "./lib/project";
import type { ModelPreview } from "../sdk/types";

const GLB_MAGIC = 0x46546c67;
const GLB_JSON = 0x4e4f534a;
const GLB_BIN = 0x004e4942;
const MAX_GLTF_BYTES = 16 * 1024 * 1024;
const MAX_GLTF_JSON_BYTES = 2 * 1024 * 1024;
const MAX_SLIDE_GLTF_BYTES = 32 * 1024 * 1024;
const MAX_DECODED_ACCESSOR_BYTES = 64 * 1024 * 1024;
const MAX_MODELS_PER_SLIDE = 8;
const MAX_RENDER_PIXELS = 1024;
const MAX_PLAYBACK_PIXELS = 2048;
const BASE64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

interface GlbDocument extends GlbSceneData {
  asset?: { version?: string };
  buffers?: Array<{ byteLength?: number }>;
  accessors?: Array<{ componentType?: number; count?: number; type?: string } | null>;
}

interface Candidate {
  preview: ModelPreview;
  path: string;
  bytes: Uint8Array;
  target: SVGImageElement;
}

interface RenderGroup {
  preview: ModelPreview;
  bytes: Uint8Array;
  targets: SVGImageElement[];
  maxWidth: number;
  maxHeight: number;
}

interface RenderedPoster {
  image: SVGImageElement;
  href: string | null;
  xlinkHref: string | null;
  x: string | null;
  y: string | null;
  width: string | null;
  height: string | null;
  renderedHref: string;
  renderedImage?: Promise<HTMLImageElement>;
}

interface RenderedPlaybackPoster {
  image: HTMLImageElement;
  src: string;
  base: Promise<HTMLImageElement>;
  canvas: HTMLCanvasElement;
}

interface ModelRender {
  scene: THREE.Scene;
  camera: THREE.Camera;
}

interface PreviewUpdate {
  response: object;
  previews: readonly ModelPreview[];
  assets: Readonly<Record<string, Uint8Array>>;
  slideIndex: number;
  slide: HTMLElement;
}

function hasBoundedLocalMetadata(value: unknown, depth = 0): boolean {
  if (depth > 64) return false;
  if (Array.isArray(value)) return value.every((child) => hasBoundedLocalMetadata(child, depth + 1));
  if (!value || typeof value !== "object") return true;
  return Object.entries(value).every(([key, child]) =>
    key.toLowerCase() !== "uri" && hasBoundedLocalMetadata(child, depth + 1));
}

function withinAccessorBudget(document: GlbDocument): boolean {
  const accessors = document.accessors ?? [];
  if (!Array.isArray(accessors) || accessors.length > 8192) return false;
  let decodedBytes = 0;
  const componentBytes: Record<number, number> = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
  const components: Record<string, number> = {
    SCALAR: 1,
    VEC2: 2,
    VEC3: 3,
    VEC4: 4,
    MAT2: 4,
    MAT3: 9,
    MAT4: 16,
  };
  for (const accessor of accessors) {
    if (!accessor || typeof accessor !== "object" || Array.isArray(accessor)) return false;
    const count = accessor.count;
    const bytesPerComponent = componentBytes[accessor.componentType ?? -1];
    const type = accessor.type ?? "";
    const componentsPerElement = Object.hasOwn(components, type) ? components[type] : undefined;
    if (!Number.isSafeInteger(count) || count! < 0 || !bytesPerComponent || !componentsPerElement) return false;
    const outputBytes = count! * bytesPerComponent * componentsPerElement;
    if (!Number.isSafeInteger(outputBytes)) return false;
    decodedBytes += outputBytes * 4;
    if (!Number.isSafeInteger(decodedBytes) || decodedBytes > MAX_DECODED_ACCESSOR_BYTES) return false;
  }

  const meshes = document.meshes ?? [];
  const nodes = document.nodes ?? [];
  if (!Array.isArray(meshes) || !Array.isArray(nodes)) return false;
  for (const node of nodes) {
    if (!node || typeof node !== "object" || Array.isArray(node)) return false;
    const instancing = node.extensions?.EXT_mesh_gpu_instancing;
    if (instancing === undefined) continue;
    if (!instancing || typeof instancing !== "object" || Array.isArray(instancing)) return false;
    const attributes = (instancing as { attributes?: unknown }).attributes;
    if (!attributes || typeof attributes !== "object" || Array.isArray(attributes)) return false;
    const indices = Object.values(attributes);
    if (!indices.length || !indices.every((index) => Number.isSafeInteger(index) && Number(index) >= 0)) return false;
    const instanceCounts = indices.map((index) => accessors[Number(index)]?.count);
    if (instanceCounts.some((count) => !Number.isSafeInteger(count) || count !== instanceCounts[0])) return false;
    const mesh = node.mesh;
    const primitives = Number.isSafeInteger(mesh) && mesh! >= 0 ? meshes[mesh!]?.primitives : undefined;
    if (!Array.isArray(primitives) || !primitives.length) return false;
    const matrixBytes = Number(instanceCounts[0]) * primitives.length * 16 * Float32Array.BYTES_PER_ELEMENT * 4;
    if (!Number.isSafeInteger(matrixBytes)) return false;
    decodedBytes += matrixBytes;
    if (!Number.isSafeInteger(decodedBytes) || decodedBytes > MAX_DECODED_ACCESSOR_BYTES) return false;
  }
  return true;
}

function readDocument(bytes: Uint8Array): GlbDocument | null {
  if (bytes.length < 20 || bytes.length > MAX_GLTF_BYTES) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (view.getUint32(0, true) !== GLB_MAGIC || view.getUint32(4, true) !== 2 || view.getUint32(8, true) !== bytes.length) {
    return null;
  }

  let offset = 12;
  const jsonLength = view.getUint32(offset, true);
  const jsonType = view.getUint32(offset + 4, true);
  offset += 8;
  if (jsonType !== GLB_JSON || jsonLength > MAX_GLTF_JSON_BYTES || jsonLength % 4 !== 0
    || offset + jsonLength > bytes.length) return null;

  let document: GlbDocument;
  try {
    document = JSON.parse(new TextDecoder().decode(bytes.subarray(offset, offset + jsonLength))) as GlbDocument;
  } catch {
    return null;
  }
  offset += jsonLength;
  if (!document || typeof document !== "object" || Array.isArray(document)) return null;
  if (document.asset?.version !== "2.0" || !hasBoundedLocalMetadata(document)
    || !withinAccessorBudget(document) || !withinSceneBudget(document)) return null;

  const buffers = document.buffers ?? [];
  if (!Array.isArray(buffers) || buffers.length > 1) return null;
  if (offset === bytes.length) {
    return buffers.length === 0 && withinBinaryBudget(document, bytes.subarray(offset)) ? document : null;
  }
  if (offset + 8 > bytes.length) return null;

  const binaryLength = view.getUint32(offset, true);
  const binaryType = view.getUint32(offset + 4, true);
  offset += 8;
  if (binaryType !== GLB_BIN || offset + binaryLength !== bytes.length || binaryLength % 4 !== 0) return null;
  const declaredLength = buffers[0]?.byteLength;
  if (
    !Number.isSafeInteger(declaredLength)
    || declaredLength! < 0
    || binaryLength < declaredLength!
    || binaryLength - declaredLength! > 3
  ) return null;
  return withinBinaryBudget(document, bytes.subarray(offset, offset + declaredLength!)) ? document : null;
}

export function isSelfContainedGlb(bytes: Uint8Array): boolean {
  try {
    return readDocument(bytes) !== null;
  } catch {
    return false;
  }
}

function disposeScenes(scenes: readonly THREE.Object3D[]): void {
  const geometries = new Set<THREE.BufferGeometry>();
  const materials = new Set<THREE.Material>();
  const textures = new Set<THREE.Texture>();
  const bitmaps = new Set<ImageBitmap>();
  for (const scene of scenes) {
    scene.traverse((child) => {
      const mesh = child as THREE.Mesh;
      if (mesh.geometry) geometries.add(mesh.geometry);
      for (const material of Array.isArray(mesh.material) ? mesh.material : [mesh.material]) {
        if (material) materials.add(material);
      }
    });
  }
  for (const material of materials) {
    for (const value of Object.values(material)) {
      if (value instanceof THREE.Texture) textures.add(value);
    }
    material.dispose();
  }
  for (const geometry of geometries) geometry.dispose();
  for (const texture of textures) {
    const image: unknown = texture.source.data;
    if (typeof ImageBitmap !== "undefined" && image instanceof ImageBitmap) bitmaps.add(image);
    texture.dispose();
  }
  for (const bitmap of bitmaps) bitmap.close();
}

export function staticPreviewLoader(manager: THREE.LoadingManager): GLTFLoader {
  return new GLTFLoader(manager).register((parser) => ({
    name: "presentlib-static-preview",
    beforeRoot: () => {
      delete parser.json.animations;
      return null;
    },
  }));
}

function parseGlb(loader: GLTFLoader, bytes: Uint8Array): Promise<Awaited<ReturnType<GLTFLoader["parseAsync"]>>> {
  const buffer = bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength) as ArrayBuffer;
  return loader.parseAsync(buffer, "");
}

function makeRender(preview: ModelPreview, gltf: Awaited<ReturnType<GLTFLoader["parseAsync"]>>): ModelRender {
  const scene = new THREE.Scene();
  scene.add(new THREE.HemisphereLight(0xffffff, 0x526078, 0.8));
  const keyLight = new THREE.DirectionalLight(0xffffff, 1.5);
  keyLight.position.set(3, 5, 4);
  scene.add(keyLight);

  gltf.scene.updateMatrixWorld(true);
  const modelCamera = gltf.scene.getObjectByProperty("isCamera", true) as THREE.Camera | undefined;
  let cameraWorld: THREE.Matrix4 | null = null;
  let detachedCamera: THREE.Camera | undefined;
  if (modelCamera) {
    cameraWorld = modelCamera.matrixWorld.clone();
    if (modelCamera instanceof THREE.PerspectiveCamera) {
      detachedCamera = new THREE.PerspectiveCamera().copy(modelCamera, false);
    } else if (modelCamera instanceof THREE.OrthographicCamera) {
      detachedCamera = new THREE.OrthographicCamera().copy(modelCamera, false);
    }
  }
  if (detachedCamera && cameraWorld) {
    cameraWorld.decompose(detachedCamera.position, detachedCamera.quaternion, detachedCamera.scale);
    detachedCamera.updateMatrix();
  }

  const root = new THREE.Group();
  root.rotation.set(
    (preview.rotation.pitch / 60_000) * THREE.MathUtils.DEG2RAD,
    (preview.rotation.yaw / 60_000) * THREE.MathUtils.DEG2RAD,
    (preview.rotation.roll / 60_000) * THREE.MathUtils.DEG2RAD,
    "XYZ",
  );
  root.add(gltf.scene);
  scene.add(root);

  let camera: THREE.Camera;
  if (detachedCamera && cameraWorld) {
    camera = detachedCamera;
    scene.add(camera);
  } else {
    scene.updateMatrixWorld(true);
    const bounds = new THREE.Box3().setFromObject(root);
    const sphere = bounds.getBoundingSphere(new THREE.Sphere());
    const radius = Math.max(sphere.radius, 0.5);
    const perspective = new THREE.PerspectiveCamera(35, preview.width / preview.height, radius / 1000, radius * 100);
    perspective.position.copy(sphere.center).add(new THREE.Vector3(2.2, 1.5, 3.2).multiplyScalar(radius * 1.6));
    perspective.lookAt(sphere.center);
    camera = perspective;
    scene.add(camera);
  }
  scene.updateMatrixWorld(true);
  return { scene, camera };
}

function closeTo(actual: string | null, expected: number): boolean {
  const value = Number(actual);
  return Number.isFinite(value) && Math.abs(value - expected) <= 0.03;
}

function dataUrlMatches(bytes: Uint8Array, href: string): boolean {
  const prefix = "data:image/png;base64,";
  if (!href.startsWith(prefix)) return false;
  const payload = href.slice(prefix.length);
  if (payload.length !== Math.ceil(bytes.length / 3) * 4) return false;
  let at = 0;
  for (let index = 0; index < bytes.length; index += 3) {
    const a = bytes[index]!;
    const hasB = index + 1 < bytes.length;
    const hasC = index + 2 < bytes.length;
    const b = hasB ? bytes[index + 1]! : 0;
    const c = hasC ? bytes[index + 2]! : 0;
    const first = BASE64[a >> 2]!;
    const second = BASE64[((a & 3) << 4) | (b >> 4)]!;
    const third = hasB ? BASE64[((b & 15) << 2) | (c >> 6)]! : "=";
    const fourth = hasC ? BASE64[c & 63]! : "=";
    if (payload[at] !== first || payload[at + 1] !== second || payload[at + 2] !== third || payload[at + 3] !== fourth) {
      return false;
    }
    at += 4;
  }
  return true;
}

function matchingPoster(
  slide: HTMLElement,
  preview: ModelPreview,
  poster: Uint8Array,
  claimed: Set<SVGImageElement>,
): SVGImageElement | null {
  const matches: SVGImageElement[] = [];
  const images = slide.querySelectorAll<SVGImageElement>("svg image");
  for (const image of images) {
    if (claimed.has(image)) continue;
    const href = image.getAttribute("href") ?? image.getAttributeNS("http://www.w3.org/1999/xlink", "href");
    if (!href || !dataUrlMatches(poster, href)) continue;
    if (
      closeTo(image.getAttribute("x"), preview.x)
      && closeTo(image.getAttribute("y"), preview.y)
      && closeTo(image.getAttribute("width"), preview.width)
      && closeTo(image.getAttribute("height"), preview.height)
    ) matches.push(image);
  }
  return matches.length === 1 ? matches[0]! : null;
}

function groupCandidates(
  previews: readonly ModelPreview[],
  assets: Readonly<Record<string, Uint8Array>>,
  slideIndex: number,
  slide: HTMLElement,
): RenderGroup[] {
  const claimed = new Set<SVGImageElement>();
  const candidates: Candidate[] = [];
  const validatedSources = new Map<string, boolean>();
  let totalBytes = 0;

  for (const preview of previews) {
    if (preview.slideIndex !== slideIndex || preview.nativeView || candidates.length >= MAX_MODELS_PER_SLIDE) continue;
    const path = normalizeAssetPath(preview.src);
    const bytes = path ? assets[path] : undefined;
    if (!path || !bytes) continue;
    let valid = validatedSources.get(path);
    if (valid === undefined) {
      if (validatedSources.size >= MAX_MODELS_PER_SLIDE) continue;
      if (bytes.byteLength > MAX_GLTF_BYTES || totalBytes + bytes.byteLength > MAX_SLIDE_GLTF_BYTES) continue;
      totalBytes += bytes.byteLength;
      valid = isSelfContainedGlb(bytes);
      validatedSources.set(path, valid);
    }
    if (!valid) continue;
    const posterPath = normalizeAssetPath(preview.poster);
    const poster = posterPath ? assets[posterPath] : undefined;
    if (!poster) continue;
    const target = matchingPoster(slide, preview, poster, claimed);
    if (!target) continue;
    claimed.add(target);
    candidates.push({ preview, path, bytes, target });
  }

  const groups = new Map<string, RenderGroup>();
  for (const candidate of candidates) {
    const aspect = candidate.preview.width / candidate.preview.height;
    if (!Number.isFinite(aspect) || aspect <= 0) continue;
    const rotation = candidate.preview.rotation;
    const key = JSON.stringify([
      candidate.path,
      rotation.pitch,
      rotation.yaw,
      rotation.roll,
      Math.round(aspect * 1000),
    ]);
    let group = groups.get(key);
    if (!group) {
      group = {
        preview: candidate.preview,
        bytes: candidate.bytes,
        targets: [],
        maxWidth: 1,
        maxHeight: 1,
      };
      groups.set(key, group);
    }
    const svg = candidate.target.ownerSVGElement;
    const viewBox = svg?.viewBox.baseVal;
    const slideRect = svg?.getBoundingClientRect();
    if (!viewBox?.width || !viewBox.height || !slideRect || slideRect.width <= 0 || slideRect.height <= 0) continue;
    const pixelRatio = Math.min(window.devicePixelRatio || 1, 2);
    group.maxWidth = Math.max(group.maxWidth, Math.ceil(candidate.preview.width * (slideRect.width / viewBox.width) * pixelRatio));
    group.maxHeight = Math.max(group.maxHeight, Math.ceil(candidate.preview.height * (slideRect.height / viewBox.height) * pixelRatio));
    group.targets.push(candidate.target);
  }
  return [...groups.values()];
}

function renderDimensions(group: RenderGroup): [number, number] {
  const ratio = Math.min(1, MAX_RENDER_PIXELS / Math.max(group.maxWidth, group.maxHeight));
  return [Math.max(1, Math.round(group.maxWidth * ratio)), Math.max(1, Math.round(group.maxHeight * ratio))];
}

function hasVisiblePixels(renderer: THREE.WebGLRenderer, width: number, height: number): boolean {
  const pixels = new Uint8Array(width * height * 4);
  const context = renderer.getContext();
  context.readPixels(0, 0, width, height, context.RGBA, context.UNSIGNED_BYTE, pixels);
  for (let index = 3; index < pixels.length; index += 4) {
    if (pixels[index]! > 0) return true;
  }
  return false;
}

export class Model3dPreviewLayer {
  private renderer: THREE.WebGLRenderer | null = null;
  private rendered: RenderedPoster[] = [];
  private renderedPlaybackPosters: RenderedPlaybackPoster[] = [];
  private generation = 0;
  private signature: { response: object; slideIndex: number; slide: HTMLElement; surface: SVGSVGElement | null } | null = null;
  private pending = false;
  private completed = false;
  private observedSlide: HTMLElement | null = null;
  private lastUpdate: PreviewUpdate | null = null;
  private readonly resizeObserver: ResizeObserver | null;

  constructor() {
    this.resizeObserver = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => {
      const update = this.lastUpdate;
      if (!update) return;
      this.signature = null;
      this.update(update.response, update.previews, update.assets, update.slideIndex, update.slide, true);
    });
  }

  update(
    response: object,
    previews: readonly ModelPreview[],
    assets: Readonly<Record<string, Uint8Array>>,
    slideIndex: number,
    slide: HTMLElement,
    visible: boolean,
  ): void {
    if (!visible) {
      this.lastUpdate = null;
      if (this.observedSlide) this.resizeObserver?.unobserve(this.observedSlide);
      this.observedSlide = null;
      this.clear();
      this.signature = null;
      return;
    }

    this.lastUpdate = { response, previews, assets, slideIndex, slide };
    if (this.observedSlide !== slide) {
      if (this.observedSlide) this.resizeObserver?.unobserve(this.observedSlide);
      this.observedSlide = slide;
      this.resizeObserver?.observe(slide);
    }
    if (slide.getBoundingClientRect().width <= 0 || slide.getBoundingClientRect().height <= 0) {
      this.signature = null;
      return;
    }
    const surface = slide.querySelector("svg");

    const sameView = this.signature?.response === response
      && this.signature.slideIndex === slideIndex
      && this.signature.slide === slide
      && this.signature.surface === surface;
    if (sameView && (this.pending || this.completed && this.rendered.every(({ image }) => image.isConnected))) return;

    this.clear();
    this.signature = { response, slideIndex, slide, surface };
    const groups = groupCandidates(previews, assets, slideIndex, slide);
    if (!groups.length) {
      this.completed = true;
      return;
    }

    try {
      this.renderer = new THREE.WebGLRenderer({
        canvas: document.createElement("canvas"),
        alpha: true,
        antialias: true,
        preserveDrawingBuffer: true,
      });
      this.renderer.setClearColor(0x000000, 0);
      this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    } catch {
      this.renderer?.dispose();
      this.renderer = null;
      this.completed = true;
      return;
    }

    const generation = this.generation;
    this.pending = true;
    void this.renderGroups(groups, generation);
  }

  dispose(): void {
    this.resizeObserver?.disconnect();
    this.observedSlide = null;
    this.lastUpdate = null;
    this.clear();
    this.signature = null;
  }

  private async renderGroups(groups: readonly RenderGroup[], generation: number): Promise<void> {
    const renderer = this.renderer;
    if (!renderer) return;
    const manager = new THREE.LoadingManager();
    manager.setURLModifier((url) => {
      if (/^(?:data|blob):/i.test(url)) return url;
      throw new Error("External glTF resources are disabled in the Playground preview");
    });
    let resourceFailed = false;
    manager.onError = () => {
      resourceFailed = true;
    };
    const loader = staticPreviewLoader(manager);

    try {
      for (const group of groups) {
        if (generation !== this.generation) return;
        let gltf: Awaited<ReturnType<GLTFLoader["parseAsync"]>> | null = null;
        try {
          resourceFailed = false;
          gltf = await parseGlb(loader, group.bytes);
          if (generation !== this.generation) return;
          if (resourceFailed) continue;
          const model = makeRender(group.preview, gltf);
          const [width, height] = renderDimensions(group);
          renderer.setSize(width, height, false);
          renderer.setViewport(0, 0, width, height);
          renderer.setScissorTest(false);
          renderer.setClearColor(0x000000, 0);
          renderer.clear(true, true, true);
          if (model.camera instanceof THREE.PerspectiveCamera) {
            model.camera.aspect = width / height;
            model.camera.updateProjectionMatrix();
          } else if (model.camera instanceof THREE.OrthographicCamera) {
            const center = (model.camera.left + model.camera.right) / 2;
            const halfHeight = (model.camera.top - model.camera.bottom) / 2;
            const halfWidth = halfHeight * (width / height);
            model.camera.left = center - halfWidth;
            model.camera.right = center + halfWidth;
            model.camera.updateProjectionMatrix();
          }
          model.scene.updateMatrixWorld(true);
          renderer.render(model.scene, model.camera);
          if (!hasVisiblePixels(renderer, width, height)) continue;
          const renderedHref = renderer.domElement.toDataURL("image/png");
          if (!renderedHref.startsWith("data:image/png;base64,")) continue;
          if (generation !== this.generation) return;
          for (const image of group.targets) {
            const posterHref = image.getAttribute("href");
            const xlinkHref = image.getAttributeNS("http://www.w3.org/1999/xlink", "href");
            if ((!posterHref && !xlinkHref) || !image.isConnected) continue;
            this.rendered.push({
              image,
              href: posterHref,
              xlinkHref,
              x: image.getAttribute("x"),
              y: image.getAttribute("y"),
              width: image.getAttribute("width"),
              height: image.getAttribute("height"),
              renderedHref,
            });
            image.setAttribute("href", renderedHref);
          }
          await this.updatePlaybackPosters(generation);
        } catch {
          // Keep the original SVG poster when parsing, rendering, or capture fails.
        } finally {
          if (gltf) disposeScenes(gltf.scenes);
        }
      }
    } finally {
      if (generation === this.generation) {
        this.pending = false;
        this.completed = true;
        this.renderer?.dispose();
        this.renderer = null;
      }
    }
  }

  private clear(): void {
    this.generation++;
    this.pending = false;
    for (const { image, href, xlinkHref } of this.rendered) {
      if (!image.isConnected) continue;
      if (href === null) image.removeAttribute("href");
      else image.setAttribute("href", href);
      if (xlinkHref === null) image.removeAttributeNS("http://www.w3.org/1999/xlink", "href");
      else image.setAttributeNS("http://www.w3.org/1999/xlink", "xlink:href", xlinkHref);
    }
    this.rendered = [];
    for (const { image, src } of this.renderedPlaybackPosters) {
      if (image.isConnected) image.setAttribute("src", src);
    }
    this.renderedPlaybackPosters = [];
    this.renderer?.dispose();
    this.renderer = null;
    this.completed = false;
  }

  private async updatePlaybackPosters(generation: number): Promise<void> {
    const stage = this.signature?.slide.querySelector<HTMLElement>(".pl-finish") ?? this.signature?.slide;
    for (const image of stage?.querySelectorAll<HTMLImageElement>("img.pl-poster") ?? []) {
      if (!this.renderedPlaybackPosters.some((poster) => poster.image === image)) {
        const src = image.getAttribute("src") ?? image.src;
        const baseImage = new Image();
        baseImage.src = src;
        const base = baseImage.decode().then(() => baseImage);
        this.renderedPlaybackPosters.push({ image, src, base, canvas: document.createElement("canvas") });
      }
    }
    for (const poster of this.renderedPlaybackPosters) {
      if (!poster.image.isConnected || !this.rendered.length) continue;
      try {
        const [base, svg] = await Promise.all([poster.base, Promise.resolve(this.signature?.slide.querySelector("svg"))]);
        const viewBox = svg?.viewBox.baseVal;
        if (!svg || !viewBox?.width || !viewBox.height) continue;
        const canvas = poster.canvas;
        const scale = Math.min(1, MAX_PLAYBACK_PIXELS / Math.max(base.naturalWidth, base.naturalHeight));
        const canvasWidth = Math.max(1, Math.round(base.naturalWidth * scale));
        const canvasHeight = Math.max(1, Math.round(base.naturalHeight * scale));
        if (canvas.width !== canvasWidth || canvas.height !== canvasHeight) {
          canvas.width = canvasWidth;
          canvas.height = canvasHeight;
        }
        const context = canvas.getContext("2d");
        if (!context) continue;
        context.setTransform(1, 0, 0, 1, 0, 0);
        context.clearRect(0, 0, canvas.width, canvas.height);
        context.drawImage(base, 0, 0, canvas.width, canvas.height);
        const scaleX = canvas.width / viewBox.width;
        const scaleY = canvas.height / viewBox.height;
        for (const replacement of this.rendered) {
          if (generation !== this.generation) return;
          const target = replacement.image;
          const transform = target.getCTM();
          const width = Number(replacement.width);
          const height = Number(replacement.height);
          if (!target.isConnected || !transform || !Number.isFinite(width) || !Number.isFinite(height)) continue;
          replacement.renderedImage ??= (() => {
            const renderedImage = new Image();
            renderedImage.src = replacement.renderedHref;
            return renderedImage.decode().then(() => renderedImage);
          })();
          const renderedImage = await replacement.renderedImage;
          context.save();
          context.setTransform(
            transform.a * scaleX,
            transform.b * scaleY,
            transform.c * scaleX,
            transform.d * scaleY,
            (transform.e - viewBox.x) * scaleX,
            (transform.f - viewBox.y) * scaleY,
          );
          context.drawImage(renderedImage, 0, 0, width, height);
          context.restore();
        }
        if (generation === this.generation && poster.image.isConnected) {
          poster.image.setAttribute("src", canvas.toDataURL("image/png"));
        }
      } catch {
        // The original compiler-rendered slide remains visible if compositing fails.
      }
    }
  }
}
