import { render } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { describe, expect, it, vi } from "vitest";

import type { GameStateData } from "../../store/gameStore";
import ManagerTab from "./ManagerTab";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("react-i18next", () => ({
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));

describe("ManagerTab", () => {
  /**
   * Given the manager screen, which is drawn from the game snapshot already in memory
   * When it renders
   * Then it asks the backend for nothing: it has no read that could fail, so the failed-refresh
   * notice does not apply to it (the audit's "failed" case for this page is a snapshot refresh,
   * which the dashboard's own error handling owns).
   */
  it("makes no backend read of its own", () => {
    const game = {
      manager: {
        first_name: "Jane",
        last_name: "Doe",
        display_name: "Jane Doe",
        nationality: "GB",
        date_of_birth: "1980-01-01",
        team_id: null,
        reputation: 50,
        satisfaction: 50,
        fan_approval: 50,
        career_stats: {
          matches_managed: 0,
          wins: 0,
          draws: 0,
          losses: 0,
          trophies: 0,
          best_finish: null,
        },
        career_history: [],
      },
      teams: [],
    } as unknown as GameStateData;

    render(<ManagerTab gameState={game} />);

    expect(vi.mocked(invoke)).not.toHaveBeenCalled();
  });
});
