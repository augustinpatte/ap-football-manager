import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import M12ReplayViewer from "../../components/match/M12ReplayViewer";
import type { GameStateData } from "../../store/types";

/** The names `MatchSimulation` gives a stored replay: every player the game knows (its mapping, repeated). */
function playerNamesOf(game: GameStateData): Record<string, string> {
  return Object.fromEntries(
    game.players.map((player) => [player.id, player.match_name || player.full_name]),
  );
}

/**
 * The live 2D match screen, played on a REAL M12 replay document: `?replaySrc=<url>` names a
 * replay the engine produced for this fixture career (the ignored test
 * `export_a_real_match_of_the_harness_career` writes it, outside the repository because it is
 * large), and the viewer is the one the match flow mounts, given the career's own club and player
 * names exactly as `MatchSimulation` gives them. Nothing about the match is authored here.
 */
export function ReplayHarness() {
  const [replayJson, setReplayJson] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  // The career is read the way the app reads it, so the viewer is given the teams and players of
  // the career the replay belongs to (the fixture's, or the one `answersSrc` names).
  const [gameState, setGameState] = useState<GameStateData | null>(null);

  useEffect(() => {
    void invoke<GameStateData>("get_active_game").then((game) => {
      // For the browser audit: the names the career gives its players, to confirm the viewer shows them.
      (
        window as unknown as { __harnessPlayerNames?: Record<string, string> }
      ).__harnessPlayerNames = playerNamesOf(game);
      setGameState(game);
    });
    const source = new URLSearchParams(window.location.search).get("replaySrc");
    if (!source) {
      setProblem("The page needs ?replaySrc=<url of a real M12 replay>.");
      return;
    }
    let cancelled = false;
    fetch(source)
      .then((response) => (response.ok ? response.text() : Promise.reject(response.status)))
      .then((text) => {
        if (!cancelled) setReplayJson(text);
      })
      .catch((error: unknown) => {
        if (!cancelled) setProblem(`The replay could not be fetched: ${String(error)}`);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  if (problem) {
    return (
      <p role="alert" className="p-4 text-body text-danger">
        {problem}
      </p>
    );
  }
  if (!replayJson || !gameState) return null;
  return (
    <M12ReplayViewer
      replayJson={replayJson}
      onFinish={() => {}}
      onBack={() => {}}
      playerNames={playerNamesOf(gameState)}
      teams={gameState.teams}
    />
  );
}
