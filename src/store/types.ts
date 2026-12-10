/** Attribute keys a training focus can improve, by natural position group. */
export interface TrainingFocusAttributesData {
  focus: string;
  outfield: string[];
  goalkeeper: string[];
}

/** One training group as the backend stores it. */
export interface TrainingGroupData {
  id: string;
  name: string;
  focus: string;
  player_ids: string[];
}

export interface TeamColors {
  primary: string;
  secondary: string;
}

export type KitPattern = "Solid" | "Stripes" | "Hoops" | "HalfAndHalf" | "Diagonal";

export interface FacilitiesData {
  training: number;
  medical: number;
  scouting: number;
}

export interface SponsorshipData {
  sponsor_name: string;
  base_value: number;
  remaining_weeks: number;
  bonus_criteria: unknown[];
}

export type TransactionKind =
  | "PrizeMoney"
  | "ContractTermination"
  | "BoardSupport"
  | "CommercialCampaign";

export interface FinancialTransactionData {
  date: string;
  description: string;
  amount: number;
  kind: TransactionKind;
}

/** Where a record of the past came from; see `domain::record_origin::RecordOrigin`. */
export type RecordOrigin = "Unverified" | "Recorded" | "Generated" | "Invented";

export interface TeamSeasonRecord {
  /** Absent only in a hand-built fixture: the backend always writes it. */
  origin?: RecordOrigin;
  season: number;
  league_position: number;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goals_for: number;
  goals_against: number;
}

export type PlayerRole =
  // Goalkeeper
  | "Standard"
  | "BallPlayingKeeper"
  | "SweeperKeeper"
  // Center Back
  | "Stopper"
  | "CoverCB"
  | "BallPlayingCB"
  // Full Back / Wing Back
  | "AttackingFB"
  | "DefensiveFB"
  | "InvertedFB"
  | "WingBack"
  // Defensive Midfielder
  | "AnchorMan"
  | "BallWinner"
  | "DeepLyingPlaymaker"
  // Central Midfielder
  | "BoxToBox"
  | "Carrilero"
  | "Mezzala"
  // Attacking Midfielder
  | "AdvancedPlaymaker"
  | "ShadowStriker"
  // Wide
  | "WideForward"
  | "InsideForward"
  | "InvertedWinger"
  // Striker
  | "Poacher"
  | "TargetMan"
  | "DeepLyingForward"
  | "False9"
  | "PressingForward"
  | "CompleteForward";

export type BuildUpStyle = "Short" | "Mixed" | "Long";
export type PitchWidth = "Narrow" | "Normal" | "Wide";
export type Tempo = "Patient" | "Direct";
export type DefensiveLine = "VeryLow" | "Low" | "Medium" | "High";
export type PressingIntensity = "Passive" | "Medium" | "Aggressive";
export type DefensiveShape = "Stretched" | "Normal" | "Compact";
export type MarkingStyle = "Zonal" | "Mixed" | "ManToMan";
export type CounterPressDuration = "None" | "Short" | "Long";
export type BreakSpeed = "Slow" | "Medium" | "Fast";

export interface TacticsPhaseSettings {
  build_up_style: BuildUpStyle;
  width: PitchWidth;
  tempo: Tempo;
  defensive_line: DefensiveLine;
  pressing_intensity: PressingIntensity;
  defensive_shape: DefensiveShape;
  marking_style: MarkingStyle;
  counter_press_duration: CounterPressDuration;
  break_speed: BreakSpeed;
}

export interface TeamMatchRolesData {
  captain: string | null;
  vice_captain: string | null;
  penalty_taker: string | null;
  free_kick_taker: string | null;
  corner_taker: string | null;
}

/** Optional media paths for team branding. resolveLocalMediaPath accepts local paths only. */
export interface TeamMediaData {
  /** Local path to a team logo image; remote URLs and data URIs are ignored. */
  logo?: string;
}

export interface TeamData {
  id: string;
  name: string;
  short_name: string;
  country: string;
  football_nation?: string;
  city: string;
  stadium_name: string;
  stadium_capacity: number;
  finance: number;
  manager_id: string | null;
  reputation: number;
  wage_budget: number;
  transfer_budget: number;
  season_income: number;
  season_expenses: number;
  financial_ledger?: FinancialTransactionData[];
  formation: string;
  /** Empty in legacy saves: the in-possession formation is reused when defending. */
  out_of_possession_formation?: string;
  play_style: string;
  training_focus: string;
  training_intensity: string;
  training_schedule: string;
  /**
   * Optional because a team saved before migration v002 has none. The backend has persisted this
   * since that migration; the frontend type simply never declared it, so every read went through
   * `as any` and TypeScript could not have noticed a rename or a shape change on either side.
   */
  training_groups?: TrainingGroupData[];
  founded_year: number;
  colors: TeamColors;
  kit_pattern?: KitPattern;
  media?: TeamMediaData;
  facilities?: FacilitiesData;
  sponsorship?: SponsorshipData | null;
  starting_xi_ids: string[];
  match_roles?: TeamMatchRolesData;
  player_roles?: Record<string, PlayerRole>;
  tactics_phase?: TacticsPhaseSettings;
  form: string[];
  history: TeamSeasonRecord[];
}

