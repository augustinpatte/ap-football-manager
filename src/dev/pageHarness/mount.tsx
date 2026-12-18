import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import React from "react";
import ReactDOM from "react-dom/client";

import { ThemeProvider } from "../../context/ThemeContext";
import { changeAppLanguage, type SupportedLanguageCode } from "../../i18n";
import { STYLE_GUIDE_THEME_KEY, type StyleGuideOptions } from "../styleGuide/styleGuideOptions";
import { fixtureHandlers, menuHandlers } from "./fixtureAnswers";
import { gameState } from "./fixture.generated";
import { type CommandHandlers, createHarnessIpc, UNANSWERED } from "./harnessIpc";
import { elementsPastEdge } from "./layoutProbe";
import type { HarnessPage } from "./harnessPage";
import { handlersForState, type HarnessState } from "./harnessState";
import { PageHarness } from "./PageHarness";

declare global {
  interface Window {
    /** What a screenshot or layout script reads once the page has settled. */
    __pageHarness?: { unanswered: string[]; pastEdge: () => string[] };
  }
}

/**
 * `?postMatchSrc=<url>` names the answer the engine gave to `simulate_spatial_match` for the
 * fixture career's next match (the ignored test `export_a_real_post_match_answer_of_the_harness_career`
 * writes it, outside the repository because it carries the whole career). With it, "Quick
 * simulation" on the match screen reaches the post-match page on a real engine result. Without it
 * the command stays unanswered, as before.
 */
function matchAnswerHandlers(search: string): CommandHandlers {
  const source = new URLSearchParams(search).get("postMatchSrc");
  if (!source) return {};
  const answer = () =>
    fetch(source).then((response) =>
      response.ok ? response.json() : Promise.reject(new Error(String(response.status))),
    );
  // The same export carries what the analysis buttons around that match ask.
  const analysis = (command: string) => () =>
    answer().then((exported) => exported.harnessAnalysis?.[command] ?? null);
  return {
    simulate_spatial_match: answer,
    get_opponent_report: analysis("get_opponent_report"),
    get_match_analysis: analysis("get_match_analysis"),
  };
}

interface SavedCareerAnswers {
  gameState: typeof gameState;
  answers: Record<string, unknown>;
}

/**
 * `?answersSrc=<url>` names what the analysis commands answered for a saved career (the ignored
 * test `export_the_analysis_answers_of_a_saved_career`), with that career. A command asked in a
 * second way has its answer under `<command>:<variant>`.
 */
async function savedCareer(search: string): Promise<SavedCareerAnswers | null> {
  const source = new URLSearchParams(search).get("answersSrc");
  if (!source) return null;
  const response = await fetch(source);
  if (!response.ok) throw new Error(`answersSrc: ${response.status}`);
  return (await response.json()) as SavedCareerAnswers;
}

function savedCareerHandlers(saved: SavedCareerAnswers | null): CommandHandlers {
  if (!saved) return {};
  const answer = (key: string) => saved.answers[key] ?? null;
  return {
    get_active_game: () => saved.gameState,
    get_team_analysis: (args) => {
      const query = args.query as { benchmark?: string };
      return answer(
        query.benchmark === "worldwide" ? "get_team_analysis:worldwide" : "get_team_analysis",
      );
    },
    get_dressing_room: () => answer("get_dressing_room"),
    get_finance_snapshot: (args) =>
      saved.answers[`get_finance_snapshot:${args.teamId ?? saved.gameState.manager.team_id}`] ??
      UNANSWERED,
    get_club_league_standing: (args) =>
      saved.answers[`get_club_league_standing:${args.teamId}`] ?? UNANSWERED,
    get_club_playability: (args) =>
      saved.answers[`get_club_playability:${args.teamId}`] ?? UNANSWERED,
    get_player_stats_overview: (args) => answer(`get_player_stats_overview:${args.playerId}`),
    get_interaction_offer: (args) => answer(`get_interaction_offer:${args.kind}`),
    commit_interaction: (args) => ({
      outcome: answer(`commit_interaction:${args.kind}`),
      changed: true,
      game: saved.gameState,
    }),
    get_player_statistics: (args) => {
      const query = args.query as { limit: number };
      return answer(query.limit === 3 ? "get_player_statistics:top" : "get_player_statistics");
    },
    get_opponent_report: () => answer("get_opponent_report"),
    get_match_analysis: () => answer("get_match_analysis"),
    compare_players: () => answer("compare_players"),
  };
}

/** Mounts `page` on the fixture career with the backend mocked: invoke, events and the window. */
export async function mountPageHarness(
  root: HTMLElement,
  page: HarnessPage,
  options: StyleGuideOptions,
  language: SupportedLanguageCode,
  state: HarnessState = "populated",
): Promise<void> {
  await changeAppLanguage(language);
  const baseHandlers =
    page === "mainMenu" ? menuHandlers(options, language) : fixtureHandlers(options, language);
  const saved = await savedCareer(window.location.search);
  const ipc = createHarnessIpc(
    handlersForState(
      {
        ...baseHandlers,
        ...matchAnswerHandlers(window.location.search),
        ...savedCareerHandlers(saved),
      },
      state,
    ),
  );
  mockWindows("main");
  mockIPC(ipc.handle, { shouldMockEvents: true });
  window.__pageHarness = { unanswered: ipc.unanswered, pastEdge: () => elementsPastEdge(root) };

  const manager = (saved?.gameState ?? gameState).manager;
  ReactDOM.createRoot(root).render(
    <React.StrictMode>
      <ThemeProvider storageKey={STYLE_GUIDE_THEME_KEY}>
        <PageHarness page={page} managerName={`${manager.first_name} ${manager.last_name}`} />
      </ThemeProvider>
    </React.StrictMode>,
  );
}
