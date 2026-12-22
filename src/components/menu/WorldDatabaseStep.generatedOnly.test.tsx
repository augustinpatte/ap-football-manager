import { render, screen } from "@testing-library/react";
import { beforeAll, expect, it, vi } from "vitest";

import i18n, { i18nReady } from "../../i18n";
import WorldDatabaseStep from "./WorldDatabaseStep";

vi.mock("../../lib/worldImport", () => ({ WORLD_IMPORT_OFFERED: false }));
vi.mock("../../services/worldDatabaseService", () => ({
  listWorldDatabases: () => Promise.resolve([]),
  findFm24WorldSource: () => Promise.resolve(null),
  installFm24World: () => Promise.reject(new Error("must not be offered")),
  getFm24InstallStatus: () => Promise.resolve({ installed: false, outdated: false }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: () => Promise.resolve(null) }));

beforeAll(async () => {
  await i18nReady;
  await i18n.changeLanguage("en");
});

/** Given a build made for other people, when a world is chosen, then only the generated one is offered. */
it("offers no Football Manager import in a generated-world build", async () => {
  render(<WorldDatabaseStep onNext={vi.fn()} onBack={vi.fn()} onClose={vi.fn()} />);

  expect(
    await screen.findByRole("button", { name: new RegExp(i18n.t("apfmWorld.demo.name")) }),
  ).toBeInTheDocument();
  expect(screen.queryByText(i18n.t("apfmWorld.fm24.name"))).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: i18n.t("apfmWorld.install") })).toBeNull();
});
