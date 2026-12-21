use crate::game::Game;
use crate::interactive_match::{InteractiveMatch, MatchProgress};
use crate::live_match_manager::LiveMatchSession;
use crate::spatial_runner::PreparedSpatialReplay;
use crate::transactions::TransactionLedger;
use domain::stats::StatsState;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

fn set_option<T>(mutex: &Mutex<Option<T>>, value: T) {
    let mut lock = mutex.lock().unwrap();
    *lock = Some(value);
}

fn clear_option<T>(mutex: &Mutex<Option<T>>) {
    let mut lock = mutex.lock().unwrap();
    *lock = None;
}

fn with_option<T, F, R>(mutex: &Mutex<Option<T>>, f: F) -> Option<R>
where
    F: FnOnce(&T) -> R,
{
    let lock = mutex.lock().unwrap();
    lock.as_ref().map(f)
}

fn with_option_mut<T, F, R>(mutex: &Mutex<Option<T>>, f: F) -> Option<R>
where
    F: FnOnce(&mut T) -> R,
{
    let mut lock = mutex.lock().unwrap();
    lock.as_mut().map(f)
}

fn take_option<T>(mutex: &Mutex<Option<T>>) -> Option<T> {
    let mut lock = mutex.lock().unwrap();
    lock.take()
}

fn cloned_option<T: Clone>(mutex: &Mutex<Option<T>>) -> Option<T> {
    let lock = mutex.lock().unwrap();
    lock.clone()
}

/// What a save file holds of the running career, as three values that are read together: the
/// career, the revision of its state and how far the interactive match (if any) had been played.
///
/// The close decision compares the live state with this marker under the locks that guard the
/// state, so "nothing happened since the last save" is a fact about the backend, never a belief
/// the screen holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SavedMarker {
    pub career_token: u64,
    pub state_revision: u64,
    pub match_progress: Option<MatchProgress>,
    /// Counts every change to the stats lines, which live beside the game and carry no revision of
    /// their own. A save reads it before it copies the stats, so a change that lands in between
    /// can only make the state look unsaved, never saved.
    pub stats_revision: u64,
    /// How far the career's days had got: lets "a day completed since the file was written" be told
    /// from "something was written", because a refused advance still advances the revision.
    pub day_progress: DayProgress,
}

/// The calendar day and the number of finished fixtures: the two things a completed day moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayProgress {
    pub days_from_ce: i32,
    pub finished_fixtures: u32,
}

impl DayProgress {
    pub fn of(game: &Game) -> Self {
        use chrono::Datelike;
        use domain::league::FixtureStatus;
        let finished = game
            .league
            .iter()
            .chain(game.competitions.iter())
            .flat_map(|league| league.fixtures.iter())
            .filter(|fixture| fixture.status == FixtureStatus::Completed)
            .count();
        Self {
            days_from_ce: game.clock.current_date.num_days_from_ce(),
            finished_fixtures: u32::try_from(finished).unwrap_or(u32::MAX),
        }
    }
}

/// The active session, behind mutexes.
///
/// The fields are private on purpose: the whole point of `get_game` /
/// `update_game` is that callers never hold a guard themselves, because a
/// `get` → mutate clone → `set` sequence loses updates when the GUI and an MCP
/// agent act concurrently. Handing out the `Mutex` would let a caller do
/// exactly that, or hold a lock across an `.await`.
pub struct StateManager {
    active_game: Mutex<Option<Game>>,
    active_stats: Mutex<Option<StatsState>>,
    live_match: Mutex<Option<LiveMatchSession>>,
    /// The M12 session being played interactively for the fixture the live session identifies.
    interactive_match: Mutex<Option<InteractiveMatch>>,
    /// A translation key to show once: a match saved in progress could not be resumed.
    restore_notice: Mutex<Option<String>>,
    spatial_replay: Mutex<Option<PreparedSpatialReplay>>,
    active_save_id: Mutex<Option<String>>,
    /// Last career token handed out (`next_career_token`); 0 is never issued.
    last_career_token: AtomicU64,
    /// Outcomes of recent commands that carried a request id (see `crate::transactions`).
    transactions: Mutex<TransactionLedger>,
    /// What the save file of the running career last held; a leaf lock, taken after the game and
    /// the match.
    saved_marker: Mutex<Option<SavedMarker>>,
    stats_revision: AtomicU64,
}