export interface PlayerSeasonStats {
  appearances: number;
  goals: number;
  assists: number;
  clean_sheets: number;
  yellow_cards: number;
  red_cards: number;
  avg_rating: number;
  rated_appearances?: number;
  minutes_played: number;
  /** Days spent injured this season; absent in a payload that predates it. */
  injured_days?: number;
  /** Minutes whose shots, passes and tackles were recorded; absent in a payload that predates it. */
  detail_minutes_played?: number;
  shots?: number;
  shots_on_target?: number;
  passes_completed?: number;
  passes_attempted?: number;
  tackles_won?: number;
  interceptions?: number;
  fouls_committed?: number;
}

export interface HallOfFameLegendData {
  player_id: string;
  full_name: string;
  nationality: string;
  football_nation: string;
  position: string;
  appearances: number;
  goals: number;
  assists: number;
  titles: number;
  last_club_name: string | null;
  final_season: number | null;
}

export interface CareerEntry {
  season: number;
  team_id: string;
  team_name: string;
  appearances: number;
  goals: number;
  assists: number;
  /** Generated with the world, not a played or authored record. Absent in older saves. */
  synthetic?: boolean;
}

export type PlayerMovementKind =
  | "permanent_transfer"
  | "loan_start"
  | "loan_return"
  | "loan_to_buy"
  | "free_agent_signing"
  | "released"
  | "renewal"
  | "retired"
  | "initial_contract"
  | "academy_reassignment";

/** How a contract came to exist. Mirrors `ContractSource` in the domain crate. */
export type ContractSource = "initial" | "legacy_migrated" | "renewal" | "free_agent" | "transfer";

export type ReleaseReason = "expired" | "terminated";

/** The terms of one agreement, carried by a ledger entry that makes a contract. */
export interface ContractRecord {
  /** `null` is an honest unknown (a save from before starts were recorded). */
  start?: string | null;
  end?: string | null;
  /** Per week. */
  weekly_wage: number;
  source: ContractSource;
}

export interface PlayerMovementEntry {
  date: string;
  kind: PlayerMovementKind;
  from_team_id?: string | null;
  from_team_name?: string | null;
  to_team_id?: string | null;
  to_team_name?: string | null;
  fee?: number | null;
  loan_end_date?: string | null;
  contract?: ContractRecord | null;
  release_reason?: ReleaseReason | null;
}

export interface ContractExitIntentData {
  kind: "let_expire";
  set_on: string;
  reason?: string | null;
}

export interface ContractRenewalStateData {
  // Backend `RenewalSessionStatus` (domain/player.rs) uses serde default enum
  // representation — PascalCase variant names on the wire. Do not confuse with
  // the lowercase `session_status` in command responses, which goes through a
  // dedicated `serialize_session_status()` helper on the Rust side.
  status: "Idle" | "Open" | "Agreed" | "Blocked" | "Stalled";
  manager_blocked_until?: string | null;
  last_attempt_date?: string | null;
  last_assistant_attempt_date?: string | null;
  last_outcome?: string | null;
  conversation_round: number;
  exit_intent?: ContractExitIntentData | null;
}

export interface SteppingStonePromiseData {
  club_id: string;
  made_on: string;
  protected_from: string;
  expires_on: string;
  min_buyer_reputation: number;
  min_fee_pct_of_value: number;
  status: "active" | "fulfilled" | "lapsed" | "breached";
  resolved_on?: string | null;
}

export type FreeAgentTalkStatus =
  | "awaiting_response"
  | "counter_offered"
  | "signed"
  | "rejected"
  | "withdrawn"
  | "lost_to_rival"
  | "lapsed";

/** The biggest factor in a player's answer; the translation key is `freeAgents.reason.<value>`. */
export type FreeAgentTalkReason =
  | "wage_too_low"
  | "club_below_his_level"
  | "no_place_in_side_for_him"
  | "contract_too_short"
  | "offer_insulting"
  | "talks_broken_off"
  | "better_offer_elsewhere"
  | "club_cannot_afford"
  | "no_senior_place"
  | "manager_withdrew"
  | "counter_expired";

/** One club's offer to a player without a club, and where the talk stands. */
export interface FreeAgentTalkData {
  id: string;
  club_id: string;
  status: FreeAgentTalkStatus;
  weekly_wage: number;
  contract_years: number;
  signing_bonus: number;
  promise_stepping_stone: boolean;
  round: number;
  opened_on: string;
  updated_on: string;
  /** While awaiting a response: the day he answers. */
  respond_on: string | null;
  /** While a counter is on the table: what he asks for, and the last day it stands. */
  counter_wage: number | null;
  counter_years: number | null;
  counter_expires_on: string | null;
  closed_on: string | null;
  reason: FreeAgentTalkReason | null;
  /** True for the manager's club's talks; false for those the game makes for rival clubs. */
  made_by_manager: boolean;
}

