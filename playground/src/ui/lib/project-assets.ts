import type { PresentlibClient } from "../../sdk/client";
import type { AppStore } from "../state";
import { checkAddAssetFile, extensionOf } from "./project";

export function addProjectAsset(
  store: AppStore, client: PresentlibClient, generation: number, path: string, bytes: Uint8Array,
): Promise<string[] | null> {
  return store.runProjectMutation(async () => {
    if (store.getProjectGeneration() !== generation) return null;
    const problem = checkAddAssetFile(store.getState().project, path, bytes);
    if (problem) throw new Error(problem);
    const extension = extensionOf(path);
    let families: string[] = [];
    if (extension === "ttf" || extension === "otf") {
      families = (await client.addFont(bytes)).map((face) => face.family);
    } else {
      await client.addAsset(path, bytes);
    }
    const { project } = store.getState();
    store.setState({ project: { ...project, assets: { ...project.assets, [path]: bytes }, updatedAt: Date.now() } });
    return families;
  });
}
