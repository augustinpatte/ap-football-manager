import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import i18n, { i18nReady } from "../../i18n";
import type { BackupInfo } from "../../services/saveRecoveryService";
import SaveRecoveryPanel from "./SaveRecoveryPanel";

const listMock = vi.fn();
const backupMock = vi.fn();
const duplicateMock = vi.fn();
const restoreMock = vi.fn();

vi.mock("../../services/saveRecoveryService", () => ({
  listSaveBackups: (...a: unknown[]) => listMock(...a),
  backupSave: (...a: unknown[]) => backupMock(...a),
  duplicateSave: (...a: unknown[]) => duplicateMock(...a),
  restoreSaveBackup: (...a: unknown[]) => restoreMock(...a),
}));

const saves = [
  { id: "career-1", name: "First career" },
  { id: "career-2", name: "Second career" },
];

function backup(overrides: Partial<BackupInfo> = {}): BackupInfo {
  return {
    id: "backups/career-1.manual.20261201T100000.000Z.db",
    save_id: "career-1",
    kind: "manual",
    created_at: "2026-12-01T10:00:00Z",
    schema_version: 81,
    save_name: "First career",
    manager_name: "Jane Doe",
    team_name: "Alpha FC",
    size_bytes: 1000,
    usable: true,
    problem: null,
    ...overrides,
  };
}

