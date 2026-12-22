import type { SupportedLanguageCode } from "../../i18n";
import type {
  ExternalNegotiationRequest,
  RegistrySearchRequest,
} from "../../services/registryService";
import type { SettingsResponse } from "../../store/settingsStore";
import type { StyleGuideOptions } from "../styleGuide/styleGuideOptions";
import * as fixture from "./fixture.generated";
import * as commandFixture from "./fixture.commands.generated";
import type { ClubPlayability } from "../../services/jobService";
import type { ReplayAvailability } from "../../services/matchReplayService";
import type { SigningPlace } from "../../services/squadManagementService";
import {
  marketFinalize,
  marketNegotiation,
  marketPlayerDetail,
  marketSearchPage,
} from "./globalMarketFixture";
import { type CommandHandlers, UNANSWERED } from "./harnessIpc";

/** The recorded answers, indexed by any club id (the literal's own type only knows these ids). */
const playabilityByClub: Record<string, ClubPlayability> = commandFixture.clubPlayability;

/** The fixture holds one club, the user's: anything asked about another club is declined. */
const USER_CLUB = fixture.gameState.manager.team_id;

function forUserClub(teamId: unknown, answer: () => unknown): unknown {
  return teamId === USER_CLUB ? answer() : UNANSWERED;
}

/** The settings the page sees, matching what the URL put on the document. */
export function harnessSettings(
  options: StyleGuideOptions,
  language: SupportedLanguageCode,
): SettingsResponse {
  const currency = { code: "EUR", symbol: "€", exchange_rate: 1 } as const;
  return {
    settings: {
      theme: options.theme,
      ui_scale: options.scale,
      high_contrast: options.highContrast,
      language,
    },
    currency,
    supported_currencies: [currency],
  };
}

/**
 * What the main menu reads when no career is open: the saves a player would load from. Typed by
 * hand (the save list is built by the Tauri command crate, which the generator cannot call), with
 * club and manager names as long as real ones, so the load list is judged at a realistic width.
 */
const SAVES = [
  {
    id: "harness-save-1",
    name: "Wolverhampton Wanderers — 2027/28",
    manager_name: "Alexandros Konstantinidis-Papadopoulos",
    team_name: "Wolverhampton Wanderers Football Club",
    db_filename: "harness-save-1.db",
    checksum: "0".repeat(64),
    created_at: "2026-11-02T09:15:00Z",
    last_played_at: "2026-12-01T21:40:00Z",
  },
  {
    id: "harness-save-2",
    name: "Glasgow FC",
    manager_name: "Alex Morgan",
    team_name: "Glasgow FC",
    db_filename: "harness-save-2.db",
    checksum: "1".repeat(64),
    created_at: "2026-10-12T18:00:00Z",
    last_played_at: "2026-10-30T20:05:00Z",
  },
];

/** The menu with no career open: the shell's own answers are replaced, the rest are the menu's. */
export function menuHandlers(
  options: StyleGuideOptions,
  language: SupportedLanguageCode,
): CommandHandlers {
  return {
    get_settings: () => harnessSettings(options, language),
    get_active_game: () => null,
    get_active_save_id: () => null,
    get_career_stage: () => null,
    get_saves: () => SAVES,
    get_manager_profiles: () => [],
    list_installed_packages: () => [],
    get_resumable_match: () => null,
  };
}

/**
 * The answers to every command the dashboard shell, Home and Squad ask for on mount, from the
 * generated career. A page that needs another one shows it in the harness's unanswered list.
 */
