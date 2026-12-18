import { create } from "zustand";
import type { GameStateData, MessageData } from "./types";
import type { SessionState, UserCompetitionSummary, StandingRow } from "../services/sessionService";
import { saveGame } from "../services/sessionService";
import { isFromClosedCareer, isStaleSnapshot } from "./gameSnapshotOrder";
import { isMessageVisible, isNewsArticleVisible } from "../utils/newsVisibility";

type FootballIdentityCarrier = {
  nationality: string;
  football_nation?: string | null;
};

function normalizeNationality<T extends FootballIdentityCarrier>(entity: T): T {
  const footballNation = entity.football_nation?.trim();
  if (!footballNation || footballNation === entity.nationality) {
    return entity;
  }

  return {
    ...entity,
    nationality: footballNation,
  };
}

function normalizeNationalityList<T extends FootballIdentityCarrier>(entities: T[]): T[] {
  let changed = false;
  const normalized = entities.map((entity) => {
    const next = normalizeNationality(entity);
    changed ||= next !== entity;
    return next;
  });

  return changed ? normalized : entities;
}

function normalizeGameStateNationalities(state: GameStateData): GameStateData {
  const manager = normalizeNationality(state.manager);
  const managers = state.managers ? normalizeNationalityList(state.managers) : state.managers;
  const players = normalizeNationalityList(state.players);
  const staff = normalizeNationalityList(state.staff);

  if (
    manager === state.manager &&
    managers === state.managers &&
    players === state.players &&
    staff === state.staff
  ) {
    return state;
  }

  return {
    ...state,
    manager,
    managers,
    players,
    staff,
  };
}

function deriveSessionState(state: GameStateData): SessionState {
  const teamId = state.manager.team_id;
  const team = teamId ? (state.teams.find((t) => t.id === teamId) ?? null) : null;

  // The backend's rule (`Game::user_competition`): the domestic league the club plays in, and only
  // when it plays in none, the first competition it takes part in. Taking the first listed one
  // showed a cup's empty table for a career that had not been through a save yet, because a new
  // world lists its cups before its leagues and a reloaded one lists the leagues first.
  const taking = (state.competitions ?? []).filter(
    (c) => teamId && (c.participant_ids ?? []).includes(teamId),
  );
  const userComp = taking.find((c) => c.kind === "League") ?? taking[0];

  let user_competition: UserCompetitionSummary | null = null;
  if (userComp && teamId) {
    const teamNameMap = new Map(state.teams.map((t) => [t.id, t.name]));
    const standings: StandingRow[] = (userComp.standings ?? []).map((s) => ({
      ...s,
      team_name: teamNameMap.get(s.team_id) ?? "",
    }));
    const allFixtures = userComp.fixtures ?? [];
    const upcoming = allFixtures
      .filter(
        (f) => f.status === "Scheduled" && (f.home_team_id === teamId || f.away_team_id === teamId),
      )
      .sort((a, b) => a.date.localeCompare(b.date))
      .slice(0, 3);
    const recent = allFixtures
      .filter(
        (f) => f.status === "Completed" && (f.home_team_id === teamId || f.away_team_id === teamId),
      )
      .sort((a, b) => b.date.localeCompare(a.date))
      .slice(0, 2);

    user_competition = {
      competition_id: userComp.id,
      competition_name: userComp.name,
      name_key: userComp.name_key ?? null,
      standings,
      upcoming_fixtures: upcoming,
      recent_fixtures: recent,
    };
  }

  return {
    clock: state.clock,
    manager: state.manager,
    team,
    season_context: state.season_context,
    board_objectives: state.board_objectives ?? [],
    scouting_assignments: state.scouting_assignments ?? [],
    youth_scouting_assignments: state.youth_scouting_assignments ?? [],
    active_competition_ids: state.active_competition_ids ?? [],
    unread_news_count: (state.news ?? []).filter(
      (a) => !a.read && isNewsArticleVisible(a.date, state.clock?.current_date),
    ).length,
    unread_messages_count: (state.messages ?? []).filter(
      (m) => !m.read && isMessageVisible(m.date, state.clock?.current_date),
    ).length,
    user_competition,
  };
}

// Re-export all types so existing imports from gameStore keep working
export type {
  TeamSeasonRecord,
  TeamMatchRolesData,
  TeamData,
  PlayerSeasonStats,
  BackgroundSpellData,
  CareerBackgroundData,
  CareerEntry,
  PlayerMovementEntry,
  PlayerMovementKind,
  ReleaseReason,
  PlayerData,
  TransferOfferData,
  FreeAgentTalkData,
  FreeAgentTalkReason,
  LoanOfferData,
  ActiveLoanData,
  EarlierCareerData,
  StaffData,
  MessageAction,
  MessageActionOption,
  PlayerSelectionOptions,
  ScoutReportData,
  MessageData,
  ManagerData,
  CompletedTransferData,
  TransferRumourData,
  FixtureData,
  StandingData,
  LeagueData,
  NationalTeamData,
  WorldRegionData,
  SeasonContextData,
  SeasonAwardEntryData,
  SeasonManagerAwardEntryData,
  SeasonAwardsData,
  NewsArticle,
  BoardObjective,
  ScoutedPlayerView,
  ScoutingAssignment,
  YouthScoutingAssignment,
  GameStateData,
} from "./types";