impl Default for StateManager {
    fn default() -> Self {
        Self::new()
    }
}

impl StateManager {
    pub fn new() -> Self {
        Self {
            active_game: Mutex::new(None),
            active_stats: Mutex::new(None),
            live_match: Mutex::new(None),
            interactive_match: Mutex::new(None),
            restore_notice: Mutex::new(None),
            spatial_replay: Mutex::new(None),
            active_save_id: Mutex::new(None),
            last_career_token: AtomicU64::new(0),
            transactions: Mutex::new(TransactionLedger::default()),
            saved_marker: Mutex::new(None),
            stats_revision: AtomicU64::new(0),
        }
    }

    /// Runs `f` on the transaction ledger. Always taken after the game lock, never before it.
    pub(crate) fn with_ledger<R>(&self, f: impl FnOnce(&mut TransactionLedger) -> R) -> R {
        // Poison-tolerant: the ledger only holds finished outcomes, so a panic elsewhere must not stop
        // every later transfer command from running.
        f(&mut self
            .transactions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()))
    }

    /// Installs `game`. The revision is assigned here, never taken from the argument: a clone that
    /// was read earlier carries an older number, and putting it back must not rewind the career.
    /// The same career continues its count (+1); a different one starts at 1.
    ///
    /// Returns the revision the installed game was given, so a caller that hands a copy to the screen
    /// stamps it with the number its install really had, not one a later writer has advanced.
    pub fn set_game(&self, mut game: Game) -> u64 {
        let mut installed = self.active_game.lock().unwrap();
        let career = game.career_token;
        let continuing = installed
            .as_ref()
            .filter(|current| current.career_token == career)
            .map(|current| current.state_revision);
        let revision = continuing.map_or(1, |revision| revision + 1);
        game.state_revision = revision;
        *installed = Some(game);
        // Request ids belong to the career they were sent in: installing another one (or a reload
        // of the same save, which gets a new token) starts an empty ledger. Replacing the game with
        // a newer state of the same career keeps it. Ledger after the game lock, as everywhere.
        if continuing.is_none() {
            self.with_ledger(|ledger| *ledger = TransactionLedger::for_career(career));
        }
        revision
    }

    pub fn get_game<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&Game) -> R,
    {
        with_option(&self.active_game, f)
    }

    /// Atomically read-modify-write the active game. The closure receives a mutable reference
    /// to the Game while the Mutex is held, preventing lost-update races between GUI and MCP.
    ///
    /// Revision rule: acquiring the write lock advances `Game::state_revision` by one *before* the
    /// closure runs, so a snapshot the closure takes (`ui_clone`) already carries the revision of the
    /// state it describes, and a closure that swaps the whole game cannot rewind it. A write that
    /// changes nothing still advances it; that is harmless, since only the order matters.
    pub fn update_game<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut Game) -> R,
    {
        self.write_game(f, |_| true)
    }

    /// [`Self::update_game`] for a change that may be refused or replayed: when `committed` says the
    /// closure's answer changed nothing, the revision is put back, so a refusal leaves the game
    /// exactly as it was (the guarantee transfer commands give and test byte for byte).
    pub fn update_game_when<F, R>(&self, f: F, committed: impl FnOnce(&R) -> bool) -> Option<R>
    where
        F: FnOnce(&mut Game) -> R,
    {
        self.write_game(f, committed)
    }

    fn write_game<F, R>(&self, f: F, committed: impl FnOnce(&R) -> bool) -> Option<R>
    where
        F: FnOnce(&mut Game) -> R,
    {
        let mut guard = self.active_game.lock().unwrap();
        guard.as_mut().map(|game| {
            let before = game.state_revision;
            let revision = before + 1;
            game.state_revision = revision;
            let result = f(game);
            game.state_revision = if committed(&result) { revision } else { before };
            result
        })
    }

    fn marker_with(&self, game: &Game, interactive: Option<&InteractiveMatch>) -> SavedMarker {
        SavedMarker {
            career_token: game.career_token,
            state_revision: game.state_revision,
            match_progress: interactive.map(InteractiveMatch::progress),
            stats_revision: self.stats_revision.load(Ordering::SeqCst),
            day_progress: DayProgress::of(game),
        }
    }

    /// The marker of `game` with the match progress the caller read in the SAME lock hold that
    /// encoded the checkpoint it is saving: a progress read in a second hold could be later than
    /// the file's, and the career would then look saved when the file is behind.
    pub fn marker_for(&self, game: &Game, match_progress: Option<MatchProgress>) -> SavedMarker {
        SavedMarker {
            career_token: game.career_token,
            state_revision: game.state_revision,
            match_progress,
            stats_revision: self.stats_revision.load(Ordering::SeqCst),
            day_progress: DayProgress::of(game),
        }
    }

    /// Records that the file now holds exactly `marker`. Called by the save, with the marker read
    /// in the same moment as the snapshot it wrote.
    pub fn note_saved(&self, marker: SavedMarker) {
        set_option(&self.saved_marker, marker);
    }

    /// Records that the file holds the career as it is installed right now: a career just created
    /// and written, or one just loaded.
    pub fn note_current_state_saved(&self) {
        let installed = self.active_game.lock().unwrap();
        let interactive = self.interactive_match.lock().unwrap();
        if let Some(game) = installed.as_ref() {
            self.note_saved(self.marker_with(game, interactive.as_ref()));
        }
    }

    /// Whether the running career, or the match in progress, has moved on since the file was
    /// written. False when there is no career. Decided under the game and match locks.
    pub fn has_unsaved_changes(&self) -> bool {
        let installed = self.active_game.lock().unwrap();
        let interactive = self.interactive_match.lock().unwrap();
        let Some(game) = installed.as_ref() else {
            return false;
        };
        let saved = cloned_option(&self.saved_marker);
        saved != Some(self.marker_with(game, interactive.as_ref()))
    }

    /// Whether a day has completed since the file was written (the date moved or a fixture
    /// finished). A write that completed no day, such as a refused advance, is not one. True when
    /// nothing is known to be saved; false when there is no career.
    pub fn day_completed_since_save(&self) -> bool {
        let installed = self.active_game.lock().unwrap();
        let Some(game) = installed.as_ref() else {
            return false;
        };
        cloned_option(&self.saved_marker).map(|saved| saved.day_progress)
            != Some(DayProgress::of(game))
    }

    /// [`Self::clear_game`] only if the file already holds the live career exactly (the career, its
    /// revision and the match's progress). The comparison and the clear happen under the game and
    /// match locks, so no write can land between them: the career that goes is the career that was
    /// saved. Returns whether it cleared.
    pub fn clear_game_if_saved(&self) -> bool {
        let saved = cloned_option(&self.saved_marker);
        self.clear_game_when(|live| saved == Some(*live))
    }

    /// [`Self::clear_game_if_saved`] against a marker the caller has just written.
    pub fn clear_game_if_marked(&self, written: &SavedMarker) -> bool {
        self.clear_game_when(|live| live == written)
    }

    fn clear_game_when(&self, accept: impl FnOnce(&SavedMarker) -> bool) -> bool {
        {
            let mut installed = self.active_game.lock().unwrap();
            let mut interactive = self.interactive_match.lock().unwrap();
            let Some(game) = installed.as_ref() else {
                return false;
            };
            if !accept(&self.marker_with(game, interactive.as_ref())) {
                return false;
            }
            *installed = None;
            *interactive = None;
        }
        self.clear_game();
        true
    }

    pub fn clear_game(&self) {
        // Request ids belong to the career they were sent in.
        self.with_ledger(|ledger| *ledger = TransactionLedger::default());
        clear_option(&self.active_game);
        clear_option(&self.active_stats);
        clear_option(&self.live_match);
        clear_option(&self.interactive_match);
        clear_option(&self.spatial_replay);
        clear_option(&self.saved_marker);
    }

    pub fn set_stats_state(&self, stats: StatsState) {
        self.stats_revision.fetch_add(1, Ordering::SeqCst);
        set_option(&self.active_stats, stats);
    }

    pub fn get_stats_state<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&StatsState) -> R,
    {
        with_option(&self.active_stats, f)
    }

    pub fn with_stats_state<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut StatsState) -> R,
    {
        self.stats_revision.fetch_add(1, Ordering::SeqCst);
        let result = with_option_mut(&self.active_stats, f);
        // Again after the change: a save that read the revision between the two bumps and the
        // change must not be able to call the changed state saved.
        self.stats_revision.fetch_add(1, Ordering::SeqCst);
        result
    }

    pub fn clear_stats_state(&self) {
        self.stats_revision.fetch_add(1, Ordering::SeqCst);
        clear_option(&self.active_stats);
    }

    pub fn append_stats_state(&self, stats: StatsState) {
        self.stats_revision.fetch_add(1, Ordering::SeqCst);
        let mut lock = self.active_stats.lock().unwrap();
        match lock.as_mut() {
            Some(current) => current.append(stats),
            None => *lock = Some(stats),
        }
    }

    /// A token naming one installed career, never repeated within this process and never 0 (the
    /// value a game that was never installed carries). A command that writes into the active game
    /// on behalf of a screen checks the token the screen was given against the game's own, inside
    /// the write, so a request sent for career A cannot land in career B.
    pub fn next_career_token(&self) -> u64 {
        self.last_career_token.fetch_add(1, Ordering::Relaxed) + 1
    }

    pub fn set_save_id(&self, id: String) {
        set_option(&self.active_save_id, id);
    }

    pub fn get_save_id(&self) -> Option<String> {
        cloned_option(&self.active_save_id)
    }

    pub fn clear_save_id(&self) {
        clear_option(&self.active_save_id);
    }

    pub fn set_live_match(&self, session: LiveMatchSession) {
        set_option(&self.live_match, session);
    }

    pub fn set_spatial_replay(&self, replay: PreparedSpatialReplay) {
        set_option(&self.spatial_replay, replay);
    }

    pub fn take_spatial_replay(&self) -> Option<PreparedSpatialReplay> {
        take_option(&self.spatial_replay)
    }

    pub fn set_restore_notice(&self, key: Option<String>) {
        *self
            .restore_notice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = key;
    }

    /// The notice, once: asking again returns nothing.
    pub fn take_restore_notice(&self) -> Option<String> {
        self.restore_notice
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take()
    }

    pub fn set_interactive_match(&self, interactive: InteractiveMatch) {
        set_option(&self.interactive_match, interactive);
    }

    pub fn take_interactive_match(&self) -> Option<InteractiveMatch> {
        take_option(&self.interactive_match)
    }

    /// Runs `f` on the interactive match while its slot is locked, so two callers can never
    /// advance or command the same session at once.
    pub fn with_interactive_match<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut InteractiveMatch) -> R,
    {
        with_option_mut(&self.interactive_match, f)
    }

    pub fn take_live_match(&self) -> Option<LiveMatchSession> {
        take_option(&self.live_match)
    }

    pub fn with_live_match<F, R>(&self, f: F) -> Option<R>
    where
        F: FnOnce(&mut LiveMatchSession) -> R,
    {
        with_option_mut(&self.live_match, f)
    }
}

