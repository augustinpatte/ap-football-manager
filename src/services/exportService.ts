import { invoke } from "@tauri-apps/api/core";

/** Asks where to save and writes there; `false` when the player cancels the dialog. */
export async function saveExport(fileName: string, contents: string): Promise<boolean> {
  return (await invoke<boolean>("save_export", { fileName, contents })) === true;
}