export interface PlayerMoraleCoreData {
  manager_trust: number;
  renewal_state?: ContractRenewalStateData | null;
  /** A promise the manager made the player, kept or broken over the matches remaining. */
  pending_promise?: { kind: "PlayingTime"; matches_remaining: number } | null;
  /** The date until which the player won't take another talk. */
  talk_cooldown_until?: string | null;
  /** The club's promise not to obstruct a suitable future move; see `SteppingStonePromiseData`. */
  stepping_stone_promise?: SteppingStonePromiseData | null;
  /** Contract talks with clubs while the player has none: the manager's and rival clubs'. */
  free_agent_talks?: FreeAgentTalkData[];
  /** Sent by the backend; the frontend doesn't read them from the game state. */
  unresolved_issue?: unknown;
  recent_treatment?: unknown;
}

/**
 * Which list the club has put a player on. `Unregistered` is a contracted player the club has left
 * off its senior list: he is not an academy player and cannot play until he is registered.
 */
export type PlayerSquadRole = "Senior" | "Youth" | "Unregistered";

/** Optional media paths for player visuals. resolveLocalMediaPath accepts local paths only. */
export interface PlayerMediaData {
  /** Local path to a player face image; remote URLs and data URIs are ignored. */
  face?: string;
}

export interface PlayerData {
  provenance?: PlayerProvenanceData;
  /** A real player's recorded past. Left off the whole game state; a profile fetches it. */
  background?: CareerBackgroundData | null;
  /**
   * What `market_value` was last set against, for the season's revaluation. Backend bookkeeping the
   * screens never read; kept loosely typed so a change of its shape is not a frontend change.
   */
  value_basis?: Record<string, number>;
  /** Computed by the backend squad projection; never stored in a save. */
  match_day_eligible?: boolean;
  birth_country?: string | null;
  fitness?: number;
  id: string;
  match_name: string;
  full_name: string;
  date_of_birth: string;
  nationality: string;
  football_nation?: string;
  media?: PlayerMediaData;
  position: string;
  natural_position: string;
  alternate_positions: string[];
  footedness?: string;
  weak_foot?: number;
  training_focus: string | null;
  attributes: {
    pace: number;
    stamina: number;
    strength: number;
    agility: number;
    passing: number;
    shooting: number;
    tackling: number;
    dribbling: number;
    defending: number;
    positioning: number;
    vision: number;
    decisions: number;
    composure: number;
    aggression: number;
    teamwork: number;
    leadership: number;
    handling: number;
    reflexes: number;
    aerial: number;
  };
  condition: number;
  morale: number;
  injury: null | { name: string; days_remaining: number };
  /** Matches of his club he must still miss after a sending-off; absent or 0 = available. */
  suspended_matches?: number;
  team_id: string | null;
  retired: boolean;
  squad_role?: PlayerSquadRole;
  /**
   * When the current contract began. Absent or null means unknown, not expired:
   * a save from before the field existed knows only when the deal ends.
   */
  contract_start?: string | null;
  contract_end: string | null;
  wage: number;
  market_value: number;
  stats: PlayerSeasonStats;
  career: CareerEntry[];
  movement_history?: PlayerMovementEntry[];
  transfer_listed: boolean;
  loan_listed: boolean;
  transfer_offers: TransferOfferData[];
  loan_offers?: LoanOfferData[];
  active_loan?: ActiveLoanData | null;
  traits: string[];
  morale_core?: PlayerMoraleCoreData;
  /** Position-weighted overall rating (1–99). Computed by the backend from the player's natural position. */
  ovr?: number;
  /** Player's potential ceiling (1–99). Set at generation; higher than ovr for young players. */
  potential?: number;
  /** Jersey/squad number (1–99). Null if unassigned. */
  jersey_number?: number | null;
}

export interface TransferOfferData {
  id: string;
  from_team_id: string;
  fee: number;
  wage_offered: number;
  last_manager_fee: number | null;
  negotiation_round: number;
  suggested_counter_fee: number | null;
  status: "Pending" | "PendingRegistration" | "Accepted" | "Rejected" | "Withdrawn";
  date: string;
  registration_date?: string | null;
  /** Why an agreed transfer was voided at registration; absent for ordinary withdrawn talks. */
  registration_failure_reason?: string | null;
  /**
   * When talks ended, for offers that were rejected or withdrawn. Distinct from `date`, which
   * is when the offer arrived and is rewritten whenever a club re-opens talks.
   */
  closed_on?: string | null;
}

