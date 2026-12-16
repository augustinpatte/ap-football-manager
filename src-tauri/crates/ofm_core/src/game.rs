use crate::clock::GameClock;
use domain::finance::CashJournal;
use domain::league::{CompetitionType, FixtureStatus, League};
use domain::manager::Manager;
use domain::message::InboxMessage;
use domain::national_team::NationalTeam;
use domain::news::NewsArticle;
use domain::player::{Player, PlayerAttributes, Position};
use domain::season::SeasonContext;
use domain::staff::Staff;
use domain::team::Team;
use domain::world_history::WorldHistoryArchive;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveType {
    LeaguePosition,
    Wins,
    GoalsScored,
    FinancialStability,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoardObjective {
    pub id: String,
    pub description: String,
    pub target: u32,
    pub objective_type: ObjectiveType,
    pub met: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoutingAssignment {
    pub id: String,
    pub scout_id: String,
    pub player_id: String,
    pub days_remaining: u32,
}

/// What a finished scouting job revealed about a player, as of `scouted_on`.
/// The attributes are a snapshot *as the scout read them* (each off by up to his error, see
/// `scouting_dossier`), and they do not follow the player's later changes.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoutedPlayer {
    pub player_id: String,
    pub scouted_on: String,
    pub attributes: PlayerAttributes,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum YouthScoutingRegion {
    #[default]
    Domestic,
    International,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum YouthScoutingObjective {
    #[default]
    Balanced,
    HighPotential,
    ReadySoon,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct YouthScoutingAssignment {
    pub id: String,
    pub scout_id: String,
    #[serde(default)]
    pub region: YouthScoutingRegion,
    #[serde(default)]
    pub objective: YouthScoutingObjective,
    pub target_position: Option<Position>,
    pub days_remaining: u32,
}

/// What the calendar sweep needs to know about the day it ends: which bracket fixtures had
/// already been shown to the player when `date` began.
#[derive(Debug, Clone)]
pub struct DayStart {
    pub date: String,
    pub bracket_fixtures: std::collections::HashSet<(String, String)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub clock: GameClock,
    pub manager: Manager,
    #[serde(default)]
    pub manager_id: String,
    #[serde(default)]
    pub managers: Vec<Manager>,
    pub teams: Vec<Team>,
    pub players: Vec<Player>,
    pub staff: Vec<Staff>,
    pub messages: Vec<InboxMessage>,
    #[serde(default)]
    pub news: Vec<NewsArticle>,
    #[serde(default)]
    pub competitions: Vec<League>,
    #[serde(default)]
    pub national_teams: Vec<NationalTeam>,
    #[serde(default)]
    pub active_region_ids: Vec<String>,
    #[serde(default)]
    pub active_competition_ids: Vec<String>,
    /// DEPRECATED (legacy, back-compat only). Superseded by `competitions`, which
    /// is the single source of truth. Retained for two reasons: loading saves
    /// written before the multi-competition system (see
    /// [`Game::promote_legacy_league`], run on load to populate `competitions`
    /// from it), and as the turn loop's working buffer (`sync_legacy_league`
    /// mirrors the user's competition here). Do not add new readers; it will be
    /// removed once the save-format gate has migrated all saves off it.
    #[serde(default)]
    pub league: Option<League>,
    #[serde(default)]
    pub scouting_assignments: Vec<ScoutingAssignment>,
    #[serde(default)]
    pub youth_scouting_assignments: Vec<YouthScoutingAssignment>,
    #[serde(default)]
    pub scouted_players: Vec<ScoutedPlayer>,
    /// The reports the club holds on players (as ranges, never true values) and its shortlist.
    #[serde(default)]
    pub scouting_dossier: crate::scouting_dossier::ScoutingDossier,
    #[serde(default)]
    pub board_objectives: Vec<BoardObjective>,
    #[serde(default)]
    pub season_context: SeasonContext,
    /// The season-start date the world's transfer windows are laid out from
    /// (`transfer_windows`), `YYYY-MM-DD`. Pinned once, by the first refresh that finds a
    /// published season start, and carried forward a year at a time; `None` until then, which an
    /// old save also reads as. Persistence is `game_meta.transfer_calendar_anchor`.
    #[serde(default)]
    pub transfer_calendar_anchor: Option<String>,
    #[serde(default)]
    pub days_since_last_job_offer: Option<u32>,
    #[serde(default)]
    pub available_staff_market_last_activity_date: Option<String>,
    /// What the manager has handed to the staff, and what the staff has proposed.
    #[serde(default)]
    pub delegation: domain::delegation::DelegationState,
    /// What the manager has said to his players and the press, so that no occasion pays twice.
    #[serde(default)]
    pub interactions: domain::interactions::InteractionLedger,
    /// The manager's dressing room: partnerships and what happened in it. Out of the screens' copy;
    /// the dressing-room screen asks for its own view.
    #[serde(default)]
    pub dynamics: domain::dynamics::DynamicsState,
    /// The milestones of the people and clubs the manager follows. Kept out of the copy that goes
    /// to the screens (`into_ui`): a profile asks for one subject's timeline when it opens.
    #[serde(default)]
    pub career_memory: domain::career_memory::CareerMemory,
    /// The club's monthly readings of its own players. Out of the screens' copy as well.
    #[serde(default)]
    pub development: domain::development_history::DevelopmentHistory,
    /// The reviews of finished seasons, one per club and season, written once at the rollover.
    #[serde(default)]
    pub season_reviews: domain::season_review::SeasonReviews,
    #[serde(default)]
    pub vacant_team_days: HashMap<String, u32>,
    #[serde(default)]
    pub world_history: WorldHistoryArchive,
    /// Frozen outcomes of finished competition editions; append-only. Skipped on IPC serde
    /// because nothing in the UI reads it yet and it grows every season. Persistence is the
    /// `competition_edition_archive` table, not Game JSON.
    #[serde(skip)]
    pub edition_archive: Vec<domain::edition_archive::CompletedEdition>,
    /// Players who have stopped playing, frozen at retirement. Skipped on IPC serde like the
    /// edition archive: it only grows. Persistence is the `retired_players` table.
    #[serde(skip)]
    pub retired_players: Vec<domain::retired_player::RetiredPlayer>,
    /// What the daily calendar sweep last saw of the calendar. The sweep runs only when this
    /// differs from the calendar as it stands. `None` after a load, so the first day after one
    /// always sweeps.
    #[serde(skip)]
    pub calendar_fingerprint: Option<u64>,
    /// Set by a load: the calendar this save was written with has not been checked against
    /// today's calendar rules (rest between matches, international windows). The check moves
    /// matches, so it belongs to the first day played from the loaded state, not to the load:
    /// `turn::begin_day` and `process_day` run it once and clear this.
    #[serde(skip)]
    pub calendar_repair_pending: bool,
    /// The bracket fixtures that existed when the current day began, taken before anything is
    /// played. A round drawn during the day is not among them, however it came to be drawn (the
    /// player's own result, another match): its dates were never shown to the player. Dropped at
    /// the end of the day it describes.
    #[serde(skip)]
    pub day_start: Option<DayStart>,
    /// Unemployed managers who have left the active pool, whole and frozen, so a club's past
    /// managers stay readable without every reader of `managers` filtering them out. Skipped on
    /// IPC serde like the other archives. Persistence is the `retired_managers` table.
    #[serde(skip)]
    pub retired_managers: Vec<Manager>,
    /// Read mail older than half a year, moved out of `messages` so the daily response stays small
    /// (`inbox_archive`). Skipped on IPC serde like the other archives; the UI pages it through
    /// `get_archived_messages`. Persistence is the `archived_messages` table.
    #[serde(skip)]
    pub archived_messages: Vec<InboxMessage>,
    /// Tactics the player saved, in the order they made them. Career-scoped, not club-scoped.
    /// Persistence is the `custom_tactics` table.
    #[serde(default)]
    pub custom_tactics: Vec<domain::custom_tactic::CustomTactic>,
    /// True once the player's old browser library of custom tactics has been copied into this
    /// career. The copy runs once: without the mark, a tactic the player deleted would be copied
    /// back from the browser key on the next load. A save from before this existed reads false and
    /// is copied in once more, then marked. Persistence is `game_meta.legacy_tactics_imported`.
    #[serde(default)]
    pub legacy_tactics_imported: bool,
    /// Names the career this game was installed as (`StateManager::next_career_token`). It travels
    /// to the screen with the game, and a command that writes on the screen's behalf hands it back
    /// to be checked against the active game inside the write. Not saved: a loaded game is
    /// installed again and gets a fresh one. 0 for a game that was never installed (tests).
    #[serde(default)]
    pub career_token: u64,
    /// Orders the snapshots of one installed career. `StateManager` advances it under the game
    /// lock on every write (`update_game`, `set_game`), so a game handed to the screen carries the
    /// revision of the state it shows and the screen can refuse an answer older than the one it
    /// already holds. Only meaningful together with `career_token`: a new career restarts at 1.
    /// May advance without a visible change (a write that found nothing to do), never goes back.
    /// Not saved: a loaded game is installed again and starts a new count. 0 for a game that was
    /// never installed (tests).
    #[serde(default)]
    pub state_revision: u64,
    /// Keys of events that have already been announced to the player.
    ///
    /// This is the sent-ledger. It exists because `messages` cannot serve as
    /// one: the player deletes from the inbox and clears it, so "is this id in
    /// `messages`?" answers "is it still in the mailbox", not "was it ever
    /// sent". Generators that used the mailbox as their guard re-fired the
    /// moment a message was removed — see issue #520. Nothing outside
    /// [`crate::inbox`] should write to this.
    #[serde(default)]
    pub emitted_events: BTreeSet<String>,
    /// Per-locale translation bundles from the world package (if any), keyed by
    /// locale code. The frontend merges these into the active i18n namespace so
    /// custom competition `name_key` values resolve to package-supplied strings.
    #[serde(default, skip_serializing_if = "std::collections::HashMap::is_empty")]
    pub extra_translations: std::collections::HashMap<String, serde_json::Value>,
    /// Records which `.ofm` packages were used to build this save.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub package_lockfile: Vec<crate::generator::PackageLock>,
    /// The one seed every random choice on the day path is derived from, through
    /// [`Game::rng_for`]. It is the seed the world was generated from, so a career
    /// can be replayed from its start; `0` only for a game that was never given one
    /// (tests), which is still a fixed seed and so still reproducible.
    #[serde(default)]
    pub seed: u64,
    /// The scale this career's market values sit on, fitted from the world it began in and kept
    /// with the save so a value is read the same way whatever world is installed later. Native
    /// (empty) for a generated world and for any career begun before scales were stored: those
    /// carry values by the native formula. Persistence is `game_meta.value_scale`.
    #[serde(default)]
    pub value_scale: crate::value_scale::ValueScale,
    /// True for a career that began before World Cups were drawn from the game's seed: its
    /// field and groups keep being drawn from the cup year alone, as they were, so a draw
    /// already made is not contradicted by the next. Never set on a new game.
    #[serde(default)]
    pub legacy_world_cup_draw: bool,

    /// Append-only cash journal. `Clone` is a pointer bump; `post` copy-on-writes.
    /// Skipped on IPC serde. Persistence is incremental SQL, not Game JSON.
    #[serde(skip)]
    pub cash_journal: CashJournal,
    /// What completed transfers still owe: later instalments of a fee, clauses on the next sale.
    /// Persisted in its own table (`transfer_obligations`), not in a player's record, so it
    /// outlives the offer it came from.
    #[serde(default)]
    pub transfer_obligations: Vec<domain::transfer_terms::TransferObligation>,
    /// Ids `post` added since the last successful flush of the live Game.
    /// `SaveManager::save_game` takes `&Game` and cannot clear this; see
    /// `persist_active_game`.
    #[serde(skip)]
    pub cash_journal_dirty_ids: Vec<String>,
    /// Set when the journal was folded (`CashJournal::fold_before`) and the file has not been told:
    /// the first day, `YYYY-MM-DD`, from which posts were kept in full. The next save removes the
    /// stored posts before it that are not folds, and the save that did so clears it
    /// (`application::saving`). Never saved or sent over IPC: it is the pending half of an
    /// operation, and a loaded game has nothing pending.
    #[serde(skip)]
    pub cash_journal_fold_pending: Option<String>,
    /// Every emergency squad top-up this session made
    /// ([`crate::squad_floor::restore_minimum_squad`]). A diagnostic, not game
    /// state: never saved or sent over IPC, so a loaded game starts it empty.
    /// Ordinary squad planning should leave it empty for AI clubs; tests and
    /// the season harness read it to check that it does.
    #[serde(skip)]
    pub squad_floor_top_ups: Vec<crate::squad_floor::SquadFloorTopUp>,
}

/// The serialised names of the fields [`Game::into_ui`] empties: the career's long memories, which
/// a screen asks for by key when it needs them. Any other copy sent to a screen leaves out the same
/// names, so the list lives here beside the code that empties them.
pub const LONG_MEMORY_FIELDS: [&str; 4] =
    ["career_memory", "development", "season_reviews", "dynamics"];

impl Game {
    /// The copy that goes to the screen: every player without the season-by-season
    /// `career` and the `movement_history` entries (about a quarter of the state), which
    /// one profile loads on demand through `get_player_history`.
    pub fn ui_clone(&self) -> Game {
        self.clone().into_ui()
    }

    /// [`Game::ui_clone`] for a game that is already a copy.
    pub fn into_ui(mut self) -> Game {
        self.career_memory = domain::career_memory::CareerMemory::default();
        self.development = domain::development_history::DevelopmentHistory::default();
        self.season_reviews = domain::season_review::SeasonReviews::default();
        self.dynamics = domain::dynamics::DynamicsState::default();
        for player in &mut self.players {
            player.elide_history_for_wire();
        }
        // The screens rank a table by points, goal difference and goals scored. A competition
        // with authored tiebreakers (head-to-head, away goals...) is ranked by the backend, and
        // the table is sent in that order for the screens to keep.
        for competition in &mut self.competitions {
            if !competition.rules.tiebreakers.is_empty() {
                competition.standings = competition.sorted_standings();
            }
        }
        self
    }

    pub fn new(
        clock: GameClock,
        manager: Manager,
        teams: Vec<Team>,
        players: Vec<Player>,
        staff: Vec<Staff>,
        messages: Vec<InboxMessage>,
    ) -> Self {
        let manager_id = manager.id.clone();
        let managers = vec![manager.clone()];
        let dynamics = domain::dynamics::DynamicsState {
            tracking_since: clock.current_date.format("%Y-%m-%d").to_string(),
            ..domain::dynamics::DynamicsState::default()
        };
        let mut game = Self {
            clock,
            manager,
            manager_id,
            managers,
            teams,
            players,
            staff,
            messages,
            news: vec![],
            competitions: vec![],
            national_teams: vec![],
            active_region_ids: vec![],
            active_competition_ids: vec![],
            league: None,
            scouting_assignments: vec![],
            youth_scouting_assignments: vec![],
            scouted_players: vec![],
            scouting_dossier: Default::default(),
            board_objectives: vec![],
            season_context: SeasonContext::default(),
            transfer_calendar_anchor: None,
            days_since_last_job_offer: None,
            available_staff_market_last_activity_date: None,
            delegation: domain::delegation::DelegationState::default(),
            interactions: domain::interactions::InteractionLedger::default(),
            dynamics,
            career_memory: domain::career_memory::CareerMemory::default(),
            development: domain::development_history::DevelopmentHistory::default(),
            season_reviews: domain::season_review::SeasonReviews::default(),
            vacant_team_days: HashMap::new(),
            world_history: WorldHistoryArchive::default(),
            edition_archive: Vec::new(),
            retired_players: Vec::new(),
            calendar_fingerprint: None,
            calendar_repair_pending: false,
            day_start: None,
            retired_managers: Vec::new(),
            custom_tactics: Vec::new(),
            legacy_tactics_imported: false,
            career_token: 0,
            state_revision: 0,
            archived_messages: Vec::new(),
            emitted_events: BTreeSet::new(),
            extra_translations: std::collections::HashMap::new(),
            package_lockfile: vec![],
            seed: 0,
            value_scale: crate::value_scale::ValueScale::native(),
            legacy_world_cup_draw: false,
            cash_journal: CashJournal::default(),
            transfer_obligations: Vec::new(),
            cash_journal_dirty_ids: Vec::new(),
            cash_journal_fold_pending: None,
            squad_floor_top_ups: Vec::new(),
        };
        game.promote_legacy_league();
        crate::football_identity::upgrade_game_football_identities(&mut game);
        crate::season_context::refresh_game_context(&mut game);
        game
    }

    pub fn sync_user_manager_record(&mut self) {
        let user_manager_id = self.manager_id.clone();
        if let Some(existing) = self
            .managers
            .iter_mut()
            .find(|manager| manager.id == user_manager_id)
        {
            *existing = self.manager.clone();
        } else {
            self.managers.push(self.manager.clone());
        }
    }

    pub fn promote_legacy_league(&mut self) {
        if self.competitions.is_empty()
            && let Some(league) = self.league.clone()
        {
            self.competitions.push(league);
        }
        self.sync_legacy_league();
    }

    pub fn sync_legacy_league(&mut self) {
        // The legacy `league` field backs the home dashboard (next match, league
        // position, etc.), so it must mirror the competition the user's club
        // actually plays in — not just the first competition in the world.
        //
        // When there is nothing to sync from, leave the mirror alone rather than clearing it. A
        // save written before `competitions` existed has the legacy field as its only copy, and
        // `promote_legacy_league` fills `competitions` from it on load — so an empty vector here
        // means "no competitions to mirror", never "the user has no league". Clearing it cost the
        // delegate path its round summary, which reads the mirror.
        if let Some(mirrored) = self
            .user_competition_index()
            .map(|index| self.competitions[index].clone())
            .or_else(|| self.competitions.first().cloned())
        {
            self.league = Some(mirrored);
        }
    }

    /// Every competition the world is actually playing, legacy saves included.
    ///
    /// `competitions` is the modern home for them; a save old enough to predate
    /// it has one competition sitting in `league` and nothing in the list. Any
    /// pass over the world's fixtures owes both shapes the same answer.
    pub(crate) fn competitions_in_play(&self) -> &[League] {
        if self.competitions.is_empty() {
            self.league.as_slice()
        } else {
            &self.competitions
        }
    }

    /// Whether the user's club has a scheduled fixture on `date` in ANY of its
    /// competitions (league or cup). This is the source of truth for "is today a
    /// match day" — the legacy `league` mirror misses cups and isn't reliable
    /// while the turn loop swaps competitions through it.
    pub fn user_has_scheduled_match_on(&self, date: &str) -> bool {
        let Some(team_id) = self.manager.team_id.as_deref() else {
            return false;
        };
        self.competitions.iter().any(|competition| {
            competition.fixtures.iter().any(|fixture| {
                fixture.date == date
                    && fixture.status == FixtureStatus::Scheduled
                    && (fixture.home_team_id == team_id || fixture.away_team_id == team_id)
            })
        })
    }

    /// Index of the competition the user's club plays in, preferring its
    /// domestic league. `None` when unemployed or no competition lists the club.
    ///
    /// Shared with the transfer log so a record involving the user's club lands in the same
    /// competition `sync_legacy_league` mirrors, rather than one the mirror never shows.
    /// Whether the user's club takes part in `competition`. `false` when they manage nobody.
    fn user_club_takes_part_in(&self, competition: &League) -> bool {
        let Some(team_id) = self.manager.team_id.as_deref() else {
            return false;
        };
        competition
            .standings
            .iter()
            .any(|entry| entry.team_id == team_id)
            || competition.participant_ids.iter().any(|id| id == team_id)
    }

    pub(crate) fn user_competition_index(&self) -> Option<usize> {
        self.competitions
            .iter()
            .position(|competition| {
                competition.kind == CompetitionType::League
                    && self.user_club_takes_part_in(competition)
            })
            .or_else(|| {
                self.competitions
                    .iter()
                    .position(|competition| self.user_club_takes_part_in(competition))
            })
    }

    /// The user's domestic **league**, and only that: `None` when their club plays cup football
    /// only, which is a real state rather than an error.
    ///
    /// Distinct from [`Self::user_competition`], which falls back to *any* competition the club
    /// takes part in. That fallback is right for "which competition is this manager's" and wrong for
    /// anything needing a league table: a knockout cup has no table, and its "matchday" is a round
    /// number from a different sequence, so borrowing it produces a digest describing nothing.
    pub fn user_league(&self) -> Option<&League> {
        self.competitions.iter().find(|competition| {
            competition.kind == CompetitionType::League && self.user_club_takes_part_in(competition)
        })
    }

    /// The competition the user's club plays in, preferring its domestic league.
    ///
    /// Distinct from [`Self::primary_competition`], which is just the first
    /// competition in the world — in a multi-competition save those are rarely
    /// the same thing.
    pub fn user_competition(&self) -> Option<&League> {
        self.user_competition_index()
            .map(|index| &self.competitions[index])
    }

    /// Lists the competitions in the order a save store reads them back: `priority` ascending, then
    /// `season` descending, then `name` (`db::repositories::competition_repo::load_competitions`
    /// sorts by the same three keys). A world is built in the order its definitions came in, a
    /// reloaded one in this order, and the game's daily sweeps and the screens read "the first
    /// competition" of the list: a career that had not yet been through a save simulated and showed
    /// something different from the same career after one (its news, and which competition the
    /// standings widget took for the manager's), so the order is settled once, when a career begins.
    pub fn list_competitions_in_saved_order(&mut self) {
        self.competitions.sort_by(competition_saved_order);
    }

    pub fn primary_competition(&self) -> Option<&League> {
        self.competitions.first().or(self.league.as_ref())
    }

    /// Confederation/region id for a country code. Prefers the world's own
    /// data — a domestic competition's declared region — so data-defined
    /// confederations are respected at runtime, falling back to the built-in
    /// nation catalog for countries the world doesn't place itself.
    pub fn region_for_country(&self, country_code: &str) -> String {
        self.competitions
            .iter()
            .filter(|competition| competition.country_id.as_deref() == Some(country_code))
            .find_map(|competition| competition.region_id.clone())
            .unwrap_or_else(|| crate::nations::region_for_code(country_code).to_string())
    }

    /// A club's display name, or its id when no club has it — the fallback
    /// every inbox message, news item and result row wants, so a dangling id
    /// still says something rather than nothing.
    pub fn team_name_or_id(&self, team_id: &str) -> String {
        self.teams
            .iter()
            .find(|team| team.id == team_id)
            .map(|team| team.name.clone())
            .unwrap_or_else(|| team_id.to_string())
    }

    /// Whether a competition falls within the player's active simulation scope.
    /// Empty scope sets mean "everything is active" (the legacy, unscoped game),
    /// so this stays backward compatible with worlds that never set a scope.
    pub fn competition_in_active_scope(&self, competition: &League) -> bool {
        let competition_selected = self.active_competition_ids.is_empty()
            || self.active_competition_ids.contains(&competition.id);
        let region_selected = self.active_region_ids.is_empty()
            || competition
                .region_id
                .as_ref()
                .is_none_or(|region_id| self.active_region_ids.contains(region_id));
        competition_selected && region_selected
    }

    /// The set of team ids participating in an actively-simulated competition,
    /// or `None` when no scope is configured (every team is simulated in full).
    ///
    /// Used to keep expensive daily subsystems (e.g. the transfer market) to the
    /// teams the player actually follows; dormant clubs are handled by lighter,
    /// periodic approximations rather than the full daily pass.
    pub fn active_team_ids(&self) -> Option<HashSet<String>> {
        if self.active_competition_ids.is_empty() && self.active_region_ids.is_empty() {
            return None;
        }
        let mut ids = HashSet::new();
        for competition in &self.competitions {
            if self.competition_in_active_scope(competition) {
                for entry in &competition.standings {
                    ids.insert(entry.team_id.clone());
                }
            }
        }
        // The player's own club is always simulated in full.
        if let Some(team_id) = &self.manager.team_id {
            ids.insert(team_id.clone());
        }
        Some(ids)
    }

    pub fn primary_competition_mut(&mut self) -> Option<&mut League> {
        if self.competitions.is_empty()
            && let Some(league) = self.league.clone()
        {
            self.competitions.push(league);
        }
        self.competitions.first_mut()
    }

    pub fn competition_by_id(&self, competition_id: &str) -> Option<&League> {
        self.competitions
            .iter()
            .find(|competition| competition.id == competition_id)
    }

    pub fn competition_by_id_mut(&mut self, competition_id: &str) -> Option<&mut League> {
        self.competitions
            .iter_mut()
            .find(|competition| competition.id == competition_id)
    }
}

/// The order a save store lists competitions in; see [`Game::list_competitions_in_saved_order`].
fn competition_saved_order(a: &League, b: &League) -> std::cmp::Ordering {
    a.priority
        .cmp(&b.priority)
        .then_with(|| b.season.cmp(&a.season))
        .then_with(|| a.name.cmp(&b.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::GameClock;
    use chrono::{TimeZone, Utc};
    use domain::manager::Manager;

    fn game_with_only_a_legacy_league() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let manager = Manager::new(
            "mgr1".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        let mut game = Game::new(clock, manager, vec![], vec![], vec![], vec![]);
        game.competitions.clear();
        game.league = Some(League::new(
            "league1".to_string(),
            "Test League".to_string(),
            1,
            &["team1".to_string(), "team2".to_string()],
        ));
        game
    }

    /// Given competitions built in the order a world lists them (a cup and the continental
    ///       competition before the leagues, as an FM24 world does)
    /// When the game lists them in the saved order
    /// Then lower priority comes first, a later season before an earlier one, then by name.
    #[test]
    fn competitions_are_listed_by_priority_then_latest_season_then_name() {
        let mut game = game_with_competitions(vec![
            ("cup", 5, 2026),
            ("europe", 2, 2026),
            ("league-b", 1, 2026),
            ("league-a", 1, 2026),
            ("league-old", 1, 2025),
        ]);

        game.list_competitions_in_saved_order();

        let ids: Vec<&str> = game.competitions.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["league-a", "league-b", "league-old", "europe", "cup"]);
    }

    fn game_with_competitions(rows: Vec<(&str, u32, u32)>) -> Game {
        let mut game = Game::new(
            GameClock::new(Utc.with_ymd_and_hms(2026, 7, 1, 0, 0, 0).unwrap()),
            Manager::new(
                "m".into(),
                "A".into(),
                "B".into(),
                "1980-01-01".into(),
                "ENG".into(),
            ),
            vec![],
            vec![],
            vec![],
            vec![],
        );
        game.competitions = rows
            .into_iter()
            .map(|(id, priority, season)| League {
                id: id.to_string(),
                name: id.to_string(),
                priority,
                season,
                ..Default::default()
            })
            .collect();
        game
    }

    /// Given a game whose players each carry a value basis,
    /// When the copy for the screen is made,
    /// Then the copy has none (no screen reads it, and it would ride on every payload) and the game
    /// itself keeps every one: the wire copy is lighter, never the state.
    #[test]
    fn the_screens_copy_leaves_out_the_value_basis_and_the_game_keeps_it() {
        let mut game = game_with_only_a_legacy_league();
        let mut player = domain::player::Player::new(
            "p1".to_string(),
            "P".to_string(),
            "P One".to_string(),
            "2000-01-01".to_string(),
            "England".to_string(),
            domain::player::Position::Midfielder,
            crate::test_support::uniform_attributes(60),
        );
        crate::revaluation::anchor_value(
            &mut player,
            &game.value_scale,
            chrono::NaiveDate::from_ymd_opt(2025, 6, 15).unwrap(),
        );
        game.players.push(player);

        let wire = game.ui_clone();

        assert!(wire.players[0].value_basis.is_none());
        assert!(game.players[0].value_basis.is_some());
    }

    #[test]
    fn syncing_with_no_competitions_keeps_the_legacy_league() {
        // The shape of a save written before `competitions` existed: the legacy field is the only
        // copy of the user's league. `promote_legacy_league` fills the vector from it in the save
        // reader, so an empty vector here means "nothing to mirror", never "the user has no
        // league" — and this used to clear the field, destroying the only copy. It cost the
        // delegate path its round summary, which reads the mirror.
        let mut game = game_with_only_a_legacy_league();

        game.sync_legacy_league();

        assert_eq!(
            game.league.as_ref().map(|league| league.id.as_str()),
            Some("league1"),
            "syncing from an empty competition list must not erase the league it was mirroring"
        );
    }

    #[test]
    fn syncing_still_mirrors_the_users_competition_when_there_is_one() {
        let mut game = game_with_only_a_legacy_league();
        game.manager.hire("team3".to_string());
        let mut other = League::new(
            "league2".to_string(),
            "Their League".to_string(),
            1,
            &["team3".to_string(), "team4".to_string()],
        );
        other.participant_ids = vec!["team3".to_string(), "team4".to_string()];
        game.competitions = vec![other];

        game.sync_legacy_league();

        assert_eq!(
            game.league.as_ref().map(|league| league.id.as_str()),
            Some("league2"),
            "with a competition to mirror, the stale legacy copy is replaced"
        );
    }

    /// Given a career whose dressing room holds a memory
    /// When the copy for the screen is made
    /// Then the memory is left out, and named among the long memories every other copy leaves out.
    #[test]
    fn the_dressing_room_memory_stays_off_the_wire() {
        let mut game = game_with_only_a_legacy_league();
        game.dynamics.follow("team1");

        let screen = game.into_ui();

        assert!(screen.dynamics.club_id.is_empty());
        assert!(LONG_MEMORY_FIELDS.contains(&"dynamics"));
    }
}
