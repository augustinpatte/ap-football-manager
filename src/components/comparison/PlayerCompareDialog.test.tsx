import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { type ComparedPlayer, comparePlayers } from "../../services/analysisService";
import { saveExport } from "../../services/exportService";
import type { GameStateData } from "../../store/gameStore";
import CompareButton from "./CompareButton";
import PlayerCompareDialog from "./PlayerCompareDialog";

vi.mock("../../services/analysisService", () => ({ comparePlayers: vi.fn() }));
vi.mock("../../services/exportService", () => ({ saveExport: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({
    t: (key: string, options?: Record<string, string | number>) =>
      options && Object.keys(options).length > 0
        ? `${key}|${Object.entries(options)
            .map(([k, v]) => `${k}=${v}`)
            .join(",")}`
        : key,
    i18n: { language: "en" },
  }),
}));

const game = {
  manager: { team_id: "mine" },
  clock: { current_date: "2026-09-20" },
  teams: [{ id: "mine", name: "Bayern" }],
  competitions: [],
  players: [
    { id: "own", full_name: "Aleksandar Pavlović", match_name: "Pavlović", team_id: "mine" },
    { id: "other", full_name: "Jobe Bellingham", match_name: "Bellingham", team_id: null },
  ],
} as unknown as GameStateData;

const player = (over: Partial<ComparedPlayer>): ComparedPlayer => ({
  playerId: "own",
  name: "Pavlović",
  retired: false,
  age: 22,
  position: "CentralMidfielder",
  alternatePositions: [],
  teamId: "mine",
  familiarity: "own",
  rating: { kind: "exact", ovr: 82 },
  report: null,
  attributes: { values: { passing: 85 }, source: "own", scoutedOn: null, outOfDate: false },
  assessedCeiling: null,
  marketValue: 1,
  weeklyWage: 1,
  contractEnd: null,
  injured: false,
  season: null,
  readings: [],
  ...over,
});

const stranger = player({
  playerId: "other",
  name: "Bellingham",
  position: "Striker",
  teamId: null,
  familiarity: "unknown",
  rating: { kind: "standing", standing: "good" },
  attributes: null,
});

const answer = (ids: string[]) => ids.map((id) => (id === "own" ? player({}) : stranger));

async function openAndAdd() {
  render(<CompareButton gameState={game} playerId="own" />);
  fireEvent.click(screen.getByRole("button", { name: "analysis.compare.open" }));
  const dialog = await screen.findByRole("dialog");
  // Accents typed or not, the player is found.
  fireEvent.change(within(dialog).getByRole("searchbox"), { target: { value: "belling" } });
  fireEvent.click(within(dialog).getByRole("button", { name: /Jobe Bellingham/ }));
  await within(dialog).findByRole("columnheader", { name: /Bellingham/ });
  return dialog;
}

describe("PlayerCompareDialog", () => {
  beforeEach(() => {
    vi.mocked(comparePlayers).mockReset();
    vi.mocked(comparePlayers).mockImplementation(async (ids) => answer(ids));
    vi.mocked(saveExport).mockReset();
  });

  /** Given your player and one nobody has seen, when they are compared from a profile, then the
   *  unknown figures say so, the different positions are pointed out, and no overall winner is
   *  named. */
  it("compares a known and an unknown player without inventing values", async () => {
    const dialog = await openAndAdd();
    expect(within(dialog).getByText("analysis.compare.note.positions")).toBeInTheDocument();
    expect(within(dialog).getByText("analysis.compare.note.hidden")).toBeInTheDocument();
    const passing = within(dialog).getByRole("rowheader", {
      name: "common.attributes.passing",
    }).parentElement as HTMLElement;
    expect(within(passing).getByText("85")).toBeInTheDocument();
    expect(within(passing).getByText("scouting.dossier.unknown")).toBeInTheDocument();
    expect(within(passing).queryByText(/analysis\.compare\.highest/)).not.toBeInTheDocument();
  });

  /** Given the comparison exported, then it holds the same rows and leaves unknown cells blank. */
  it("exports the table as shown", async () => {
    vi.mocked(saveExport).mockResolvedValue(true);
    const dialog = await openAndAdd();
    fireEvent.click(within(dialog).getByRole("button", { name: "export.saveCsv" }));
    await waitFor(() => expect(saveExport).toHaveBeenCalled());
    const [, csv] = vi.mocked(saveExport).mock.calls[0];
    expect(csv).toContain("common.attributes.passing,85,\r\n");
    expect(csv).toContain("scouting.dossier.colRating,82,playerRating.standing.good");
  });

  /** Given a player removed, then the backend is asked again for those left. */
  it("drops a removed player", async () => {
    const dialog = await openAndAdd();
    fireEvent.click(
      within(dialog).getByRole("button", { name: "analysis.compare.remove|player=Pavlović" }),
    );
    await waitFor(() => expect(comparePlayers).toHaveBeenLastCalledWith(["other"]));
  });

  /** Given a comparison opened with somewhere to go, when a name is pressed, then the dialog
   *  closes and that profile is asked for. */
  it("leads from a name to that player's profile", async () => {
    const onSelectPlayer = vi.fn();
    const onClose = vi.fn();
    render(
      <PlayerCompareDialog
        gameState={game}
        initialPlayerIds={["own", "other"]}
        onSelectPlayer={onSelectPlayer}
        onClose={onClose}
      />,
    );
    fireEvent.click(await screen.findByRole("button", { name: "Bellingham" }));
    expect(onClose).toHaveBeenCalled();
    expect(onSelectPlayer).toHaveBeenCalledWith("other");
  });
  /** Given recent ratings recorded for one of them, then they read oldest first, and the other's
   *  cell says unknown. */
  it("shows each player's recent form", async () => {
    vi.mocked(comparePlayers).mockResolvedValue([
      player({
        season: {
          recentRatings: [6.4, 7.1],
          percentiles: [],
          passSplit: [],
        } as unknown as ComparedPlayer["season"],
      }),
      stranger,
    ]);
    render(
      <PlayerCompareDialog
        gameState={game}
        initialPlayerIds={["own", "other"]}
        onClose={vi.fn()}
      />,
    );
    const form = (await screen.findByRole("rowheader", { name: "analysis.players.recentRatings" }))
      .parentElement as HTMLElement;
    expect(within(form).getByText("6.4 → 7.1")).toBeInTheDocument();
    expect(within(form).getByText("scouting.dossier.unknown")).toBeInTheDocument();
  });
});