export interface LoanOfferData {
  id: string;
  from_team_id: string;
  parent_team_id: string;
  start_date: string;
  end_date: string;
  wage_contribution_pct: number;
  buy_option_fee?: number | null;
  last_manager_wage_contribution_pct?: number | null;
  last_manager_end_date?: string | null;
  last_manager_buy_option_fee?: number | null;
  negotiation_round?: number;
  suggested_wage_contribution_pct?: number | null;
  suggested_end_date?: string | null;
  suggested_buy_option_fee?: number | null;
  status: "Pending" | "PendingRegistration" | "Accepted" | "Rejected" | "Withdrawn";
  date: string;
  /** See {@link TransferOfferData.closed_on}. */
  closed_on?: string | null;
}

export interface ActiveLoanData {
  parent_team_id: string;
  loan_team_id: string;
  /** Name of the borrower when it is a club the world does not contain (a loan imported from a save). */
  loan_team_name?: string | null;
  start_date: string;
  end_date: string;
  wage_contribution_pct: number;
  buy_option_fee?: number | null;
  loan_start_minutes?: number;
  loan_start_appearances?: number;
  development_reported_minutes?: number;
  development_reported_appearances?: number;
  /** Where the end date, wage share and option come from. Absent in saves from before it existed. */
  terms_source?: LoanTermsSource;
}

/**
 * How much is known about a loan's terms: `estimated` terms were configured by the importer because
 * the data records the loan but not its terms, and must not be shown as contract facts.
 */
export type LoanTermsSource = "unrecorded" | "agreed" | "sourced" | "estimated";

/** `unavailable`: a real player the data has no earlier career for; none is shown or invented. */
export type EarlierCareerData = "generated" | "unavailable";

/** One spell at one club in one season, as an imported source records it before this career. */
export interface BackgroundSpellData {
  /** The first calendar year of the season: 2017 for 2017/18. */
  season: number;
  /** Empty when the source holds no name for the club. */
  club_name: string;
  team_id?: string | null;
  loan?: boolean;
  youth?: boolean;
  /** Absent when the source does not record the count: unknown, not zero. */
  appearances?: number | null;
  goals?: number | null;
  assists?: number | null;
}

export interface CareerBackgroundData {
  /** Which matches the counts cover. */
  scope: "league" | "all_competitions";
  spells: BackgroundSpellData[];
}

export interface PlayerProvenanceData {
  earlier_career?: EarlierCareerData;
  /** A club outside the simulated leagues that holds this player's contract, as the data states it. */
  outside_owner?: { club_id: string; club_name: string } | null;
}

export type StaffPost =
  | "AssistantManager"
  | "FirstTeamCoach"
  | "FitnessCoach"
  | "GoalkeepingCoach"
  | "YouthCoach"
  | "HeadOfYouth"
  | "Scout"
  | "HeadOfScouting"
  | "Analyst"
  | "Physio"
  | "HeadOfMedical";

export interface StaffData {
  id: string;
  first_name: string;
  last_name: string;
  /** The name to show: the known-as name, or the full name. The backend chooses; never rebuild it. */
  display_name: string;
  date_of_birth: string;
  nationality: string;
  football_nation?: string;
  birth_country?: string | null;
  known_as?: string | null;
  role: "AssistantManager" | "Coach" | "Scout" | "Physio";
  /**
   * The seat they fill when finer than `role` (an analyst has role Scout). The backend omits it
   * when it can be derived from role and specialization, so absence is not "unknown".
   */
  post?: StaffPost;
  attributes: {
    coaching: number;
    judgingAbility: number;
    judgingPotential: number;
    physiotherapy: number;
  };
  team_id: string | null;
  specialization: string | null;
  wage: number;
  contract_end: string | null;
}

export interface MessageAction {
  id: string;
  label: string;
  action_type:
    | "Acknowledge"
    | "Dismiss"
    | { NavigateTo: { route: string } }
    | { ChooseOption: { options: MessageActionOption[] } };
  resolved: boolean;
  label_key?: string;
}

export interface MessageActionOption {
  id: string;
  label: string;
  description: string;
  label_key?: string;
  description_key?: string;
}

export interface ScoutReportData {
  player_id: string;
  player_name: string;
  position: string;
  nationality: string;
  dob: string;
  team_name: string | null;
  pace: number | null;
  shooting: number | null;
  passing: number | null;
  dribbling: number | null;
  defending: number | null;
  physical: number | null;
  condition: number | null;
  morale: number | null;
  avg_rating: number | null;
  rating_key: string;
  potential_key: string;
  confidence_key: string;
}

export interface DelegatedRenewalCaseMessageData {
  player_id: string;
  player_name: string;
  status: string;
  agreed_wage?: number | null;
  agreed_years?: number | null;
  note_key?: string;
  note_params?: Record<string, string>;
}

export interface DelegatedRenewalReportMessageData {
  success_count: number;
  failure_count: number;
  stalled_count: number;
  cases: DelegatedRenewalCaseMessageData[];
}

export interface PlayerSelectionOptions {
  openRenewal?: boolean;
  openTermination?: boolean;
}