interface GameStore {
  hasActiveGame: boolean;
  /**
   * Counts the careers this window has opened (a game started or a save loaded) and closed. Calls
   * that act on "the active game" carry no career with them, so anything slow that was asked in
   * one career compares this before it shows its answer in the next.
   */
  careerEpoch: number;
  /**
   * The token of the newest career this window was cleared of (`career_token` of the game it held),
   * or null. A late answer for that career must not bring it back; see `isFromClosedCareer`.
   */
  closedCareerToken: number | null;
  managerName: string | null;
  gameState: GameStateData | null;
  sessionState: SessionState | null;
  isDirty: boolean;
  /**
   * Counts inbox patches, which carry no revision. A save cannot tell whether one landed after its
   * snapshot, so it treats any made while it ran as not saved.
   */
  messageEditSeq: number;
  showFiredModal: boolean;
  setGameActive: (active: boolean, managerName?: string) => void;
  setGameState: (state: GameStateData) => void;
  /**
   * `askedInCareer` is the `career_token` of the game on screen when the inbox call was made; an
   * answer asked in another career is dropped.
   */
  setMessages: (messages: MessageData[], askedInCareer?: number) => void;
  setSessionState: (state: SessionState) => void;
  /**
   * Saves the career, then says whether everything on screen is now in the file: true only when
   * the file holds the career and revision shown and no inbox edit was made meanwhile. A later
   * change keeps the screen dirty (false); a refused save rejects and changes nothing.
   */
  saveCareer: () => Promise<boolean>;
  setShowFiredModal: (show: boolean) => void;
  clearGame: () => void;
}

export const useGameStore = create<GameStore>((set, get) => ({
  hasActiveGame: false,
  careerEpoch: 0,
  closedCareerToken: null,
  managerName: null,
  gameState: null,
  sessionState: null,
  isDirty: false,
  messageEditSeq: 0,
  showFiredModal: false,
  setGameActive: (active, managerName) =>
    set((state) => ({
      hasActiveGame: active,
      managerName: managerName || null,
      careerEpoch: active ? state.careerEpoch + 1 : state.careerEpoch,
    })),
  setGameState: (state) => {
    // The one gate every answer carrying a whole game passes: an older picture never replaces a
    // newer one, however late it arrives (transactions, refreshes, MCP-driven updates).
    if (isStaleSnapshot(get().gameState, state)) return;
    if (!get().gameState && isFromClosedCareer(get().closedCareerToken, state)) return;
    const normalized = normalizeGameStateNationalities(state);
    set({ gameState: normalized, sessionState: deriveSessionState(normalized), isDirty: true });
  },
  // Lightweight patch for inbox-only mutations that return just the message
  // slice (not the whole game). Patching messages here re-derives sessionState
  // so the sidebar unread badge updates immediately, without round-tripping the
  // entire world on every read/delete.
  setMessages: (messages, askedInCareer) => {
    const { gameState } = get();
    if (!gameState) return;
    // A whole game is ordered by its stamp; a message list has none, so the call carries the career
    // it was asked in. An answer for another career must not put that career's mail in this one.
    if (
      askedInCareer !== undefined &&
      gameState.career_token !== undefined &&
      gameState.career_token !== askedInCareer
    ) {
      return;
    }
    const next = { ...gameState, messages };
    set((state) => ({
      gameState: next,
      sessionState: deriveSessionState(next),
      isDirty: true,
      messageEditSeq: state.messageEditSeq + 1,
    }));
  },
  setSessionState: (state) => set({ sessionState: state }),
  saveCareer: async () => {
    const editsAtStart = get().messageEditSeq;
    const saved = await saveGame();
    const { gameState, messageEditSeq } = get();
    // The career was left while the file was written: nothing on screen is left to be unsaved.
    if (!gameState) return true;
    const sameCareer =
      gameState.career_token === undefined || gameState.career_token === saved.career_token;
    const shownIsSaved =
      gameState.state_revision === undefined || gameState.state_revision <= saved.state_revision;
    if (!sameCareer || !shownIsSaved || messageEditSeq !== editsAtStart) return false;
    set({ isDirty: false });
    return true;
  },
  setShowFiredModal: (show) => set({ showFiredModal: show }),
  clearGame: () =>
    set((state) => ({
      careerEpoch: state.careerEpoch + 1,
      closedCareerToken: state.gameState?.career_token ?? state.closedCareerToken,
      hasActiveGame: false,
      managerName: null,
      gameState: null,
      sessionState: null,
      isDirty: false,
      showFiredModal: false,
    })),
}));
