import { useEffect } from "react";
import { MemoryRouter, Route, Routes, useLocation } from "react-router-dom";

import Dashboard from "../../pages/Dashboard";
import MainMenu from "../../pages/MainMenu";
import Settings from "../../pages/Settings";
import { useGameStore } from "../../store/gameStore";
import { HARNESS_PAGES, type HarnessPage, ROUTE_PAGES } from "./harnessPage";
import MatchSimulation from "../../pages/MatchSimulation";
import TeamSelection from "../../pages/TeamSelection";
import { invoke } from "@tauri-apps/api/core";
import type { GameStateData } from "../../store/gameStore";
import { matchRoute, matchSnapshot } from "./fixture.commands.generated";
import { ReplayHarness } from "./ReplayHarness";
import { InteractionsHarness } from "./InteractionsHarness";

/** Shown when the page navigates away, which a failed load does, so a capture can't pass blank. */
function LeftTheDashboard() {
  const location = useLocation();
  return (
    <p role="alert" className="p-4 text-body text-danger">
      The page left the dashboard for {location.pathname}: a command it needs is probably
      unanswered.
    </p>
  );
}

/**
 * Mounts the real dashboard on the fixture career. The career is marked active the way loading a
 * save marks it, and every backend call goes to the mocked IPC installed before this rendered.
 */
export function PageHarness({ page, managerName }: { page: HarnessPage; managerName: string }) {
  const hasActiveGame = useGameStore((state) => state.hasActiveGame);
  useEffect(() => {
    useGameStore.getState().setGameActive(true, managerName);
  }, [managerName]);

  if (page === "teamSelection") {
    return <TeamSelectionHarness />;
  }
  if (page === "matchPrep") {
    // The match screen as the dashboard opens it: the career in the store, the engine's own snapshot
    // of the club's next fixture in the route state (fixture.commands.generated.ts).
    return <MatchPrepHarness />;
  }
  if (page in ROUTE_PAGES) {
    // A route of its own: the page under test, with the dashboard as the only other place it can go.
    return (
      <MemoryRouter initialEntries={[ROUTE_PAGES[page as keyof typeof ROUTE_PAGES]]}>
        <Routes>
          <Route path="/settings" element={<Settings />} />
          <Route path="/" element={<MainMenu />} />
          <Route path="/live-match" element={<ReplayHarness />} />
          <Route path="/interactions" element={<InteractionsHarness />} />
          <Route path="*" element={<LeftTheDashboard />} />
        </Routes>
      </MemoryRouter>
    );
  }
  if (!hasActiveGame) return null;
  return (
    <MemoryRouter initialEntries={["/dashboard"]}>
      <Routes>
        <Route
          path="/dashboard"
          element={<Dashboard initialTab={HARNESS_PAGES[page as keyof typeof HARNESS_PAGES]} />}
        />
        <Route path="*" element={<LeftTheDashboard />} />
      </Routes>
    </MemoryRouter>
  );
}

/** The match screen on the fixture career, in the preparation stage before kick-off. */
function MatchPrepHarness() {
  const setGameState = useGameStore((state) => state.setGameState);
  const gameState = useGameStore((state) => state.gameState);
  useEffect(() => {
    // The career is read the way the app reads it, through the mocked command.
    void invoke<GameStateData>("get_active_game").then(setGameState);
  }, [setGameState]);
  if (!gameState) return null;
  return (
    <MemoryRouter
      initialEntries={[
        {
          pathname: "/match",
          state: { ...matchRoute, mode: "live", snapshot: matchSnapshot },
        },
      ]}
    >
      <Routes>
        <Route path="/match" element={<MatchSimulation />} />
        <Route path="*" element={<LeftTheDashboard />} />
      </Routes>
    </MemoryRouter>
  );
}

/** Career creation: the world as the new-game screen holds it while the player picks a club, none chosen yet. */
function TeamSelectionHarness() {
  const setGameState = useGameStore((state) => state.setGameState);
  const gameState = useGameStore((state) => state.gameState);
  useEffect(() => {
    void invoke<GameStateData>("get_active_game").then((game) =>
      setGameState({ ...game, manager: { ...game.manager, team_id: null } }),
    );
  }, [setGameState]);
  if (!gameState) return null;
  return (
    <MemoryRouter initialEntries={["/team-selection"]}>
      <Routes>
        <Route path="/team-selection" element={<TeamSelection />} />
        <Route path="*" element={<LeftTheDashboard />} />
      </Routes>
    </MemoryRouter>
  );
}