export interface MessageContext {
  team_id: string | null;
  team_name?: string | null;
  player_id: string | null;
  fixture_id: string | null;
  youth_target_position?: string | null;
  youth_search_region?: string | null;
  youth_search_objective?: string | null;
  youth_prospects?: PlayerData[];
  match_result: null | {
    home_team_id: string;
    home_team_name?: string;
    away_team_id: string;
    away_team_name?: string;
    home_goals: number;
    away_goals: number;
  };
  scout_report?: ScoutReportData;
  delegated_renewal_report?: DelegatedRenewalReportMessageData;
}

export interface MessageData {
  id: string;
  subject: string;
  body: string;
  sender: string;
  sender_role: string;
  date: string;
  read: boolean;
  category: string;
  priority: string;
  actions: MessageAction[];
  context: MessageContext;
  subject_key?: string;
  body_key?: string;
  sender_key?: string;
  sender_role_key?: string;
  i18n_params?: Record<string, string>;
}

export interface ManagerCareerStats {
  origin?: RecordOrigin;
  matches_managed: number;
  wins: number;
  draws: number;
  losses: number;
  trophies: number;
  best_finish: number | null;
}

export interface ManagerCareerEntry {
  origin?: RecordOrigin;
  team_id: string;
  team_name: string;
  start_date: string;
  end_date: string | null;
  matches: number;
  wins: number;
  draws: number;
  losses: number;
  best_league_position: number | null;
}

export interface ManagerData {
  id: string;
  first_name: string;
  last_name: string;
  /** What they are called when it differs from their name; shown via `display_name`. */
  known_as?: string | null;
  /** The name to show: decided in Rust (known-as, else first and last name). Render as is. */
  display_name: string;
  date_of_birth: string;
  nationality: string;
  football_nation?: string;
  birth_country?: string | null;
  reputation: number;
  satisfaction: number;
  fan_approval: number;
  team_id: string | null;
  warning_stage?: number;
  /** Holding the job until a permanent appointment arrives. */
  interim?: boolean;
  career_stats: ManagerCareerStats;
  career_history: ManagerCareerEntry[];
}

/** Mirrors the backend's `FixtureCompetition` enum. */
export type FixtureCompetition =
  | "League"
  | "Cup"
  | "ContinentalClub"
  | "InternationalClub"
  | "InternationalNation"
  | "Friendly"
  | "FriendlyCup"
  | "PreseasonTournament";

export interface FixtureData {
  id: string;
  competition_id?: string;
  matchday: number;
  date: string;
  home_team_id: string;
  away_team_id: string;
  competition: FixtureCompetition;
  /** Whether the match is played for something: not a friendly, friendly cup or preseason
   *  tournament. Computed by the backend (`Fixture::is_competitive`), never stored. */
  competitive: boolean;
  /** The side a knockout tie sends on once there is a result (goals, then the shootout); null
   *  before one. Computed by the backend (`Fixture::advancing_team_id`), never stored; read it for
   *  knockout fixtures only. */
  advancing_team_id: string | null;
  status: "Scheduled" | "InProgress" | "Completed";
  /** Set when the match was moved off a date the player had already been shown. */
  postponement?: {
    original_date: string;
    reason: "InternationalWindow" | "CupTie" | "ContinentalTie" | "LeagueClash";
  } | null;
  result: null | {
    home_goals: number;
    away_goals: number;
    home_scorers: { player_id: string; minute: number }[];
    away_scorers: { player_id: string; minute: number }[];
    report?: CompactMatchReportData | null;
    /** Shootout score when a knockout tie was decided on penalties. */
    home_penalties?: number | null;
    away_penalties?: number | null;
  };
}

export interface CompactMatchEventData {
  minute: number;
  event_type: string;
  side: "Home" | "Away";
  player_id: string | null;
  secondary_player_id: string | null;
  /** For an own goal: the player who scored it into his own net (`player_id` is null). */
  own_goal_by?: string | null;
}

export interface CompactTeamMatchStatsData {
  possession_pct: number;
  shots: number;
  shots_on_target: number;
  fouls: number;
  corners: number;
  yellow_cards: number;
  red_cards: number;
}

export interface CompactMatchReportData {
  total_minutes: number;
  /** Whether the engine recorded extra time; absent or null for a report saved before it did. */
  extra_time_played?: boolean | null;
  home_stats: CompactTeamMatchStatsData;
  away_stats: CompactTeamMatchStatsData;
  events: CompactMatchEventData[];
  /** Marks out of ten by player id, kept only for a match the user's club played. */
  player_ratings?: Record<string, number>;
}

export interface StandingData {
  team_id: string;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goals_for: number;
  goals_against: number;
  points: number;
}

export interface CompletedTransferData {
  date: string;
  from_team_id: string;
  to_team_id: string;
  player_id: string;
  fee: number;
}

export interface TransferRumourData {
  id: string;
  date: string;
  player_id: string;
  player_name: string;
  team_id: string;
  team_name: string;
}