export function fixtureHandlers(
  options: StyleGuideOptions,
  language: SupportedLanguageCode,
): CommandHandlers {
  return {
    get_settings: () => harnessSettings(options, language),
    get_active_game: () => fixture.gameState,
    get_active_save_id: () => "page-harness",
    get_career_stage: () => fixture.careerStage,
    // No team id means the manager's club, as in the Rust command.
    get_finance_snapshot: ({ teamId }) =>
      forUserClub(teamId ?? USER_CLUB, () => ({
        snapshot: fixture.financeSnapshot,
        previews: fixture.financePreviews,
      })),
    get_club_league_standing: ({ teamId }) => forUserClub(teamId, () => fixture.clubLeagueStanding),
    get_squad: ({ teamId }) => forUserClub(teamId, () => fixture.squad),
    // The dashboard's staff warnings read fitness; every fixture player is fit, and the rating
    // tiers are the backend's fixed rule (A from 80, B from 60, S from 90).
    get_squad_fitness: () => ({
      players: fixture.squad.length,
      average_condition: 88,
      exhausted_count: 0,
      critical_count: 0,
      statuses: Object.fromEntries(fixture.squad.map((player) => [player.id, "Fit"])),
    }),
    get_rating_tiers: () =>
      Array.from({ length: 100 }, (_, rating) =>
        rating >= 90 ? "S" : rating >= 80 ? "A" : rating >= 60 ? "B" : "Rest",
      ),
    get_available_jobs: () => fixture.availableJobs,
    // The management screens: each answer is the Rust projection of the same command, generated
    // from the same career (`npm run fixture:pages`).
    get_messages_page: () => fixture.messages,
    get_news_feed: () => fixture.newsFeed,
    get_competitions_view: () => fixture.competitionsView,
    get_schedule: ({ query }) =>
      (query as { competition_id?: string } | undefined)?.competition_id ===
      fixture.leagueSchedule?.competition_id
        ? fixture.leagueSchedule
        : UNANSWERED,
    get_user_schedule: () => fixture.userSchedule,
    get_staff: ({ teamId }) => forUserClub(teamId, () => fixture.staffSlice),
    // Answered by the Tauri command crate's own projections (fixture.commands.generated.ts).
    get_staff_overview: () => commandFixture.staffOverview,
    search_staff_candidates: () => commandFixture.staffCandidates,
    get_assistant_recommendations: () => commandFixture.assistantRecommendations,
    get_player_stats_overview: ({ playerId }) => {
      const overviews: Record<string, unknown> = commandFixture.playerStatsOverviews;
      return typeof playerId === "string" && playerId in overviews
        ? overviews[playerId]
        : UNANSWERED;
    },
    get_match_snapshot: () => commandFixture.matchSnapshot,
    get_players_page: () => fixture.playersPage,
    // A player profile: ratings and history by player id, for the club's own squad.
    get_player_ratings: ({ playerIds }) => {
      const ratings: Record<string, unknown> = fixture.playerRatings;
      return Object.fromEntries(
        (Array.isArray(playerIds) ? playerIds : [])
          .filter((id): id is string => typeof id === "string" && id in ratings)
          .map((id) => [id, ratings[id]]),
      );
    },
    get_player_history: ({ playerId }) => {
      const histories: Record<string, unknown> = fixture.playerHistories;
      return typeof playerId === "string" && playerId in histories
        ? histories[playerId]
        : UNANSWERED;
    },
    // A followed club's player: a few seasons of the story the game observed, no real match.
    get_player_timeline: ({ playerId }) =>
      typeof playerId === "string"
        ? {
            playerId,
            trackingSince: "2026-07-01",
            followed: true,
            retired: false,
            entries: [
              {
                key: "k1",
                source: "milestone",
                kind: "firstAppearance",
                date: "2026-08-15",
                season: 2026,
                precision: "day",
                clubId: USER_CLUB,
                competitionId: "",
                fixtureId: "",
                value: 1,
                detail: "",
              },
              {
                key: "k2",
                source: "milestone",
                kind: "firstGoal",
                date: "2026-08-15",
                season: 2026,
                precision: "day",
                clubId: USER_CLUB,
                competitionId: "",
                fixtureId: "",
                value: 1,
                detail: "",
              },
              {
                key: "k3",
                source: "milestone",
                kind: "majorInjury",
                date: "2026-10-02",
                season: 2026,
                precision: "observed",
                clubId: USER_CLUB,
                competitionId: "",
                fixtureId: "",
                value: 42,
                detail: "common.injuries.kneeLigamentTear",
              },
            ],
          }
        : UNANSWERED,
    // The club's readings of one of its own players: nine months of a rising youngster.
    get_player_development: ({ playerId }) =>
      typeof playerId === "string"
        ? {
            playerId,
            trackingSince: "2026-07-01",
            ownedNow: true,
            retired: false,
            samples: Array.from({ length: 9 }, (_, month) => ({
              date: `2026-${String(((month + 6) % 12) + 1).padStart(2, "0")}-01`.replace(
                /^2026-0([1-3])/,
                "2027-0$1",
              ),
              kind: month === 0 ? "baseline" : "monthly",
              clubId: "",
              onLoan: false,
              youth: true,
              ovr: 55 + month,
              technical: 56 + month,
              mental: 50 + Math.floor(month / 2),
              physical: 58 + month,
              attributes: Array.from(
                { length: 19 },
                (_, index) => 45 + index + Math.floor(month / 2),
              ),
              seasonMinutes: month * 120,
              seasonAppearances: month * 2,
              seasonInjuredDays: 0,
              marketValue: 800_000 + month * 150_000,
              assessedCeiling: [70, 82],
            })),
          }
        : UNANSWERED,
    // The manager's words: one offer per occasion, in the states a screen must show (a topic to
    // choose, one topic, a refusal with its reason, an occasion already held).
    get_interaction_offer: ({ kind }) => interactionOffer(String(kind)),
    commit_interaction: ({ kind, skip }) => {
      if (kind === "halfTimeTalk") throw new Error("be.error.interaction.notHalfTime");
      return {
        outcome: heldOutcome(String(kind), skip === true),
        changed: true,
        game: fixture.gameState,
      };
    },
    get_season_review_seasons: () => [
      harnessListing(2027, true),
      harnessListing(2026, false),
      harnessFormerClubListing(2025),
    ],
    get_season_review: ({ season, clubId }) =>
      season === 2027 && (clubId === null || clubId === fixture.gameState.teams[0]?.id)
        ? harnessSeasonReview(2027)
        : null,
    get_training_outlook: () => fixture.trainingOutlook,
    get_training_focus_attributes: () => fixture.trainingFocusAttributes,
    get_scouting_dossier: () => fixture.scoutingDossier,
    get_academy_review: () => fixture.academyReview,
    get_club_playability: (args) => playabilityByClub[String(args.teamId)] ?? UNANSWERED,
    get_senior_places: () => commandFixture.seniorPlaces,
    // A full list by promise: the state the signing notice exists to explain.
    get_signing_place: (): SigningPlace => ({
      limit: 30,
      registered: 19,
      held: 11,
      loan_returns: 9,
      pending_transfers: 1,
      pending_loans: 1,
      usable: 0,
      own_place_held: false,
      already_at_club: false,
      places_to_free: 1,
      registers_on: "2032-01-01",
      place_known_on: null,
    }),
    // The fixture career has played nothing yet, so nothing is recorded.
    list_match_replays: (): ReplayAvailability => ({ limit: 40, replays: [] }),
    get_recruitment_status: () => commandFixture.recruitmentStatus,
    get_transfer_deadline_summary: () => fixture.transferDeadlineSummary,
    list_custom_tactics: () => fixture.customTactics,
    // The club has not changed what its play style gives it, as in a new career.
    get_tactics_blueprint_status: () => ({ modified: false }),
    // A new career holds no tactics saved by an older version of the game.
    legacy_tactics_import_pending: () => false,
    auto_select_set_pieces: () => fixture.setPieces,
    // Only the players asked about; Rust leaves out an id no player has.
    get_contract_warning_stages: ({ playerIds }) => {
      const asked = new Set(Array.isArray(playerIds) ? playerIds : []);
      return Object.fromEntries(
        Object.entries(fixture.contractWarningStages).filter(([id]) => asked.has(id)),
      );
    },
    // The global market is an external registry: it answers about its own players, never the
    // career's squads, and declines an id it does not hold the way the Rust command returns none.
    search_external_players: ({ request }) => marketSearchPage(request as RegistrySearchRequest),
    get_external_player: ({ playerId }) => marketPlayerDetail(String(playerId)) ?? UNANSWERED,
    negotiate_external_transfer: ({ playerId, request }) =>
      marketNegotiation(String(playerId), request as ExternalNegotiationRequest) ?? UNANSWERED,
    finalize_external_transfer: ({ playerId, request }) =>
      marketFinalize(String(playerId), request as ExternalNegotiationRequest) ?? UNANSWERED,
  };
}