#[cfg(test)]
mod tests {
    use super::StateManager;
    use crate::clock::GameClock;
    use crate::game::Game;
    use crate::live_match_manager::{self, MatchMode};
    use chrono::{TimeZone, Utc};
    use domain::league::{Fixture, FixtureCompetition, FixtureStatus, League, StandingEntry};
    use domain::manager::Manager;
    use domain::player::{Player, PlayerAttributes, Position};
    use domain::team::Team;

    fn default_attrs(pos: Position) -> PlayerAttributes {
        let group = pos.to_group_position();
        let is_gk = matches!(group, Position::Goalkeeper);
        let is_def = matches!(group, Position::Defender);
        let is_fwd = matches!(group, Position::Forward);

        PlayerAttributes {
            pace: 65,
            stamina: 65,
            strength: 65,
            agility: 65,
            passing: 65,
            shooting: if is_gk { 30 } else { 65 },
            tackling: if is_gk || is_fwd { 35 } else { 65 },
            dribbling: if is_gk { 30 } else { 65 },
            defending: if is_gk {
                30
            } else if is_def {
                75
            } else {
                55
            },
            positioning: 65,
            vision: 65,
            decisions: 65,
            composure: 65,
            aggression: 50,
            teamwork: 65,
            leadership: 50,
            handling: if is_gk { 75 } else { 20 },
            reflexes: if is_gk { 75 } else { 30 },
            aerial: 60,
        }
    }

