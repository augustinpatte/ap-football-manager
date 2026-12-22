import type { ReactNode } from "react";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

import { showError } from "../lib/errorDialog";
import { type GameStateData, useGameStore } from "../store/gameStore";
import MatchSimulation from "./MatchSimulation";

/*
 * The store is the real one: closing the career renders the page once more, without a career, before
 * the router takes it away. A stand-in store that never re-renders cannot show what that render does.
 */
const navigateMock = vi.fn();
const route = { fixtureIndex: 3, competitionId: "league", fixtureId: "fixture" };

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("../lib/errorDialog", () => ({ showError: vi.fn() }));
vi.mock("react-router-dom", () => ({
  useNavigate: () => navigateMock,
  useLocation: () => ({ state: route }),
}));
vi.mock("react-i18next", () => ({
  initReactI18next: { type: "3rdParty", init: vi.fn() },
  useTranslation: () => ({ t: (key: string) => key, i18n: { language: "en" } }),
}));
vi.mock("../components/match/PreMatchSetup", () => ({
  default: ({ viewModeSlot }: { viewModeSlot?: ReactNode }) => <div>{viewModeSlot}</div>,
}));
vi.mock("../components/match/InteractiveMatchScreen", () => ({
  default: ({ onExited }: { onExited: () => void }) => (
    <button type="button" onClick={onExited}>
      saved and left
    </button>
  ),
}));

const mockedInvoke = vi.mocked(invoke);
let careerOpen: boolean;

function snapshot() {
  const team = (id: string) => ({
    id,
    name: id,
    players: [{ id: `${id}-1`, name: id, position: "Goalkeeper", condition: 100 }],
  });
  return {
    phase: "PreKickOff",
    current_minute: 0,
    home_score: 0,
    away_score: 0,
    events: [],
    home_team: team("home"),
    away_team: team("away"),
    home_bench: [],
    away_bench: [],
    substitutions: [],
  };
}

describe("MatchSimulation, saving and leaving a managed match", () => {
  beforeEach(() => {
    vi.mocked(showError).mockReset();
    navigateMock.mockReset();
    careerOpen = true;
    // As the backend answers: with the career closed there is no match and none can be started.
    mockedInvoke.mockReset().mockImplementation(async (command) => {
      if (!careerOpen) throw "be.error.noActiveGameSession";
      return command === "get_match_snapshot" ? snapshot() : null;
    });
    useGameStore.getState().setGameState({
      clock: { current_date: "2026-08-01", start_date: "2026-08-01" },
      manager: { id: "m", team_id: "home" },
      teams: [],
      players: [],
      staff: [],
      messages: [],
      news: [],
      competitions: [],
      league: null,
    } as unknown as GameStateData);
  });

  /**
   * Given a managed match the backend has just saved, closing the career
   * When the screen leaves for the main menu
   * Then it goes there and nothing tries to reopen the match: no request, no error message over the
   *      menu.
   */
  it("goes to the menu without trying to restore the match it has just closed", async () => {
    render(<MatchSimulation />);
    fireEvent.click(await screen.findByRole("button", { name: "match.interactive.manage" }));
    const leave = await screen.findByRole("button", { name: "saved and left" });
    mockedInvoke.mockClear();
    careerOpen = false;

    await act(async () => {
      fireEvent.click(leave);
    });

    expect(useGameStore.getState().gameState).toBeNull();
    expect(mockedInvoke).not.toHaveBeenCalled();
    expect(showError).not.toHaveBeenCalled();
    expect(navigateMock.mock.calls).toEqual([["/"]]);
  });
});