const NAMES = ["Marek Kovačević", "Jean-Baptiste Lefèvre-Dumont", "Oluwaseun Adeyemi-Williams"];

/** What each occasion offers in the harness: one in each of the states the dialog must show. */
function interactionOffer(kind: string): unknown {
  const base = {
    kind,
    key: `${kind}:harness`,
    held: null,
    opponentName: "Eintracht Frankfurt",
    score: [0, 1],
    audience: 18,
  };
  switch (kind) {
    case "teamMeeting":
      return {
        ...base,
        available: true,
        unavailable: null,
        topics: [
          {
            id: "poorRun",
            variant: "",
            params: { losses: "3", played: "5" },
            options: ["believe", "demand", "calm"],
            targetPlayerId: null,
          },
          {
            id: "focus",
            variant: "",
            params: {},
            options: ["encourage", "standards", "steadyHands"],
            targetPlayerId: null,
          },
        ],
      };
    case "preMatchTalk":
      return {
        ...base,
        available: true,
        unavailable: null,
        topics: [
          {
            id: "favourite",
            variant: "",
            params: { opponent: "Eintracht Frankfurt" },
            options: ["earnIt", "trust", "expectWin"],
            targetPlayerId: null,
          },
        ],
      };
    case "halfTimeTalk":
      return {
        ...base,
        available: true,
        unavailable: null,
        topics: [
          {
            id: "behind",
            variant: "",
            params: { goalsFor: "0", goalsAgainst: "1", opponent: "Eintracht Frankfurt" },
            options: ["patient", "demandMore", "blame"],
            targetPlayerId: null,
          },
        ],
      };
    case "postMatchTalk":
      return { ...base, available: false, unavailable: { key: "cooldown", days: 4 }, topics: [] };
    case "preMatchPress":
      return {
        ...base,
        available: true,
        unavailable: null,
        topics: [
          {
            id: "expectation",
            variant: "favourite",
            params: {},
            options: ["respect", "quality", "performance"],
            targetPlayerId: null,
          },
          {
            id: "opponent",
            variant: "",
            params: {},
            options: ["credit", "dismiss", "ownFocus"],
            targetPlayerId: null,
          },
          {
            id: "confidence",
            variant: "poor",
            params: {},
            options: ["positive", "cautious", "demanding"],
            targetPlayerId: null,
          },
        ],
      };
    default:
      return {
        ...base,
        available: true,
        held: heldOutcome(kind, false),
        unavailable: { key: "alreadyHeld", days: null },
        topics: [],
      };
  }
}