describe("SaveRecoveryPanel", () => {
  beforeEach(async () => {
    await i18nReady;
    await i18n.changeLanguage("en");
    listMock.mockReset().mockResolvedValue([]);
    backupMock.mockReset();
    duplicateMock.mockReset();
    restoreMock.mockReset();
  });

  /** Given a chosen career, when Back up is pressed, then that career is backed up and the player is told. */
  it("backs up the chosen career and says so", async () => {
    backupMock.mockResolvedValue(backup());
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: i18n.t("saveRecovery.backUp") }));

    await waitFor(() => expect(backupMock).toHaveBeenCalledWith("career-1"));
    expect(await screen.findByRole("status")).toHaveTextContent(
      i18n.t("saveRecovery.backupDone", { name: "First career" }),
    );
  });

  /** Given a backup that fails, then no success is shown, the reason is in the player's words, and it says nothing changed. */
  it("shows no success when the backup fails, and says why", async () => {
    backupMock.mockRejectedValue("be.error.saveBackup.failed");
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={vi.fn()} />);

    fireEvent.click(screen.getByRole("button", { name: i18n.t("saveRecovery.backUp") }));

    const alert = await screen.findByRole("alert");
    expect(alert).toHaveTextContent(i18n.t("be.error.saveBackup.failed"));
    expect(alert).not.toHaveTextContent("be.error.");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
  });

  /** Given Duplicate, then the new career is handed to the list under a "(copy)" name. */
  it("duplicates the career and adds the copy to the list", async () => {
    const created = {
      id: "career-3",
      name: "First career (copy)",
      manager_name: "Jane Doe",
      team_name: "Alpha FC",
      db_filename: "career-3.db",
      checksum: "x",
      created_at: "2026-12-02T00:00:00Z",
      last_played_at: "2026-12-02T00:00:00Z",
    };
    duplicateMock.mockResolvedValue(created);
    const onCareerAdded = vi.fn();
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={onCareerAdded} />);

    fireEvent.click(screen.getByRole("button", { name: i18n.t("saveRecovery.duplicate") }));

    await waitFor(() => expect(onCareerAdded).toHaveBeenCalledWith(created));
    expect(duplicateMock).toHaveBeenCalledWith("career-1", "First career (copy)");
  });

  /**
   * Given a listed backup of each kind, then each says what it is (a player's backup, or the game's
   * automatic copy before an upgrade with the version it was at) and restoring is offered for both.
   */
  it("lists each backup for what it is and restores one as a new career", async () => {
    const upgrade = backup({
      id: "career-1.db.pre-v063.bak",
      kind: "pre_upgrade",
      schema_version: 62,
    });
    listMock.mockResolvedValue([backup(), upgrade]);
    const created = {
      ...saves[0],
      manager_name: "",
      team_name: "",
      db_filename: "n.db",
      checksum: "",
      created_at: "",
      last_played_at: "",
    };
    restoreMock.mockResolvedValue(created);
    const onCareerAdded = vi.fn();
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={onCareerAdded} />);

    expect(
      await screen.findByText(new RegExp(i18n.t("saveRecovery.kindManual"))),
    ).toBeInTheDocument();
    expect(
      screen.getByText(
        new RegExp(i18n.t("saveRecovery.kindPreUpgrade", { version: 62 }).replace(/[()]/g, "\\$&")),
      ),
    ).toBeInTheDocument();

    const restoreButtons = screen.getAllByRole("button", { name: i18n.t("saveRecovery.restore") });
    // Each restore button is described by its own copy, so a screen reader says which one.
    expect(restoreButtons[1]).toHaveAccessibleDescription(/First career/);
    fireEvent.click(restoreButtons[1]);

    await waitFor(() =>
      expect(restoreMock).toHaveBeenCalledWith(upgrade.id, "First career (restored)"),
    );
    await waitFor(() => expect(onCareerAdded).toHaveBeenCalledWith(created));
  });

  /** Given a copy that cannot be read, then its reason is shown and it cannot be restored. */
  it("does not offer to restore a copy that cannot be read", async () => {
    listMock.mockResolvedValue([
      backup({ usable: false, problem: "be.error.saveBackup.unusable", save_name: "" }),
    ]);
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={vi.fn()} />);

    expect(await screen.findByText(i18n.t("saveRecovery.unreadableName"))).toBeInTheDocument();
    expect(screen.getByRole("button", { name: i18n.t("saveRecovery.restore") })).toBeDisabled();
    expect(
      screen.getByText(
        i18n.t("saveRecovery.unreadable", { reason: i18n.t("be.error.saveBackup.unusable") }),
      ),
    ).toBeInTheDocument();
  });

  /** Given no careers at all, then no action is offered that has nothing to act on. */
  it("offers no backup action when there is no career", () => {
    render(<SaveRecoveryPanel saves={[]} onCareerAdded={vi.fn()} />);

    expect(
      screen.queryByRole("button", { name: i18n.t("saveRecovery.backUp") }),
    ).not.toBeInTheDocument();
    expect(screen.getByText(i18n.t("saveRecovery.noBackups"))).toBeInTheDocument();
  });

  /**
   * Given two careers,
   * When the second is chosen in the picker,
   * Then Back up and Duplicate act on the second, not on the first.
   */
  it("acts on the career that was chosen", async () => {
    backupMock.mockResolvedValue(backup({ save_id: "career-2" }));
    duplicateMock.mockResolvedValue({
      ...saves[1],
      manager_name: "",
      team_name: "",
      db_filename: "x.db",
      checksum: "",
      created_at: "",
      last_played_at: "",
    });
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={vi.fn()} />);

    fireEvent.click(screen.getByRole("combobox", { name: i18n.t("saveRecovery.career") }));
    fireEvent.click(await screen.findByRole("option", { name: "Second career" }));
    fireEvent.click(screen.getByRole("button", { name: i18n.t("saveRecovery.backUp") }));
    await waitFor(() => expect(backupMock).toHaveBeenCalledWith("career-2"));
    fireEvent.click(screen.getByRole("button", { name: i18n.t("saveRecovery.duplicate") }));

    await waitFor(() =>
      expect(duplicateMock).toHaveBeenCalledWith("career-2", "Second career (copy)"),
    );
  });

  /** Given a duplicate or a restore that fails, then nothing is added and the reason is shown. */
  it("adds no career and says why when a duplicate or a restore fails", async () => {
    listMock.mockResolvedValue([backup()]);
    duplicateMock.mockRejectedValue("be.error.saveBackup.failed");
    restoreMock.mockRejectedValue("be.error.saveBackup.unusable");
    const onCareerAdded = vi.fn();
    render(<SaveRecoveryPanel saves={saves} onCareerAdded={onCareerAdded} />);

    fireEvent.click(screen.getByRole("button", { name: i18n.t("saveRecovery.duplicate") }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      i18n.t("be.error.saveBackup.failed"),
    );
    fireEvent.click(await screen.findByRole("button", { name: i18n.t("saveRecovery.restore") }));
    await waitFor(() =>
      expect(screen.getByRole("alert")).toHaveTextContent(i18n.t("be.error.saveBackup.unusable")),
    );

    expect(onCareerAdded).not.toHaveBeenCalled();
  });
});