/** The authored season specification shared by package definitions and runtime calendars. */
export interface CompetitionCalendarData {
  division?: { familyId: string; tier: number; phase: "annual" | "opening" | "closing" } | null;
  windowEnd?: { month: number; day: number } | null;
  /** How a league table's rounds fall across the week (weights Monday first); absent is the one-day-a-week cadence. */
  matchdayPattern?: {
    weekend: number[];
    midweek: number[];
    midweekRounds: number;
  } | null;
}

/** What moves between two divisions: direct places, a play-off, a barrage. */
export interface BoundaryRuleData {
  promoted_direct: number;
  promotion_playoff: {
    from_rank: number;
    to_rank: number;
    round_legs: number;
    final_legs: number;
  } | null;
  relegated_direct: number;
  barrage: {
    upper_rank: number;
    lower_from_rank: number;
    lower_to_rank: number;
    bracket_legs: number;
    tie_legs: number;
  } | null;
  status: "Confirmed" | "Unverified" | "Assumed";
  note: string;
}

/** One tie of a play-off or barrage, as the history keeps it. */
export interface PlayoffTieData {
  stage: string;
  home_team_id: string;
  away_team_id: string;
  legs: [number, number][];
  penalties: [number, number] | null;
  winner_id: string;
}

/** What a division boundary moved when a season ended. */
export interface BoundaryMovementsData {
  upper_competition_id: string;
  lower_competition_id: string;
  season: number;
  promoted_direct: string[];
  promoted_playoff: string[];
  relegated_direct: string[];
  relegated_barrage: string[];
  ties: PlayoffTieData[];
  reserves_blocked: string[];
  reserves_forced_down: string[];
  reserves_readmitted: string[];
}

/** A finished edition of a competition: who won, how the final went, what it moved. */
export interface EditionSummaryData {
  competition_id: string;
  season: number;
  completed_on: string;
  champion_id: string;
  runner_up_id: string | null;
  final_result: {
    home_team_id: string;
    away_team_id: string;
    home_goals: number;
    away_goals: number;
    home_penalties: number | null;
    away_penalties: number | null;
  } | null;
  movements: BoundaryMovementsData | null;
}

/** One club's row of a league-phase table, in the regulations' ranking order. */
export interface LeaguePhaseRowData {
  team_id: string;
  position: number;
  played: number;
  won: number;
  drawn: number;
  lost: number;
  goals_for: number;
  goals_against: number;
  away_goals_for: number;
  away_wins: number;
  points: number;
  opponents_points: number;
  opponents_goal_difference: number;
  opponents_goals_for: number;
  disciplinary_points: number;
  /** Only when the world supplied one; never invented. */
  coefficient: number | null;
}

export type LeaguePhaseStageData =
  | "Created"
  | "LeaguePhaseScheduled"
  | "LeaguePhaseInProgress"
  | "LeaguePhaseCompleted"
  | "KnockoutPlayoffs"
  | "RoundOf16"
  | "QuarterFinals"
  | "SemiFinals"
  | "Final"
  | "Completed";

export type KnockoutStageData = "Playoffs" | "RoundOf16" | "QuarterFinals" | "SemiFinals" | "Final";

export interface KnockoutTieData {
  id: string;
  stage: KnockoutStageData;
  slot: number;
  path: number;
  /** Hosts the return leg. */
  seeded_team_id: string;
  /** Hosts the first leg. */
  unseeded_team_id: string;
  /** Leg fixture ids in the order played; a single one for the final. */
  fixture_ids: string[];
  resolution: null | {
    winner_id: string;
    seeded_goals: number;
    unseeded_goals: number;
    /** `[seeded, unseeded]` when a shootout decided it. */
    penalties: [number, number] | null;
    decision: "Aggregate" | "ExtraTime" | "Penalties";
  };
}

/** What a league-phase competition accumulates beyond its fixtures. */
export interface LeaguePhaseData {
  stage: LeaguePhaseStageData;
  calendar_year: number;
  seeding: string[];
  pots: string[][];
  table: LeaguePhaseRowData[];
  outcome: null | {
    ranking: string[];
    direct: string[];
    playoff: string[];
    eliminated: string[];
    coefficient_fallback_used: boolean;
  };
  ties: KnockoutTieData[];
  champion_id: string | null;
  /** A translation key: why the draw could not be made. */
  draw_error: string | null;
  /** Club coefficients the pots were seeded by; empty for an edition seeded by reputation. */
  coefficients?: Record<string, number>;
  /** Clubs that traded places across a pot boundary to make the draw possible. */
  pot_adjustments?: {
    moved_club_id: string;
    exchanged_club_id: string;
    from_pot: number;
    to_pot: number;
    /** Rank places the two clubs moved in all; 0 for an adjustment saved before it was kept. */
    rank_displacement?: number;
    reason?: "Unrecorded" | "AssociationLoad";
  }[];
}