const MATCH_EFFECTS: Record<string, "wholeMatch" | "secondHalf"> = {
  preMatchTalk: "wholeMatch",
  halfTimeTalk: "secondHalf",
};

function heldOutcome(kind: string, skipped: boolean): unknown {
  const reactions = NAMES.map((player_name, index) => ({
    player_id: `p${index}`,
    player_name,
    band: (["positive", "neutral", "negative"] as const)[index % 3],
  }));
  return {
    key: `${kind}:harness`,
    kind,
    skipped,
    alreadyHeld: false,
    positive: 1,
    neutral: 1,
    negative: 1,
    mood: "steady",
    choices: [],
    reactions: skipped ? [] : reactions,
    matchEffect: skipped ? null : (MATCH_EFFECTS[kind] ?? null),
  };
}

function harnessListing(season: number, partialTenure: boolean): unknown {
  const club = fixture.gameState.teams[0];
  return {
    season,
    clubId: club?.id ?? "",
    clubName: club?.name ?? "Club",
    managerName: "Alexandros Konstantinidis-Papadopoulos",
    partialTenure,
    sealed: true,
  };
}

function harnessFormerClubListing(season: number): unknown {
  return {
    season,
    clubId: "former-club",
    clubName: "Borussia Mönchengladbach Fußball-Club 1900",
    managerName: "Alexandros Konstantinidis-Papadopoulos",
    partialTenure: false,
    sealed: true,
  };
}

