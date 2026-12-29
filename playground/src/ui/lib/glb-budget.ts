const MAX_NODES = 4096;
const MAX_DEPTH = 64;
const MAX_SCENES = 32;
const MAX_SCENE_VISITS = 8192;
const MAX_PRIMITIVES = 4096;
const MAX_RENDER_VERTICES = 4_000_000;
const MAX_SKIN_JOINTS = 256;
const MAX_TOTAL_SKIN_JOINTS = 4096;
const MAX_BUFFER_VIEWS = 8192;
const MAX_BUFFER_VIEW_BYTES = 32 * 1024 * 1024;
const MAX_TEXTURE_EDGE = 4096;
const MAX_TEXTURE_PIXELS = 16 * 1024 * 1024;

export interface GlbSceneData {
  accessors?: Array<{ count?: number } | null>;
  meshes?: Array<{ primitives?: unknown[] } | null>;
  nodes?: Array<{ mesh?: number; skin?: number; children?: number[]; extensions?: Record<string, unknown> } | null>;
  skins?: Array<{ joints?: number[]; inverseBindMatrices?: number } | null>;
  scenes?: Array<{ nodes?: number[] } | null>;
  scene?: number;
  images?: Array<{ bufferView?: number; mimeType?: string } | null>;
  bufferViews?: Array<{ buffer?: number; byteOffset?: number; byteLength?: number } | null>;
  textures?: unknown[];
}

function index(value: unknown, length: number): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0 && value < length;
}

export function withinSceneBudget(document: GlbSceneData): boolean {
  const { nodes = [], scenes = [], meshes = [], accessors = [], skins = [] } = document;
  if (!Array.isArray(nodes) || nodes.length > MAX_NODES || !Array.isArray(scenes) || scenes.length > MAX_SCENES
    || !Array.isArray(meshes) || meshes.length > MAX_PRIMITIVES || !Array.isArray(accessors)) return false;
  if (document.scene !== undefined && !index(document.scene, scenes.length)) return false;
  if (!Array.isArray(skins) || skins.length > MAX_NODES) return false;
  let totalJoints = 0;
  for (const skin of skins) {
    if (!skin || !Array.isArray(skin.joints) || skin.joints.length === 0 || skin.joints.length > MAX_SKIN_JOINTS
      || !skin.joints.every((joint) => index(joint, nodes.length)) || new Set(skin.joints).size !== skin.joints.length) return false;
    if (skin.inverseBindMatrices !== undefined && (!index(skin.inverseBindMatrices, accessors.length)
      || accessors[skin.inverseBindMatrices]?.count !== skin.joints.length)) return false;
    totalJoints += skin.joints.length;
    if (totalJoints > MAX_TOTAL_SKIN_JOINTS) return false;
  }

  const meshWork: Array<{ draws: number; vertices: number }> = [];
  let primitiveCount = 0;
  for (const mesh of meshes) {
    if (!mesh || !Array.isArray(mesh.primitives) || !mesh.primitives.length) return false;
    primitiveCount += mesh.primitives.length;
    if (primitiveCount > MAX_PRIMITIVES) return false;
    let vertices = 0;
    for (const primitive of mesh.primitives) {
      if (!primitive || typeof primitive !== "object") return false;
      const { attributes, indices, targets } = primitive as {
        attributes?: Record<string, unknown>; indices?: unknown; targets?: unknown[];
      };
      if (!attributes || !index(attributes.POSITION, accessors.length)
        || (indices !== undefined && !index(indices, accessors.length))) return false;
      if (targets !== undefined && (!Array.isArray(targets) || targets.length > 32)) return false;
      const count = accessors[indices ?? attributes.POSITION]?.count;
      if (count === undefined || !Number.isSafeInteger(count) || count < 0) return false;
      vertices += count * (1 + (targets?.length ?? 0));
      if (vertices > MAX_RENDER_VERTICES) return false;
    }
    meshWork.push({ draws: mesh.primitives.length, vertices });
  }

  const parents = new Uint8Array(nodes.length);
  const depths = new Uint8Array(nodes.length);
  const childLists: number[][] = [];
  const instances = new Float64Array(nodes.length).fill(1);
  for (const [nodeIndex, node] of nodes.entries()) {
    if (!node || typeof node !== "object" || Array.isArray(node)) return false;
    if (node.mesh !== undefined && !index(node.mesh, meshWork.length)) return false;
    if (node.skin !== undefined && (node.mesh === undefined || !index(node.skin, skins.length))) return false;
    const children = node.children === undefined ? [] : node.children;
    if (!Array.isArray(children) || children.length > nodes.length) return false;
    for (const child of children) {
      if (!index(child, nodes.length) || parents[child] !== 0) return false;
      parents[child] = 1;
    }
    childLists.push(children);
    const instancing = node.extensions?.EXT_mesh_gpu_instancing as { attributes?: Record<string, number> } | undefined;
    if (instancing) {
      const first = Object.values(instancing.attributes ?? {})[0];
      if (!index(first, accessors.length)) return false;
      instances[nodeIndex] = accessors[first]?.count ?? 0;
    }
  }

  const pending: number[] = [];
  for (const [nodeIndex, parent] of parents.entries()) if (!parent) pending.push(nodeIndex);
  for (let cursor = 0; cursor < pending.length; cursor++) {
    const nodeIndex = pending[cursor]!;
    const depth = depths[nodeIndex]! + 1;
    if (depth > MAX_DEPTH) return false;
    for (const child of childLists[nodeIndex]!) {
      depths[child] = depth;
      pending.push(child);
    }
  }
  if (pending.length !== nodes.length) return false;

  let visits = 0;
  let draws = 0;
  let vertices = 0;
  for (const scene of scenes) {
    if (!scene || typeof scene !== "object" || Array.isArray(scene)) return false;
    const roots = scene.nodes === undefined ? [] : scene.nodes;
    if (!Array.isArray(roots) || roots.length > nodes.length) return false;
    const distinct = new Set<number>();
    const queue: number[] = [];
    for (const root of roots) {
      if (!index(root, nodes.length) || parents[root] || distinct.has(root)) return false;
      distinct.add(root);
      queue.push(root);
    }
    for (let cursor = 0; cursor < queue.length; cursor++) {
      const nodeIndex = queue[cursor]!;
      const meshIndex = nodes[nodeIndex]?.mesh;
      if (meshIndex !== undefined) {
        const work = meshWork[meshIndex]!;
        draws += work.draws;
        vertices += work.vertices * instances[nodeIndex]!;
      }
      if (++visits > MAX_SCENE_VISITS || draws > MAX_PRIMITIVES || vertices > MAX_RENDER_VERTICES) return false;
      for (const child of childLists[nodeIndex]!) queue.push(child);
    }
  }
  return true;
}

