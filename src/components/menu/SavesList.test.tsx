import { render, screen, within } from "@testing-library/react";
import { beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import i18n, { i18nReady } from "../../i18n";
import SavesList from "./SavesList";

vi.mock("../../services/saveRecoveryService", () => ({
  listSaveBackups: async () => [],
  backupSave: vi.fn(),
  duplicateSave: vi.fn(),
  restoreSaveBackup: vi.fn(),
}));

// Uses the real i18n instance rather than a mocked `t`, because two of these
// tests are about what i18next itself does with the value: resolving a
// backend-generated key, and escaping player text before it reaches
// `dangerouslySetInnerHTML`.
beforeAll(async () => {
  await i18nReady;
  await i18n.changeLanguage("en");
});

function save(
  overrides: Partial<{
    id: string;
    name: string;
    manager_name: string;
    team_name: string;
    schema_version: number | null;
  }> = {},
) {
  return {
    id: "save-1",
    name: "Old Save",
    manager_name: "Jane Doe",
    team_name: "Alpha FC",
    db_filename: "save-1.db",
    checksum: "abc",
    created_at: "2026-08-01T00:00:00Z",
    last_played_at: "2026-08-02T00:00:00Z",
    ...overrides,
  };
}

function renderList(saves: ReturnType<typeof save>[], confirmDeleteId: string | null = null) {
  render(
    <SavesList
      saves={saves}
      isLoading={false}
      confirmDeleteId={confirmDeleteId}
      onLoad={vi.fn()}
      onDelete={vi.fn()}
      onConfirmDelete={vi.fn()}
      onCareerAdded={vi.fn()}
      onClose={vi.fn()}
    />,
  );
}

describe("SavesList", () => {
  beforeEach(async () => {
    await i18n.changeLanguage("en");
  });

  it("resolves a save name the game generated as a translation key", () => {
    renderList([save({ name: "be.save.defaultName?manager=Jane%20Doe" })]);

    // The list row itself (the name is also in the recovery panel's picker, which is not the list).
    expect(
      within(screen.getByRole("button", { name: /Alpha FC/ })).getByText("Jane Doe's Career"),
    ).toBeInTheDocument();
    expect(screen.queryByText(/be\.save\./)).not.toBeInTheDocument();
  });

  it("translates that name into the player's language", async () => {
    await i18n.changeLanguage("fr");
    renderList([save({ name: "be.save.defaultName?manager=Jane%20Doe" })]);

    // The list row itself (the name is also in the recovery panel's picker, which is not the list).
    expect(
      within(screen.getByRole("button", { name: /Alpha FC/ })).getByText("Carrière de Jane Doe"),
    ).toBeInTheDocument();
    expect(screen.queryByText(/be\.save\./)).not.toBeInTheDocument();
  });

  // Saves written before the key existed, and any the player renamed, are
  // plain text and must survive untouched.
  it("shows a plain save name unchanged", () => {
    renderList([save({ name: "My 1997 run" })]);

    // The list row itself (the name is also in the recovery panel's picker, which is not the list).
    expect(
      within(screen.getByRole("button", { name: /Alpha FC/ })).getByText("My 1997 run"),
    ).toBeInTheDocument();
    expect(screen.queryByText(/be\.save\./)).not.toBeInTheDocument();
  });

  // `menu.deleteConfirm` carries its own <strong> markup, so it is rendered
  // through dangerouslySetInnerHTML. The save name inside it is player text.
  it("escapes markup in a save name instead of rendering it", () => {
    const { container } = render(
      <SavesList
        saves={[save({ name: '<img src=x onerror="alert(1)">' })]}
        isLoading={false}
        confirmDeleteId="save-1"
        onLoad={vi.fn()}
        onDelete={vi.fn()}
        onConfirmDelete={vi.fn()}
        onCareerAdded={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(container.querySelector("img")).toBeNull();
    // The <strong> the translation itself provides must still be real markup.
    expect(container.querySelector("strong")).not.toBeNull();
    expect(container.textContent).toContain('<img src=x onerror="alert(1)">');
  });

  /**
   * Given the Load Game list, whose close control is an icon alone
   * When it is looked up by what a screen reader announces
   * Then it is named "Close" and shows a focus ring.
   */
  it("names its close control and gives it a focus ring", () => {
    renderList([save()]);

    const close = screen.getByRole("button", { name: "Close" });
    expect(close).toHaveClass("focus-visible:ring-focus");
  });

  /**
   * Given a career written by a version too old to read its names without upgrading it,
   * When the list is shown,
   * Then it says why there are no details, with the save version, and does not call the manager
   *      unemployed (a claim the file never made).
   */
  it("explains an older career without names instead of calling it unemployed", () => {
    renderList([save({ manager_name: "", team_name: "", schema_version: 12 })]);

    expect(
      screen.getByText(i18n.t("menu.olderVersionNotice", { version: 12 })),
    ).toBeInTheDocument();
    expect(screen.queryByText(i18n.t("managersWorld.unemployed"))).not.toBeInTheDocument();
  });

  /** Given a manager with a name and no club, then the list still says unemployed (the real case). */
  it("still shows unemployed for a manager who has no club", () => {
    renderList([save({ team_name: "", schema_version: 81 })]);

    expect(screen.getByText(i18n.t("managersWorld.unemployed"))).toBeInTheDocument();
  });
});