function harnessSeasonReview(season: number): unknown {
  const club = fixture.gameState.teams[0];
  const other = fixture.gameState.teams[1]?.id ?? "";
  return {
    season,
    clubId: club?.id ?? "",
    clubName: club?.name ?? "Club",
    managerId: "m",
    managerName: "Alexandros Konstantinidis-Papadopoulos",
    managerFrom: "2027-01-10",
    partialTenure: true,
    startedOn: "2026-08-01",
    endedOn: "2027-05-24",
    league: {
      competitionId: "",
      name: "Premier Division",
      position: 2,
      teams: 8,
      points: 52,
      won: 15,
      drawn: 7,
      lost: 6,
      goalsFor: 54,
      goalsAgainst: 31,
      championId: "",
      championName: "Northern Athletic Football Club",
    },
    divisionMove: "stayed",
    leaderScope: "clubCompetitive",
    leaderMatches: 24,
    leaderFrom: "2027-01-16",
    finances: {
      income: 91_000_000,
      expenses: 83_500_000,
      netCashMovement: -2_250_000,
      closingCash: 12_340_000,
      openingCash: 14_590_000,
      playerWages: 61_000_000,
      staffWages: 4_100_000,
      transferFeesPaid: 9_750_000,
      transferFeesReceived: 9_000_000,
      lines: [
        { kind: "transfer_fee_out", amount: -9_750_000 },
        { kind: "transfer_fee_in", amount: 9_000_000 },
      ],
    },
    compacted: [],
    nextDivisionId: "",
    nextDivisionName: "Premier Division",
    competitions: [
      {
        competitionId: "cup",
        name: "National Cup",
        championId: "",
        championName: "Northern Athletic Football Club",
        won: false,
        furthestRoundId: "final",
        furthestRoundName: "Final",
        runnerUp: true,
      },
    ],
    objectives: [
      { objectiveType: "LeaguePosition", target: 3, met: true },
      { objectiveType: "Wins", target: 18, met: false },
    ],
    topScorer: { playerId: "p1", name: "Jean-Baptiste Lefèvre-Dumont", value: 21, appearances: 33 },
    assistLeader: { playerId: "p2", name: "Marek Kovačević", value: 12, appearances: 31 },
    bestRated: { playerId: "p3", name: "Oluwaseun Adeyemi-Williams", value: 7.41, appearances: 30 },
    academyBreakthrough: null,
    mostImproved: null,
    largestWin: {
      fixtureId: "f",
      competitionId: "",
      date: "2027-03-02",
      opponentId: other,
      goalsFor: 5,
      goalsAgainst: 0,
      home: true,
    },
    milestones: [
      {
        key: "k1",
        kind: "firstGoal",
        subject: "player",
        subjectId: "p1",
        subjectName: "Jean-Baptiste Lefèvre-Dumont",
        date: "2026-09-12",
        competitionId: "",
        value: 1,
        detail: "",
      },
      {
        key: "k2",
        kind: "managerFirstWin",
        subject: "manager",
        subjectId: "m",
        subjectName: "Alexandros Konstantinidis-Papadopoulos",
        date: "2027-01-16",
        competitionId: "",
        value: 1,
        detail: "",
      },
    ],
    transfers: {
      arrivals: [
        {
          playerId: "a",
          name: "Marek Kovačević",
          date: "2026-08-20",
          otherClubId: other,
          fee: 4_500_000,
          loan: false,
          conversion: false,
          retired: false,
        },
        {
          playerId: "b",
          name: "Oluwaseun Adeyemi-Williams",
          date: "2026-08-28",
          otherClubId: other,
          fee: null,
          loan: true,
          conversion: false,
          retired: false,
        },
      ],
      departures: [
        {
          playerId: "c",
          name: "Jean-Baptiste Lefèvre-Dumont",
          date: "2027-01-20",
          otherClubId: other,
          fee: 9_000_000,
          loan: false,
          conversion: false,
          retired: true,
        },
      ],
      netFeesReceived: 4_500_000,
      netLoanFeesReceived: 0,
      permanentMovesWithoutFee: 0,
    },
    squad: { arrived: 2, left: 1, promotedFromAcademy: 0 },
    previous: { season: 2026, position: 4, points: 47, goalsFor: 44, goalsAgainst: 38 },
    unavailable: ["academyBreakthrough", "mostImproved"],
    sealed: true,
  };
}