    fn make_player(id: &str, name: &str, team_id: &str, position: Position) -> Player {
        let mut player = Player::new(
            id.to_string(),
            name.to_string(),
            format!("Full {}", name),
            "1995-01-01".to_string(),
            "GB".to_string(),
            position.clone(),
            default_attrs(position),
        );
        player.team_id = Some(team_id.to_string());
        player.morale = 70;
        player.condition = 90;
        player
    }

    fn make_team(id: &str, name: &str) -> Team {
        Team::new(
            id.to_string(),
            name.to_string(),
            name[..3].to_string(),
            "England".to_string(),
            "London".to_string(),
            "Stadium".to_string(),
            40_000,
        )
    }

    fn make_squad(team_id: &str) -> Vec<Player> {
        let mut players = Vec::new();

        for idx in 0..2 {
            players.push(make_player(
                &format!("{}_gk{}", team_id, idx),
                &format!("GK{}", idx),
                team_id,
                Position::Goalkeeper,
            ));
        }

        for idx in 0..7 {
            players.push(make_player(
                &format!("{}_def{}", team_id, idx),
                &format!("Def{}", idx),
                team_id,
                Position::Defender,
            ));
        }

        for idx in 0..7 {
            players.push(make_player(
                &format!("{}_mid{}", team_id, idx),
                &format!("Mid{}", idx),
                team_id,
                Position::Midfielder,
            ));
        }

        for idx in 0..6 {
            players.push(make_player(
                &format!("{}_fwd{}", team_id, idx),
                &format!("Fwd{}", idx),
                team_id,
                Position::Forward,
            ));
        }

        players
    }

