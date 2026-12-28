import * as THREE from "three";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import { normalizeAssetPath } from "./lib/project";
import type { ModelPreview } from "../sdk/types";

const GLB_MAGIC = 0x46546c67;
const GLB_JSON = 0x4e4f534a;
const GLB_BIN = 0x004e4942;
const MAX_GLTF_BYTES = 16 * 1024 * 1024;

interface GlbDocument {
  asset?: { version?: string };
  buffers?: Array<{ byteLength?: number }>;
}

interface ModelRender {
  preview: ModelPreview;
  scene: THREE.Scene;
  root: THREE.Group;
  camera: THREE.Camera;
  source: THREE.Object3D;
}

function containsUri(value: unknown): boolean {
  if (Array.isArray(value)) return value.some(containsUri);
  if (!value || typeof value !== "object") return false;
  return Object.entries(value).some(([key, child]) => key === "uri" || containsUri(child));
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
  if (jsonType !== GLB_JSON || jsonLength % 4 !== 0 || offset + jsonLength > bytes.length) return null;

  let document: GlbDocument;
  try {
    document = JSON.parse(new TextDecoder().decode(bytes.subarray(offset, offset + jsonLength))) as GlbDocument;
  } catch {
    return null;
  }
  offset += jsonLength;
  if (document.asset?.version !== "2.0" || containsUri(document)) return null;

  const buffers = document.buffers ?? [];
  if (!Array.isArray(buffers) || buffers.length > 1) return null;
  if (offset === bytes.length) return buffers.length === 0 ? document : null;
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
  return document;
}

export function isSelfContainedGlb(bytes: Uint8Array): boolean {
  return readDocument(bytes) !== null;
}

function disposeObject(object: THREE.Object3D): void {
  object.traverse((child) => {
    const mesh = child as THREE.Mesh;
    mesh.geometry?.dispose();
    const materials = Array.isArray(mesh.material) ? mesh.material : [mesh.material];
    for (const material of materials) {
      if (!material) continue;
      for (const value of Object.values(material)) {
        if (value instanceof THREE.Texture) value.dispose();
      }
      material.dispose();
    }
  });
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

  const root = new THREE.Group();
  root.rotation.set(
    (preview.rotation.pitch / 60_000) * THREE.MathUtils.DEG2RAD,
    (preview.rotation.yaw / 60_000) * THREE.MathUtils.DEG2RAD,
    (preview.rotation.roll / 60_000) * THREE.MathUtils.DEG2RAD,
  );
  root.add(gltf.scene);
  scene.add(root);

  let camera = root.getObjectByProperty("isCamera", true) as THREE.Camera | undefined;
  if (!camera) {
    const bounds = new THREE.Box3().setFromObject(root);
    const sphere = bounds.getBoundingSphere(new THREE.Sphere());
    const radius = Math.max(sphere.radius, 0.5);
    const perspective = new THREE.PerspectiveCamera(35, preview.width / preview.height, radius / 1000, radius * 100);
    perspective.position.copy(sphere.center).add(new THREE.Vector3(2.2, 1.5, 3.2).multiplyScalar(radius * 1.6));
    perspective.lookAt(sphere.center);
    camera = perspective;
  }
  scene.updateMatrixWorld(true);
  return { preview, scene, root, camera, source: gltf.scene };
}

export class Model3dPreviewLayer {
  private readonly stage: HTMLElement;
  private readonly overlay: HTMLDivElement;
  private readonly canvas: HTMLCanvasElement;
  private readonly resizeObserver: ResizeObserver | null;
  private renderer: THREE.WebGLRenderer | null = null;
  private models: ModelRender[] = [];
  private slideContainer: HTMLElement | null = null;
  private slideWidth = 0;
  private slideHeight = 0;
  private generation = 0;
  private signature: { response: object; slideIndex: number } | null = null;

  constructor(stage: HTMLElement) {
    this.stage = stage;
    this.overlay = document.createElement("div");
    this.overlay.className = "model3d-preview-overlay";
    this.overlay.setAttribute("aria-hidden", "true");
    this.canvas = document.createElement("canvas");
    this.canvas.className = "model3d-preview-canvas";
    this.canvas.setAttribute("aria-hidden", "true");
    this.overlay.appendChild(this.canvas);
    this.stage.appendChild(this.overlay);
    this.resizeObserver = typeof ResizeObserver === "undefined" ? null : new ResizeObserver(() => this.render());
    this.resizeObserver?.observe(this.stage);
  }