export interface LeagueData {
  /** League-phase competitions only. */
  league_phase?: LeaguePhaseData | null;
  season_start_month?: number;
  season_start_day?: number;
  /** Where finishing places lead (a continental cup, promotion); read by the backend only. */
  berths?: unknown[];
  calendar?: {
    definition_id: string;
    edition_basis:
      | { kind: "calendarYear" }
      | { kind: "legacyOrdinal"; season_at_opener: number; opener_year: number }
      | { kind: "unresolved" };
    league_legs: number | null;
    matchday_gap_days: number | null;
    season: CompetitionCalendarData;
  } | null;
  id: string;
  name: string;
  kind?: string;
  scope?: string;
  season: number;
  region_id?: string | null;
  country_id?: string | null;
  required_region_ids?: string[];
  participant_ids?: string[];
  rules?: {
    format: "LeagueTable" | "Knockout" | "GroupAndKnockout" | "LeaguePhaseAndKnockout";
    counts_in_season_flow: boolean;
    /** League-phase competitions only: the shape of the league phase. */
    league_phase?: {
      pot_count: number;
      opponents_per_pot: number;
      direct_places: number;
      playoff_places: number;
    } | null;
    group_size?: number;
    group_best_third_qualifiers?: number;
    group_qualifiers_per_group?: number;
    group_stage_legs?: number;
    group_matchday_gap_days?: number;
    knockout_matches_per_day?: number;
    knockout_round_gap_days?: number;
    /** Order in which level clubs are separated, when the competition authors one. */
    tiebreakers?: string[];
    /** What moves between this division and the one below it, season by season. */
    ladder?: { boundaries: { from_season: number; rule: BoundaryRuleData }[] };
    reserve_sides?: { team_id: string; parent_id: string }[];
    withdrawn_sides?: { team_id: string; since_season: number }[];
    cup?: {
      draw: "Sequential" | "Random";
      feeder_ids: string[];
      exclude_reserve_sides: boolean;
      round_dates: { month: number; day: number }[];
      /** Mixed into the draw so careers from one world draw differently; absent before it existed. */
      draw_salt?: number;
      note: string;
    };
  };
  fixtures: FixtureData[];
  standings: StandingData[];
  groups?: {
    id: string;
    name: string;
    team_ids: string[];
    standings: StandingData[];
  }[];
  knockout_rounds?: {
    id: string;
    name: string;
    fixture_ids: string[];
    bye_team_ids?: string[];
    completed: boolean;
  }[];
  transfer_log?: CompletedTransferData[];
  transfer_rumours?: TransferRumourData[];
  priority?: number;
  name_key?: string;
}

export interface WorldCupChampionData {
  year: number;
  nation_code: string;
  nation_name: string;
}

export interface NationalTeamData {
  id: string;
  name: string;
  football_nation: string;
  region_id?: string | null;
  squad_player_ids: string[];
  manager_name?: string | null;
  reputation: number;
  fixtures: FixtureData[];
  name_key?: string | null;
}

export interface WorldRegionData {
  id: string;
  name: string;
  country_codes: string[];
}

export type SeasonPhase = "Preseason" | "InSeason" | "PostSeason";

export type TransferWindowStatus = "Closed" | "Open" | "DeadlineDay";

export type TransferWindowKind = "Summer" | "Winter";

/** The window the clock is in, or the next to open when none is. `opens_on`, `closes_on` and
 *  `kind` always describe the same window; `following_*` describe the one after it. */
export interface TransferWindowContextData {
  status: TransferWindowStatus;
  opens_on: string | null;
  closes_on: string | null;
  days_until_opens: number | null;
  days_remaining: number | null;
  kind?: TransferWindowKind | null;
  following_opens_on?: string | null;
  following_kind?: TransferWindowKind | null;
  /** First day of the registration season the clock is in; moves once a year. */
  season_started_on?: string | null;
}

export interface SeasonContextData {
  phase: SeasonPhase;
  season_start: string | null;
  season_end: string | null;
  days_until_season_start: number | null;
  transfer_window: TransferWindowContextData;
  /** Whether the rollover to next season is available now. Decided by the
   *  backend, which is also what `advance_to_next_season` enforces. */
  season_complete: boolean;
}

export interface NewsMatchScore {
  home_team_id: string;
  away_team_id: string;
  home_goals: number;
  away_goals: number;
}

export interface NewsArticle {
  id: string;
  headline: string;
  body: string;
  source: string;
  date: string;
  category: string;
  team_ids: string[];
  player_ids: string[];
  match_score: NewsMatchScore | null;
  read: boolean;
  headline_key?: string;
  body_key?: string;
  source_key?: string;
  i18n_params?: Record<string, string>;
}

export interface SeasonAwardEntryData {
  player_id: string;
  player_name: string;
  team_id: string;
  team_name: string;
  value: number;
}