function pngSize(bytes: DataView): [number, number] | null {
  if (bytes.byteLength < 33 || bytes.getUint32(0) !== 0x89504e47 || bytes.getUint32(4) !== 0x0d0a1a0a
    || bytes.getUint32(8) !== 13 || bytes.getUint32(12) !== 0x49484452) return null;
  for (let offset = 33; offset + 12 <= bytes.byteLength;) {
    const end = offset + 12 + bytes.getUint32(offset);
    if (end > bytes.byteLength) return null;
    const kind = bytes.getUint32(offset + 4);
    if (kind === 0x6163544c || kind === 0x49484452) return null;
    if (kind === 0x49454e44 && end === bytes.byteLength) return [bytes.getUint32(16), bytes.getUint32(20)];
    offset = end;
  }
  return null;
}

function jpegSize(bytes: DataView): [number, number] | null {
  if (bytes.byteLength < 4 || bytes.getUint16(0) !== 0xffd8) return null;
  for (let offset = 2; offset + 4 <= bytes.byteLength;) {
    if (bytes.getUint8(offset++) !== 0xff) return null;
    while (offset < bytes.byteLength && bytes.getUint8(offset) === 0xff) offset++;
    if (offset + 3 > bytes.byteLength) return null;
    const marker = bytes.getUint8(offset++);
    if (marker === 0xda || marker === 0xd9 || marker === 0xd8) return null;
    const length = bytes.getUint16(offset);
    if (length < 2 || offset + length > bytes.byteLength) return null;
    if (marker >= 0xc0 && marker <= 0xcf && marker !== 0xc4 && marker !== 0xc8 && marker !== 0xcc) {
      if (length < 8 || (marker !== 0xc0 && marker !== 0xc1 && marker !== 0xc2)) return null;
      return [bytes.getUint16(offset + 5), bytes.getUint16(offset + 3)];
    }
    offset += length;
  }
  return null;
}

export function withinBinaryBudget(document: GlbSceneData, binary: Uint8Array): boolean {
  const { images = [], bufferViews = [], textures = [] } = document;
  if (!Array.isArray(images) || images.length > 32 || !Array.isArray(bufferViews)
    || bufferViews.length > MAX_BUFFER_VIEWS || !Array.isArray(textures) || textures.length > 64) return false;
  let viewBytes = 0;
  for (const view of bufferViews) {
    if (!view || view.buffer !== 0) return false;
    const offset = view.byteOffset ?? 0;
    const length = view.byteLength ?? 0;
    if (!index(offset, binary.length) || !Number.isSafeInteger(length) || length < 1 || length > binary.length - offset) return false;
    viewBytes += length;
    if (viewBytes > MAX_BUFFER_VIEW_BYTES) return false;
  }
  const pixelsByImage: number[] = [];
  let pixels = 0;
  for (const image of images) {
    if (!image || !index(image.bufferView, bufferViews.length)) return false;
    const view = bufferViews[image.bufferView];
    if (!view) return false;
    const bytes = new DataView(binary.buffer, binary.byteOffset + (view.byteOffset ?? 0), view.byteLength);
    const size = image.mimeType === "image/png" ? pngSize(bytes)
      : image.mimeType === "image/jpeg" ? jpegSize(bytes) : null;
    if (!size || size.some((edge) => edge < 1 || edge > MAX_TEXTURE_EDGE)) return false;
    const area = size[0] * size[1];
    pixelsByImage.push(area);
    pixels += area;
    if (pixels > MAX_TEXTURE_PIXELS) return false;
  }
  for (const texture of textures) {
    if (!texture || typeof texture !== "object") return false;
    const { source, extensions } = texture as { source?: unknown; extensions?: object };
    if (extensions !== undefined || !index(source, pixelsByImage.length)) return false;
    pixels += pixelsByImage[source]!;
    if (pixels > MAX_TEXTURE_PIXELS) return false;
  }
  return true;
}