  update(
    response: object,
    previews: readonly ModelPreview[],
    assets: Readonly<Record<string, Uint8Array>>,
    slideIndex: number,
    slideContainer: HTMLElement,
    slideWidth: number,
    slideHeight: number,
    visible: boolean,
  ): void {
    if (this.slideContainer !== slideContainer) {
      if (this.slideContainer) this.resizeObserver?.unobserve(this.slideContainer);
      this.resizeObserver?.observe(slideContainer);
    }
    this.slideContainer = slideContainer;
    this.slideWidth = slideWidth;
    this.slideHeight = slideHeight;
    if (!visible) {
      this.overlay.hidden = true;
      this.clearModels();
      this.signature = null;
      return;
    }

    const candidates = previews
      .filter((preview) => preview.slideIndex === slideIndex)
      .flatMap((preview) => {
        const path = normalizeAssetPath(preview.src);
        const bytes = path ? assets[path] : undefined;
        return bytes && isSelfContainedGlb(bytes) ? [{ preview, bytes }] : [];
      });
    if (this.signature?.response === response && this.signature.slideIndex === slideIndex) {
      this.overlay.hidden = this.models.length === 0;
      this.render();
      return;
    }

    this.clearModels();
    this.signature = { response, slideIndex };
    this.overlay.hidden = true;
    if (!candidates.length || !slideWidth || !slideHeight) return;

    const manager = new THREE.LoadingManager();
    manager.setURLModifier((url) => {
      if (/^(?:data|blob):/i.test(url)) return url;
      throw new Error("External glTF resources are disabled in the Playground preview");
    });
    try {
      this.renderer = new THREE.WebGLRenderer({ canvas: this.canvas, alpha: true, antialias: true, preserveDrawingBuffer: true });
      this.renderer.setClearColor(0x000000, 0);
      this.renderer.outputColorSpace = THREE.SRGBColorSpace;
    } catch {
      this.clearModels();
      return;
    }

    const generation = this.generation;
    const loader = new GLTFLoader(manager);
    void Promise.all(candidates.map(async ({ preview, bytes }) => {
      try {
        const gltf = await parseGlb(loader, bytes);
        if (generation !== this.generation) {
          disposeObject(gltf.scene);
          return null;
        }
        return makeRender(preview, gltf);
      } catch {
        return null;
      }
    })).then((models) => {
      if (generation !== this.generation) {
        for (const model of models) if (model) disposeObject(model.source);
        return;
      }
      this.models = models.filter((model): model is ModelRender => model !== null);
      if (!this.models.length) {
        this.clearModels();
        return;
      }
      this.overlay.hidden = false;
      this.render();
    });
  }

  dispose(): void {
    this.resizeObserver?.disconnect();
    this.clearModels();
    this.overlay.remove();
  }

  private clearModels(): void {
    this.generation++;
    for (const model of this.models) disposeObject(model.source);
    this.models = [];
    this.renderer?.dispose();
    this.renderer = null;
    this.canvas.width = 1;
    this.canvas.height = 1;
  }

  private render(): void {
    const renderer = this.renderer;
    const container = this.slideContainer;
    if (!renderer || !container || this.overlay.hidden) return;
    const stageRect = this.stage.getBoundingClientRect();
    const slideRect = container.getBoundingClientRect();
    if (slideRect.width <= 0 || slideRect.height <= 0) return;

    this.overlay.style.left = `${slideRect.left - stageRect.left}px`;
    this.overlay.style.top = `${slideRect.top - stageRect.top}px`;
    this.overlay.style.width = `${slideRect.width}px`;
    this.overlay.style.height = `${slideRect.height}px`;
    const ratio = Math.min(window.devicePixelRatio || 1, 2, 2048 / Math.max(slideRect.width, slideRect.height));
    const width = Math.max(1, Math.round(slideRect.width * ratio));
    const height = Math.max(1, Math.round(slideRect.height * ratio));
    renderer.setPixelRatio(1);
    renderer.setSize(width, height, false);
    renderer.setScissorTest(true);
    renderer.setViewport(0, 0, width, height);
    renderer.setScissor(0, 0, width, height);
    renderer.setClearColor(0x000000, 0);
    renderer.clear(true, true, true);

    for (const model of this.models) {
      const left = Math.round((model.preview.x / this.slideWidth) * width);
      const top = Math.round((model.preview.y / this.slideHeight) * height);
      const modelWidth = Math.round((model.preview.width / this.slideWidth) * width);
      const modelHeight = Math.round((model.preview.height / this.slideHeight) * height);
      if (modelWidth <= 0 || modelHeight <= 0) continue;
      const bottom = height - top - modelHeight;
      renderer.setViewport(left, bottom, modelWidth, modelHeight);
      renderer.setScissor(left, bottom, modelWidth, modelHeight);
      renderer.clearDepth();
      if (model.camera instanceof THREE.PerspectiveCamera) {
        model.camera.aspect = modelWidth / modelHeight;
        model.camera.updateProjectionMatrix();
      }
      model.scene.updateMatrixWorld(true);
      renderer.render(model.scene, model.camera);
    }
    renderer.setScissorTest(false);
  }
}