export interface SeasonManagerAwardEntryData {
  manager_id: string;
  manager_name: string;
  team_id: string;
  team_name: string;
  value: number;
  win_rate: number;
}

export interface SeasonAwardsData {
  golden_boot: SeasonAwardEntryData[];
  assist_king: SeasonAwardEntryData[];
  player_of_year: SeasonAwardEntryData[];
  clean_sheet_king: SeasonAwardEntryData[];
  most_appearances: SeasonAwardEntryData[];
  young_player: SeasonAwardEntryData[];
  manager_of_season: SeasonManagerAwardEntryData[];
}

export interface BoardObjective {
  id: string;
  description: string;
  target: number;
  objective_type: string;
  met: boolean;
}

export interface ScoutingAssignment {
  id: string;
  scout_id: string;
  player_id: string;
  days_remaining: number;
}

export interface ScoutedPlayer {
  player_id: string;
  scouted_on: string;
  attributes: PlayerData["attributes"];
}

/** The backend's verdict on a report: out of date once the season it was scouted in is over. */
export interface ScoutedPlayerView extends ScoutedPlayer {
  out_of_date: boolean;
}

export interface YouthScoutingAssignment {
  id: string;
  scout_id: string;
  region?: string;
  objective?: string;
  target_position?: string | null;
  days_remaining: number;
}

export interface GameStateData {
  /** Names the career this game was installed as; commands that write on the screen's behalf hand it back. */
  career_token?: number;
  /**
   * Orders the snapshots of one career: the backend advances it on every write. Only compared
   * between games with the same `career_token` (see `isStaleSnapshot`); a new career restarts at 1.
   */
  state_revision?: number;
  manager_id?: string;
  /** The seed the day's dice come from. A u64 in Rust: past 2^53 a JS number rounds it, so never compute with it. */
  seed?: number;
  days_since_last_job_offer?: number | null;
  /** Days each club has been without a manager, by club id. */
  vacant_team_days?: Record<string, number>;
  /** Keys of one-off events already announced, so none is announced twice. */
  emitted_events?: string[];
  legacy_tactics_imported?: boolean;
  legacy_world_cup_draw?: boolean;
  /** Sent by the backend; the frontend reads these through their own commands. */
  custom_tactics?: unknown[];
  scouted_players?: unknown[];
  /** The scouting dossier's own state; the screen reads it through its own command. */
  scouting_dossier?: unknown;
  /** Backend bookkeeping the screens never read (transfer calendar, instalments, valuation scale). */
  transfer_calendar_anchor?: unknown;
  transfer_obligations?: unknown;
  value_scale?: unknown;
  /**
   * What the manager has handed to the staff. `proposals` are the steps the assistant is holding for
   * the manager's answer (the dashboard only counts them); the staff screen reads the rest through
   * its own command.
   */
  /** What the manager has said to his players and the press; backend bookkeeping. */
  interactions?: { records: unknown[] };
  delegation?: {
    protected_players?: string[];
    proposals?: { id: string }[];
    negotiation?: NegotiationPolicy;
    /** The rest of the assistant's memory (logs, limits, last run): backend bookkeeping. */
    [bookkeeping: string]: unknown;
  };

  clock: {
    current_date: string;
    start_date: string;
  };
  manager: ManagerData;
  managers?: ManagerData[];
  teams: TeamData[];
  players: PlayerData[];
  staff: StaffData[];
  messages: MessageData[];
  news: NewsArticle[];
  competitions?: LeagueData[];
  national_teams?: NationalTeamData[];
  world_history?: {
    world_cup_champions?: WorldCupChampionData[];
    national_team_ranking?: { nation_code: string; points: number }[];
    world_cup_hosts?: { year: number; nation_code: string; nation_name: string }[];
    /** Sent by the backend; the frontend reads awards through get_season_awards instead. */
    rivalries?: unknown[];
    season_awards?: unknown[];
  };
  active_region_ids?: string[];
  active_competition_ids?: string[];
  league: LeagueData | null;
  scouting_assignments: ScoutingAssignment[];
  youth_scouting_assignments?: YouthScoutingAssignment[];
  board_objectives: BoardObjective[];
  season_context: SeasonContextData;
  available_staff_market_last_activity_date?: string | null;
  extra_translations?: Record<string, Record<string, unknown>>;
  package_lockfile?: Array<{ id: string; version: string; hash: string }>;
}

/** How hard the staff holds out when a club offers for one of the manager's players. */
export type SellingStance = "flexible" | "balanced" | "firm" | "veryFirm";

/** How much the staff is ready to pay for a player the squad needs. */
export type BuyingStance = "economical" | "balanced" | "ambitious";

/** The manager's standing instructions on the market, saved with the career. */
export interface NegotiationPolicy {
  selling: SellingStance;
  buying: BuyingStance;
  /** Senior players the manager wants on the list, 20 to 30. */
  preferred_squad_size: number;
  /** An important player is not let go before somebody comparable is in. */
  secure_replacements: boolean;
}