    fn make_game_with_fixture() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "mgr1".to_string(),
            "Test".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("team1".to_string());

        let team1 = make_team("team1", "Test FC");
        let team2 = make_team("team2", "Rival FC");

        let mut players = make_squad("team1");
        players.extend(make_squad("team2"));

        let fixture = Fixture {
            id: "fix1".to_string(),
            matchday: 1,
            date: "2025-06-15".to_string(),
            home_team_id: "team1".to_string(),
            away_team_id: "team2".to_string(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Scheduled,
            result: None,
            ..Default::default()
        };

        let league = League {
            id: "league1".to_string(),
            name: "Test League".to_string(),
            season: 1,
            fixtures: vec![fixture],
            standings: vec![
                StandingEntry::new("team1".to_string()),
                StandingEntry::new("team2".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..Default::default()
        };

        let mut game = Game::new(clock, manager, vec![team1, team2], players, vec![], vec![]);
        game.league = Some(league);
        game
    }

    #[test]
    fn game_lifecycle_supports_set_get_and_clear() {
        let state = StateManager::new();
        assert_eq!(state.get_game(|game| game.teams.len()), None);

        state.set_game(make_game_with_fixture());

        assert_eq!(
            state.get_game(|game| game.manager.team_id.clone()),
            Some(Some("team1".to_string()))
        );

        state.clear_game();

        assert_eq!(state.get_game(|game| game.teams.len()), None);
    }

    /// Given a state that has issued career tokens
    /// When more are asked for
    /// Then each is new and none is 0, the value an uninstalled game carries.
    #[test]
    fn career_tokens_are_never_repeated_and_never_zero() {
        let state = StateManager::new();

        let tokens: Vec<u64> = (0..3).map(|_| state.next_career_token()).collect();

        assert_eq!(tokens, [1, 2, 3]);
    }

    #[test]
    fn save_id_lifecycle_supports_set_get_and_clear() {
        let state = StateManager::new();
        assert_eq!(state.get_save_id(), None);

        state.set_save_id("save-1".to_string());
        assert_eq!(state.get_save_id(), Some("save-1".to_string()));

        state.clear_save_id();
        assert_eq!(state.get_save_id(), None);
    }

    #[test]
    fn live_match_lifecycle_supports_mutation_and_take() {
        let state = StateManager::new();
        let game = make_game_with_fixture();
        let session =
            live_match_manager::create_live_match(&game, 0, MatchMode::Spectator, false).unwrap();

        assert!(state.take_live_match().is_none());

        state.set_live_match(session);

        let mode = state
            .with_live_match(|live_match| {
                live_match.mode = MatchMode::Instant;
                live_match.mode
            })
            .unwrap();
        assert_eq!(mode, MatchMode::Instant);

        let taken = state.take_live_match().unwrap();
        assert_eq!(taken.mode, MatchMode::Instant);
        assert!(state.take_live_match().is_none());
        assert!(state.with_live_match(|_| ()).is_none());
    }

    /// Given a live match, when a same-career writer replaces its updated clone,
    /// then the session remains available to continue and finish.
    #[test]
    fn updating_the_same_career_keeps_its_live_match() {
        let state = StateManager::new();
        let mut game = make_game_with_fixture();
        let session =
            live_match_manager::create_live_match(&game, 0, MatchMode::Spectator, false).unwrap();
        state.set_game(game.clone());
        state.set_live_match(session);
        game.teams[0].finance += 1234;
        state.set_game(game.clone());
        assert!(state.with_live_match(|_| ()).is_some());
        assert_eq!(
            state.get_game(|game| game.teams[0].finance),
            Some(game.teams[0].finance)
        );
    }

    /// Given a live match, when its career is cleared, then no transient session survives.
    #[test]
    fn clearing_the_game_discards_its_live_match() {
        let state = StateManager::new();
        let game = make_game_with_fixture();
        let session =
            live_match_manager::create_live_match(&game, 0, MatchMode::Spectator, false).unwrap();
        state.set_game(game);
        state.set_live_match(session);
        state.clear_game();
        assert!(state.with_live_match(|_| ()).is_none());
        assert!(state.get_game(|_| ()).is_none());
    }
    /// Given an installed career
    /// When it is written through `update_game` several times
    /// Then every write advances the revision by one, and a read does not.
    #[test]
    fn every_update_advances_the_revision_and_a_read_does_not() {
        let state = StateManager::new();
        state.set_game(make_game_with_fixture());
        let installed = state.get_game(|game| game.state_revision).unwrap();

        let seen_inside: Vec<u64> = (0..3)
            .map(|_| state.update_game(|game| game.state_revision).unwrap())
            .collect();
        let _ = state.get_game(|game| game.clone());

        assert_eq!(seen_inside, [installed + 1, installed + 2, installed + 3]);
        assert_eq!(
            state.get_game(|game| game.state_revision),
            Some(installed + 3)
        );
    }

    /// Given a game installed as a new career
    /// When it is read back
    /// Then its revision starts at 1; 0 is reserved for a game that was never installed.
    #[test]
    fn a_new_career_starts_at_revision_one() {
        let state = StateManager::new();
        let mut game = make_game_with_fixture();
        game.state_revision = 99;

        state.set_game(game);

        assert_eq!(state.get_game(|game| game.state_revision), Some(1));
    }

    /// Given a career that has moved to a high revision
    /// When an older clone of the same career is put back with `set_game`
    /// Then the revision still moves forward: replacing never rewinds it.
    #[test]
    fn replacing_the_same_career_with_an_older_clone_does_not_rewind_the_revision() {
        let state = StateManager::new();
        state.set_game(make_game_with_fixture());
        let stale_clone = state.get_game(|game| game.clone()).unwrap();
        for _ in 0..5 {
            state.update_game(|_| ());
        }
        let before = state.get_game(|game| game.state_revision).unwrap();

        state.set_game(stale_clone);

        assert_eq!(state.get_game(|game| game.state_revision), Some(before + 1));
    }

    /// Given a writer that swaps the whole game for another value inside `update_game`
    /// When the write ends
    /// Then the revision is the one this write was given, not the swapped-in game's.
    #[test]
    fn a_closure_that_replaces_the_game_cannot_rewind_the_revision() {
        let state = StateManager::new();
        state.set_game(make_game_with_fixture());
        state.update_game(|_| ());

        let stamped_inside = state
            .update_game(|game| {
                *game = make_game_with_fixture();
                game.state_revision
            })
            .unwrap();
        let after = state.get_game(|game| game.state_revision).unwrap();

        assert_eq!(
            stamped_inside, 0,
            "the swapped-in value shows it was replaced"
        );
        assert_eq!(after, 3);
    }

    /// Given a career at a high revision
    /// When another career is installed (a load, a new game)
    /// Then the new career has its own count from 1, and its token differs, so the two are never
    /// compared by revision.
    #[test]
    fn a_replacement_career_restarts_the_count_under_its_own_token() {
        let state = StateManager::new();
        let mut first = make_game_with_fixture();
        first.career_token = state.next_career_token();
        state.set_game(first);
        for _ in 0..10 {
            state.update_game(|_| ());
        }
        let first_token = state.get_game(|game| game.career_token).unwrap();

        let mut second = make_game_with_fixture();
        second.career_token = state.next_career_token();
        state.set_game(second);

        let (token, revision) = state
            .get_game(|game| (game.career_token, game.state_revision))
            .unwrap();
        assert!(token > first_token);
        assert_eq!(revision, 1);
    }
}
