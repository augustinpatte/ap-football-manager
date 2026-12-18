import { invoke } from "@tauri-apps/api/core";

/** One recovery copy of a career, as the backend read it from the copy itself. */
export interface BackupInfo {
  /** Names the copy for a restore (its path under the saves folder). */
  id: string;
  save_id: string;
  /** Made by the player's request, or by the game before it upgraded the career's schema. */
  kind: "manual" | "pre_upgrade";
  created_at: string;
  /** The schema the copy is at: what an older build must understand to read it back. */
  schema_version: number | null;
  save_name: string;
  manager_name: string;
  team_name: string;
  size_bytes: number;
  usable: boolean;
  /** A translation key saying why an unusable copy cannot be read. */
  problem: string | null;
}

export interface SavedCareer {
  id: string;
  name: string;
  manager_name: string;
  team_name: string;
  db_filename: string;
  checksum: string;
  created_at: string;
  last_played_at: string;
  schema_version?: number | null;
}

export function listSaveBackups(): Promise<BackupInfo[]> {
  return invoke("list_save_backups");
}

/** Copies the career as its file holds it (the last save). Nothing is changed if it fails. */
export function backupSave(saveId: string): Promise<BackupInfo> {
  return invoke("backup_save", { saveId });
}

/** A new, independent career identical to the saved one. */
export function duplicateSave(saveId: string, name: string): Promise<SavedCareer> {
  return invoke("duplicate_save", { saveId, name });
}

/** Brings a copy back as a NEW career; the current career and the copy are left as they are. */
export function restoreSaveBackup(backupId: string, name: string): Promise<SavedCareer> {
  return invoke("restore_save_backup", { backupId, name });
}
