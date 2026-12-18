import { type JSX, useCallback, useEffect, useId, useState } from "react";
import { useTranslation } from "react-i18next";

import { formatDate } from "../../lib/helpers";
import {
  backupSave,
  duplicateSave,
  listSaveBackups,
  restoreSaveBackup,
  type BackupInfo,
  type SavedCareer,
} from "../../services/saveRecoveryService";
import { resolveBackendKeyError, resolveBackendText } from "../../utils/backendI18n";
import { Button, Select } from "../ui";

interface SaveRecoveryPanelProps {
  saves: { id: string; name: string }[];
  /** A career was added (a duplicate or a restore): the list above must show it. */
  onCareerAdded: (career: SavedCareer) => void;
}

type Notice = { kind: "ok" | "error"; text: string };

/**
 * Copies of careers, in the player's words: make a backup, duplicate a career, and bring a copy
 * back as a new career. Nothing here overwrites a career, so every action is safe to try; a failure
 * says so and changes nothing.
 */
export default function SaveRecoveryPanel({
  saves,
  onCareerAdded,
}: SaveRecoveryPanelProps): JSX.Element {
  const { t, i18n } = useTranslation();
  const headingId = useId();
  const selectId = useId();
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [selectedId, setSelectedId] = useState<string>(saves[0]?.id ?? "");
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  useEffect(() => {
    if (!saves.some((s) => s.id === selectedId)) setSelectedId(saves[0]?.id ?? "");
  }, [saves, selectedId]);

  const refreshBackups = useCallback(async () => {
    try {
      setBackups(await listSaveBackups());
    } catch {
      setBackups([]);
    }
  }, []);

  useEffect(() => {
    void refreshBackups();
  }, [refreshBackups]);

  const nameOf = (saveId: string): string => {
    const found = saves.find((s) => s.id === saveId);
    return found ? resolveBackendText(found.name, found.name) : "";
  };

  const run = async (action: () => Promise<Notice | null>) => {
    if (busy) return;
    setBusy(true);
    setNotice(null);
    try {
      setNotice(await action());
    } catch (failure) {
      setNotice({ kind: "error", text: resolveBackendKeyError(failure, t("saveRecovery.failed")) });
    } finally {
      setBusy(false);
      void refreshBackups();
    }
  };

  const backUp = () =>
    run(async () => {
      const made = await backupSave(selectedId);
      return { kind: "ok", text: t("saveRecovery.backupDone", { name: nameOf(made.save_id) }) };
    });

  const duplicate = () =>
    run(async () => {
      const name = t("saveRecovery.copyName", { name: nameOf(selectedId) });
      const created = await duplicateSave(selectedId, name);
      onCareerAdded(created);
      return { kind: "ok", text: t("saveRecovery.duplicateDone", { name }) };
    });

  const restore = (backup: BackupInfo) =>
    run(async () => {
      const name = t("saveRecovery.restoredName", {
        name: resolveBackendText(backup.save_name, backup.save_name),
      });
      const created = await restoreSaveBackup(backup.id, name);
      onCareerAdded(created);
      return { kind: "ok", text: t("saveRecovery.restoreDone", { name }) };
    });

  const kindLabel = (backup: BackupInfo): string =>
    backup.kind === "manual"
      ? t("saveRecovery.kindManual")
      : backup.schema_version === null
        ? t("saveRecovery.kindPreUpgradeUnknown")
        : t("saveRecovery.kindPreUpgrade", { version: backup.schema_version });

  return (
    <section
      aria-labelledby={headingId}
      className="mt-2 flex flex-col gap-3 border-t border-line pt-4"
    >
      <h3 id={headingId} className="font-heading text-heading font-bold uppercase text-fg">
        {t("saveRecovery.title")}
      </h3>
      <p className="text-body text-fg-muted">{t("saveRecovery.explain")}</p>

      {saves.length > 0 && (
        <div className="flex flex-wrap items-end gap-3">
          <div className="flex min-w-48 flex-1 flex-col gap-1">
            <label htmlFor={selectId} className="text-caption text-fg-muted">
              {t("saveRecovery.career")}
            </label>
            <Select
              id={selectId}
              value={selectedId}
              onChange={(event) => setSelectedId(event.target.value)}
              disabled={busy}
            >
              {saves.map((save) => (
                <option key={save.id} value={save.id}>
                  {resolveBackendText(save.name, save.name)}
                </option>
              ))}
            </Select>
          </div>
          <Button variant="outline" disabled={busy || !selectedId} onClick={() => void backUp()}>
            {t("saveRecovery.backUp")}
          </Button>
          <Button variant="outline" disabled={busy || !selectedId} onClick={() => void duplicate()}>
            {t("saveRecovery.duplicate")}
          </Button>
        </div>
      )}

      {/* The status region exists before it has text, so a success is announced reliably. */}
      <div role="status" aria-live="polite">
        {notice?.kind === "ok" && (
          <p className="rounded-lg bg-positive-tint px-3 py-2 text-body text-positive">
            {notice.text}
          </p>
        )}
      </div>
      {notice?.kind === "error" && (
        <p role="alert" className="rounded-lg bg-danger-tint px-3 py-2 text-body text-danger">
          {notice.text}
        </p>
      )}

      {backups.length === 0 ? (
        <p className="text-body text-fg-muted">{t("saveRecovery.noBackups")}</p>
      ) : (
        <ul className="flex flex-col gap-2">
          {backups.map((backup, index) => (
            <li
              key={backup.id}
              className="flex flex-wrap items-center justify-between gap-3 rounded-lg border border-line bg-panel px-3 py-2"
            >
              <div className="flex min-w-0 flex-col">
                <span
                  id={`backup-name-${index}-${headingId}`}
                  className="truncate font-bold text-fg"
                >
                  {backup.usable
                    ? resolveBackendText(backup.save_name, backup.save_name)
                    : t("saveRecovery.unreadableName")}
                </span>
                <span className="text-caption text-fg-muted">
                  {kindLabel(backup)}
                  {backup.created_at ? ` · ${formatDate(backup.created_at, i18n.language)}` : ""}
                </span>
                {!backup.usable && (
                  <span className="text-caption text-danger">
                    {t("saveRecovery.unreadable", {
                      reason: resolveBackendKeyError(
                        backup.problem ?? "",
                        t("saveRecovery.failed"),
                      ),
                    })}
                  </span>
                )}
              </div>
              <Button
                variant="outline"
                aria-describedby={`backup-name-${index}-${headingId}`}
                disabled={busy || !backup.usable}
                onClick={() => void restore(backup)}
              >
                {t("saveRecovery.restore")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
