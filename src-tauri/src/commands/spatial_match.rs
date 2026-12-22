use crate::{SaveManagerState, SAVE_MANAGER_UNAVAILABLE_ERROR};
use ofm_core::state::StateManager;
use ofm_core::{game::Game, spatial_runner};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, State};

use super::autosave::then_autosave;

#[derive(Serialize)]
pub struct SpatialMatchResponse {
    pub game: Game,
    pub home_goals: u8,
    pub away_goals: u8,
    pub events: Vec<engine::MatchEvent>,
    /// The home side's share of the ball in per cent, as the engine's report measured it. Without
    /// it the post-match page keeps the pre-match snapshot's 50/50 placeholder for every match.
    pub home_possession: f64,
}

impl SpatialMatchResponse {
    /// The answer for a finalised match: the career after it and the engine's own report.
    pub(crate) fn of(report: engine::MatchReport, game: Game) -> Self {
        Self {
            home_goals: report.home_goals,
            away_goals: report.away_goals,
            events: report.events,
            home_possession: report.home_possession,
            game,
        }
    }
}

#[derive(Serialize)]
pub struct SpatialReplayResponse {
    pub replay_json: String,
}

impl SpatialReplayResponse {
    /// The stored document in the shape the viewer draws (a tenth of its size). Text that is not a
    /// readable document is handed over as it is: the viewer validates it and says what is wrong.
    fn of(stored: &str) -> Self {
        Self {
            replay_json: ofm_core::replay_view::replay_for_viewing(stored)
                .unwrap_or_else(|| stored.to_string()),
        }
    }
}

fn selected_fixture(state: &StateManager) -> Result<(usize, String, String), String> {
    state
        .with_live_match(|session| {
            (
                session.fixture_index,
                session.competition_id.clone(),
                session.fixture_id.clone(),
            )
        })
        .ok_or("be.error.noActiveLiveMatch".to_string())
}

/// Stores the replay of a match the career has just finished, under the career's own save id.
///
/// The caller holds the save manager *and* the application gate (see `live_session`'s lock order),
/// so the save id read here is the career the match belongs to: no career switch, exit or close can
/// run between the finalisation and this write.
fn persist_replay(
    state: &StateManager,
    manager: Option<&mut db::save_manager::SaveManager>,
    competition_id: &str,
    fixture_id: &str,
    replay_json: &str,
) {
    let Some(save_id) = state.get_save_id() else {
        return;
    };
    let Some(manager) = manager else {
        log::warn!("M12 replay was not persisted: save manager unavailable");
        return;
    };
    if let Err(error) = manager.save_match_replay(&save_id, competition_id, fixture_id, replay_json)
    {
        log::warn!("M12 replay was not persisted for {competition_id}/{fixture_id}: {error}");
    }
}

/// Runs the already selected fixture with M12.
///
/// M12 and the contract projection run against a read-only game snapshot. The
/// active session is consumed only once a complete native report exists, so a
/// failed simulation leaves the player at the pre-match screen.
#[tauri::command]
pub fn simulate_spatial_match(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    save_manager: State<'_, Arc<SaveManagerState>>,
) -> Result<SpatialMatchResponse, String> {
    // The application-wide gate is released when the match is finalised; the automatic save takes it.
    let finished = simulate_spatial_match_gated(&state, &save_manager);
    then_autosave(&app, &state, &save_manager, finished)
}

pub(crate) fn simulate_spatial_match_gated(
    state: &Arc<StateManager>,
    save_manager: &Arc<SaveManagerState>,
) -> Result<SpatialMatchResponse, String> {
    // Lock order is the save manager, then the application-wide gate: the order every save, exit,
    // close and load already takes. The gate is held through M12's read-only execution and the
    // final write, so a second click, save, or ordinary live-match finish cannot consume the same
    // session between those two phases; the save manager is held with it so the replay is written
    // without ever waiting on a lock while holding the gate.
    let mut manager = save_manager.0.lock().ok();
    let _operation = crate::application::live_session::operation();
    let (fixture_index, competition_id, fixture_id) = selected_fixture(state)?;
    let prepared = state
        .get_game(|game| {
            spatial_runner::build_selected_fixture_replay(
                game,
                fixture_index,
                &competition_id,
                &fixture_id,
            )
        })
        .ok_or("be.error.noActiveGameSession")?
        .map_err(|error| error.translation_key())?;
    let finalized =
        crate::application::live_match::finish_spatial_match(state, prepared.report.clone())?;
    #[cfg(test)]
    seam::before_the_replay_is_written(state);
    persist_replay(
        state,
        manager.as_deref_mut(),
        &competition_id,
        &fixture_id,
        &prepared.replay_json,
    );
    Ok(SpatialMatchResponse::of(prepared.report, finalized.game))
}

/// Builds one deterministic M12 replay for the active fixture without applying it.
#[tauri::command]
pub async fn prepare_spatial_replay(
    state: State<'_, Arc<StateManager>>,
) -> Result<SpatialReplayResponse, String> {
    let state = state.inner().clone();
    // A whole match is played and encoded: off the main thread, which draws the window.
    super::time::run_off_thread(move || prepare_spatial_replay_internal(&state)).await
}

fn prepare_spatial_replay_internal(state: &StateManager) -> Result<SpatialReplayResponse, String> {
    let _operation = crate::application::live_session::operation();
    let (fixture_index, competition_id, fixture_id) = selected_fixture(state)?;
    let prepared = state
        .get_game(|game| {
            spatial_runner::build_selected_fixture_replay(
                game,
                fixture_index,
                &competition_id,
                &fixture_id,
            )
        })
        .ok_or("be.error.noActiveGameSession")?
        .map_err(|error| error.translation_key())?;
    let response = SpatialReplayResponse::of(&prepared.replay_json);
    state.set_spatial_replay(prepared);
    Ok(response)
}

/// Applies the exact replay prepared for the 2D viewer and stores it if possible.
#[tauri::command]
pub fn finish_spatial_replay(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    save_manager: State<'_, Arc<SaveManagerState>>,
) -> Result<SpatialMatchResponse, String> {
    let finished = finish_spatial_replay_gated(&state, &save_manager);
    then_autosave(&app, &state, &save_manager, finished)
}

pub(crate) fn finish_spatial_replay_gated(
    state: &Arc<StateManager>,
    save_manager: &Arc<SaveManagerState>,
) -> Result<SpatialMatchResponse, String> {
    // Same order as `simulate_spatial_match_gated`: save manager first, then the gate.
    let mut manager = save_manager.0.lock().ok();
    let _operation = crate::application::live_session::operation();
    let (_, competition_id, fixture_id) = selected_fixture(state)?;
    let prepared = state
        .take_spatial_replay()
        .ok_or("be.error.spatialReplay.notPrepared")?;
    let finalized = match crate::application::live_match::finish_spatial_match(
        state,
        prepared.report.clone(),
    ) {
        Ok(response) => response,
        Err(error) => {
            state.set_spatial_replay(prepared);
            return Err(error);
        }
    };
    #[cfg(test)]
    seam::before_the_replay_is_written(state);
    persist_replay(
        state,
        manager.as_deref_mut(),
        &competition_id,
        &fixture_id,
        &prepared.replay_json,
    );
    Ok(SpatialMatchResponse::of(prepared.report, finalized.game))
}

/// Retrieves a stored replay. Invalid JSON is returned for viewer validation, never re-simulated.
#[tauri::command]
pub async fn load_spatial_replay(
    state: State<'_, Arc<StateManager>>,
    save_manager: State<'_, Arc<SaveManagerState>>,
    competition_id: String,
    fixture_id: String,
) -> Result<Option<SpatialReplayResponse>, String> {
    let state = state.inner().clone();
    let saves = save_manager.inner().clone();
    // Reading and preparing tens of megabytes: off the main thread, which draws the window.
    super::time::run_off_thread(move || {
        load_spatial_replay_internal(&state, &saves, &competition_id, &fixture_id)
    })
    .await
}

fn load_spatial_replay_internal(
    state: &StateManager,
    save_manager: &SaveManagerState,
    competition_id: &str,
    fixture_id: &str,
) -> Result<Option<SpatialReplayResponse>, String> {
    let save_id = state.get_save_id().ok_or("be.error.noActiveSaveSession")?;
    // Read under the lock, prepared outside it: a save must not wait for the document's size.
    let stored = save_manager
        .0
        .lock()
        .map_err(|_| SAVE_MANAGER_UNAVAILABLE_ERROR.to_string())?
        .load_match_replay(&save_id, competition_id, fixture_id)?;
    Ok(stored.as_deref().map(SpatialReplayResponse::of))
}

/// The replays of the career on screen, for the calendar: one read for every match it lists.
#[derive(Debug, Serialize)]
pub struct ReplayAvailability {
    /// How many recordings a career keeps.
    pub limit: i64,
    pub replays: Vec<db::replay_repo::StoredReplay>,
}

#[tauri::command]
pub fn list_match_replays(
    state: State<'_, Arc<StateManager>>,
    save_manager: State<'_, Arc<SaveManagerState>>,
) -> Result<ReplayAvailability, String> {
    list_match_replays_internal(&state, &save_manager)
}

pub(crate) fn list_match_replays_internal(
    state: &StateManager,
    save_manager: &SaveManagerState,
) -> Result<ReplayAvailability, String> {
    let save_id = state.get_save_id().ok_or("be.error.noActiveSaveSession")?;
    let replays = save_manager
        .0
        .lock()
        .map_err(|_| SAVE_MANAGER_UNAVAILABLE_ERROR.to_string())?
        .list_match_replays(&save_id)?;
    Ok(ReplayAvailability {
        limit: db::replay_repo::REPLAYS_KEPT,
        replays,
    })
}

/// A pause at the one moment a finished match has been applied and its replay is not yet written:
/// where a save, an exit or an automatic save can meet the finalisation.
#[cfg(test)]
pub(crate) mod seam {
    use ofm_core::state::StateManager;
    use std::sync::Mutex;

    type Hook = Box<dyn Fn() + Send>;
    /// One hook per state, by address: tests run side by side.
    static HOOKS: Mutex<Vec<(usize, Hook)>> = Mutex::new(Vec::new());

    fn address(state: &StateManager) -> usize {
        std::ptr::from_ref(state) as usize
    }

    pub(crate) fn set_before_the_replay_is_written(state: &StateManager, hook: Hook) {
        let mut hooks = HOOKS.lock().unwrap_or_else(|e| e.into_inner());
        hooks.retain(|(at, _)| *at != address(state));
        hooks.push((address(state), hook));
    }

    pub(super) fn before_the_replay_is_written(state: &StateManager) {
        // The hook may block: take it out of the list first, so a blocked hook never holds the
        // list that other tests' hooks are looked up in.
        let hook = {
            let mut hooks = HOOKS.lock().unwrap_or_else(|e| e.into_inner());
            hooks
                .iter()
                .position(|(at, _)| *at == address(state))
                .map(|index| hooks.remove(index).1)
        };
        if let Some(hook) = hook {
            hook();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::persist_replay;
    use crate::application::live_match::{finish_spatial_match, start_live_match_with_identity};
    use chrono::{TimeZone, Utc};
    use db::save_manager::SaveManager;
    use domain::{
        league::{Fixture, FixtureCompetition, FixtureStatus, League, StandingEntry},
        manager::Manager,
        player::{Player, PlayerAttributes, Position},
        team::Team,
    };
    use ofm_core::{
        clock::GameClock,
        game::Game,
        spatial_match_projection::{
            project, ProjectionContext, ProjectionError, SpatialEndStatus, SpatialMatchResult,
            SpatialScore, SpatialTeamStats,
        },
        spatial_runner::build_selected_fixture_replay,
        state::StateManager,
    };
    use std::sync::Arc;
    use tempfile::TempDir;

    fn attributes(position: Position) -> PlayerAttributes {
        let goalkeeper = matches!(position, Position::Goalkeeper);
        PlayerAttributes {
            pace: 68,
            stamina: 72,
            strength: 67,
            agility: 69,
            passing: 70,
            shooting: if goalkeeper { 25 } else { 71 },
            tackling: if goalkeeper { 25 } else { 66 },
            dribbling: if goalkeeper { 25 } else { 69 },
            defending: if goalkeeper { 25 } else { 66 },
            positioning: 68,
            vision: 69,
            decisions: 70,
            composure: 71,
            aggression: 52,
            teamwork: 73,
            leadership: 60,
            handling: if goalkeeper { 78 } else { 20 },
            reflexes: if goalkeeper { 78 } else { 20 },
            aerial: 68,
        }
    }

    fn player(id: String, team_id: &str, position: Position) -> Player {
        let mut player = Player::new(
            id.clone(),
            id.clone(),
            id,
            "1995-01-01".into(),
            "England".into(),
            position.clone(),
            attributes(position),
        );
        player.team_id = Some(team_id.into());
        player.condition = 94;
        player.morale = 76;
        player.fitness = 88;
        player
    }

    fn squad(team_id: &str) -> Vec<Player> {
        let positions = [
            Position::Goalkeeper,
            Position::Defender,
            Position::Defender,
            Position::Defender,
            Position::Defender,
            Position::Midfielder,
            Position::Midfielder,
            Position::Midfielder,
            Position::Midfielder,
            Position::Forward,
            Position::Forward,
            Position::Goalkeeper,
            Position::Defender,
            Position::Midfielder,
            Position::Forward,
        ];
        positions
            .into_iter()
            .enumerate()
            .map(|(index, position)| player(format!("{team_id}-p{index}"), team_id, position))
            .collect()
    }

    fn team(id: &str, name: &str) -> Team {
        Team::new(
            id.into(),
            name.into(),
            id[..3].into(),
            "England".into(),
            "London".into(),
            "Test Ground".into(),
            25_000,
        )
    }

    pub(crate) fn game_with_spatial_fixture() -> Game {
        let mut manager = Manager::new(
            "manager".into(),
            "Test".into(),
            "Manager".into(),
            "1980-01-01".into(),
            "England".into(),
        );
        manager.hire("home".into());
        let home = team("home", "Home FC");
        let away = team("away", "Away FC");
        let fixture = Fixture {
            id: "fixture-m12-1".into(),
            competition_id: "competition-m12-1".into(),
            matchday: 1,
            date: "2025-06-15".into(),
            home_team_id: home.id.clone(),
            away_team_id: away.id.clone(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Scheduled,
            result: None,
            postponement: None,
        };
        let competition = League {
            id: "competition-m12-1".into(),
            name: "M12 Test League".into(),
            season: 1,
            fixtures: vec![fixture],
            standings: vec![
                StandingEntry::new(home.id.clone()),
                StandingEntry::new(away.id.clone()),
            ],
            ..League::default()
        };
        let mut players = squad(&home.id);
        players.extend(squad(&away.id));
        let mut game = Game::new(
            GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap()),
            manager,
            vec![home, away],
            players,
            vec![],
            vec![],
        );
        game.seed = 73_926;
        game.league = Some(competition.clone());
        game.competitions = vec![competition];
        game
    }

    fn prepare_session(state: &StateManager) {
        start_live_match_with_identity(
            state,
            0,
            "instant",
            false,
            Some("competition-m12-1"),
            Some("fixture-m12-1"),
        )
        .expect("production match start");
    }

    fn prepared_replay(state: &StateManager) -> ofm_core::spatial_runner::PreparedSpatialReplay {
        state
            .get_game(|game| {
                build_selected_fixture_replay(game, 0, "competition-m12-1", "fixture-m12-1")
            })
            .expect("active game")
            .expect("production M12 simulation and projection")
    }

    /// Given a prepared M12 replay for the 2D viewer,
    /// When its first frame is read,
    /// Then it is the kick-off at time zero: the ball dead on the centre spot, eleven players a
    /// side on the pitch (the bench flagged off it) and each side in its own half. This is the
    /// frame the "Watch simulation" screen opens on.
    #[test]
    fn a_prepared_replay_opens_on_a_proper_kickoff() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        prepare_session(&state);
        let prepared = prepared_replay(&state);
        let doc: serde_json::Value = serde_json::from_str(&prepared.replay_json).expect("replay");
        let first = &doc["frames"][0];
        assert_eq!(first["t_ms"], 0);
        assert_eq!(first["ball_in_play"], false);
        assert_eq!(
            (first["ball"]["x"].as_f64(), first["ball"]["y"].as_f64()),
            (Some(52.5), Some(34.0))
        );
        let on_pitch: Vec<(usize, f64)> = first["players"]
            .as_array()
            .expect("players")
            .iter()
            .enumerate()
            .filter(|(_, player)| player["on_pitch"] == true)
            .map(|(index, player)| (index, player["x"].as_f64().expect("x")))
            .collect();
        assert_eq!(on_pitch.len(), 22);
        // The roster lists the home squad first: the first squad's players belong to the home side.
        let roster = doc["roster"].as_array().expect("roster");
        let home_squad = roster
            .iter()
            .take_while(|id| id.as_str().is_some_and(|id| id.starts_with("home")))
            .count();
        let (home, away): (Vec<_>, Vec<_>) =
            on_pitch.iter().partition(|(index, _)| *index < home_squad);
        assert_eq!((home.len(), away.len()), (11, 11));
        assert!(home.iter().all(|(_, x)| *x <= 52.5));
        assert!(away.iter().all(|(_, x)| *x >= 52.5));
    }

    /// Given a match the real M12 engine played,
    /// When the command's answer is built from its report,
    /// Then the answer carries the possession the engine measured, as the IPC field the
    /// post-match page reads, instead of leaving the page on the pre-match 50/50.
    #[test]
    fn the_answer_carries_the_possession_the_engine_measured() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        prepare_session(&state);
        let report = prepared_replay(&state).report;
        let game = state.get_game(|game| game.clone()).expect("active game");

        let answer = super::SpatialMatchResponse::of(report.clone(), game);

        assert_eq!(answer.home_possession, report.home_possession);
        assert!(
            (0.0..=100.0).contains(&answer.home_possession) && answer.home_possession != 50.0,
            "a played match is not exactly 50/50: {}",
            answer.home_possession
        );
        let json = serde_json::to_value(&answer).expect("the answer serialises");
        assert_eq!(
            json["home_possession"].as_f64(),
            Some(report.home_possession)
        );
        assert_eq!(
            json["home_goals"].as_u64(),
            Some(u64::from(report.home_goals))
        );
    }

    /// Given a saved career in which one match has been recorded
    /// When the calendar asks which matches can be watched
    /// Then that match is named as kept, no other is, and without a career the request is refused.
    #[test]
    fn the_calendar_is_told_which_matches_have_a_replay() {
        let directory = TempDir::new().expect("temporary saves directory");
        let state = StateManager::new();
        let mut manager = SaveManager::init(directory.path()).expect("save manager");
        let save_id = manager
            .create_save(&game_with_spatial_fixture(), "Replays")
            .expect("create save");
        persist_replay(&state, Some(&mut manager), "cup", "too-early", "{}");
        state.set_save_id(save_id);
        persist_replay(&state, Some(&mut manager), "cup", "final", "{}");
        let manager = crate::SaveManagerState(std::sync::Mutex::new(manager));

        let listed = super::list_match_replays_internal(&state, &manager).expect("listed");

        assert_eq!(listed.limit, 5);
        assert_eq!(listed.replays.len(), 1);
        assert_eq!(listed.replays[0].fixture_id, "final");
        assert!(listed.replays[0].kept);
        assert_eq!(
            super::list_match_replays_internal(&StateManager::new(), &manager).unwrap_err(),
            "be.error.noActiveSaveSession"
        );
    }

    /// Given a complete saved career and an M12 report,
    /// when the official finalisation path writes the replay and the career is reloaded,
    /// then the fixture, score, standings, cumulative player statistics and exact replay survive.
    #[test]
    fn a_finalized_m12_match_and_replay_survive_a_fresh_sqlite_reload() {
        let directory = TempDir::new().expect("temporary saves directory");
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut manager = SaveManager::init(directory.path()).expect("save manager");
        let save_id = manager
            .create_save(&game, "M12 integration")
            .expect("create save");
        state.set_save_id(save_id.clone());
        state.set_game(game);
        prepare_session(&state);
        let prepared = prepared_replay(&state);
        let expected_report = prepared.report.clone();

        let finalized =
            finish_spatial_match(&state, prepared.report).expect("official finalisation");
        persist_replay(
            &state,
            Some(&mut manager),
            "competition-m12-1",
            "fixture-m12-1",
            &prepared.replay_json,
        );
        manager
            .save_game(&finalized.game, &save_id)
            .expect("save finalized career");
        drop(manager);

        let mut reader = SaveManager::init(directory.path()).expect("fresh save manager");
        let reloaded = reader
            .load_game(&save_id)
            .expect("load through SaveManager");
        let fixture = &reloaded.competitions[0].fixtures[0];
        let result = fixture.result.as_ref().expect("persisted match result");
        assert_eq!(fixture.status, FixtureStatus::Completed);
        assert_eq!(result.home_goals, expected_report.home_goals);
        assert_eq!(result.away_goals, expected_report.away_goals);
        assert_eq!(
            reloaded.competitions[0]
                .standings
                .iter()
                .map(|standing| standing.played)
                .sum::<u32>(),
            2,
            "both teams have one cumulative league appearance"
        );
        assert!(
            reloaded
                .players
                .iter()
                .any(|player| player.stats.appearances > 0),
            "the finalized report updated cumulative player statistics"
        );
        assert_eq!(
            reader
                .load_match_replay(&save_id, "competition-m12-1", "fixture-m12-1")
                .expect("load stored replay"),
            Some(prepared.replay_json),
            "loading a replay reads the stored M12 document instead of simulating a new match"
        );
    }

    /// Given an M12 report for a selected fixture,
    /// when finalisation is requested twice, then exactly one request completes the fixture and
    /// the other is rejected without a second standings or statistics mutation.
    #[test]
    fn m12_finalisation_is_single_use_and_rejects_a_second_request() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        prepare_session(&state);
        let prepared = prepared_replay(&state);

        finish_spatial_match(&state, prepared.report.clone()).expect("first finalisation");
        assert_eq!(
            finish_spatial_match(&state, prepared.report).unwrap_err(),
            "be.error.noActiveLiveMatch"
        );
        let game = state.get_game(Clone::clone).expect("active game");
        assert_eq!(
            game.competitions[0].fixtures[0].status,
            FixtureStatus::Completed
        );
        assert_eq!(game.competitions[0].standings[0].played, 1);
        assert_eq!(game.competitions[0].standings[1].played, 1);
    }

    /// Given a real M12 report but no live-match session,
    /// when finalisation is requested before its authoritative preconditions exist, then the
    /// request is rejected and the active career remains untouched.
    #[test]
    fn m12_finalisation_before_a_live_session_is_rejected_without_mutation() {
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let prepared =
            build_selected_fixture_replay(&game, 0, "competition-m12-1", "fixture-m12-1")
                .expect("production M12 report");
        state.set_game(game);
        let before = state.get_game(Clone::clone).expect("active game");

        assert_eq!(
            finish_spatial_match(&state, prepared.report).unwrap_err(),
            "be.error.noActiveLiveMatch"
        );
        let after = state.get_game(Clone::clone).expect("active game");
        assert_eq!(
            serde_json::to_value(&after).expect("serializable game"),
            serde_json::to_value(&before).expect("serializable game"),
            "precondition failure cannot change the career"
        );
    }

    /// Given an active fixture and an M12 result with the wrong match identity,
    /// when projection refuses that result before the official finaliser runs, then the live
    /// session and career stay available for a valid replay rather than being partially applied.
    #[test]
    fn a_projection_failure_preserves_the_unfinalized_live_session() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        prepare_session(&state);
        let before = state.get_game(Clone::clone).expect("active game");
        let invalid_result = SpatialMatchResult {
            schema_version: 1,
            match_id: "different-fixture".into(),
            home_team_id: "home".into(),
            away_team_id: "away".into(),
            score: SpatialScore::default(),
            end_status: SpatialEndStatus::RegulationComplete,
            events: vec![],
            home_stats: SpatialTeamStats {
                possession_pct: 50.0,
                ..Default::default()
            },
            away_stats: SpatialTeamStats {
                possession_pct: 50.0,
                ..Default::default()
            },
            player_stats: vec![],
        };
        let context = ProjectionContext {
            match_id: "fixture-m12-1".into(),
            home_team_id: "home".into(),
            away_team_id: "away".into(),
            home_player_ids: before
                .players
                .iter()
                .filter(|player| player.team_id.as_deref() == Some("home"))
                .map(|player| player.id.clone())
                .collect(),
            away_player_ids: before
                .players
                .iter()
                .filter(|player| player.team_id.as_deref() == Some("away"))
                .map(|player| player.id.clone())
                .collect(),
            positions: Default::default(),
        };

        assert!(matches!(
            project(&context, &invalid_result),
            Err(ProjectionError::MatchIdentityMismatch)
        ));
        assert!(state.with_live_match(|_| ()).is_some());
        assert_eq!(
            serde_json::to_value(state.get_game(Clone::clone).expect("active game"))
                .expect("serializable game"),
            serde_json::to_value(before).expect("serializable baseline"),
            "projection is pure and cannot partially finalize a career"
        );
    }

    /// Given a prepared M12 report whose fixture was completed by another writer,
    /// when the official finalisation path runs, then it refuses the stale fixture, restores the
    /// live session and does not add standings or player-stat mutations.
    #[test]
    fn a_stale_completed_fixture_leaves_no_partial_m12_finalisation() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        prepare_session(&state);
        let prepared = prepared_replay(&state);
        state.update_game(|game| {
            game.competitions[0].fixtures[0].status = FixtureStatus::Completed;
            game.league.as_mut().expect("legacy league").fixtures[0].status =
                FixtureStatus::Completed;
        });
        let before = state.get_game(Clone::clone).expect("active game");

        assert_eq!(
            finish_spatial_match(&state, prepared.report).unwrap_err(),
            "be.error.liveMatch.fixtureNotScheduled"
        );
        assert!(
            state.take_live_match().is_some(),
            "the pre-match session is restored"
        );
        let after = state.get_game(Clone::clone).expect("active game");
        assert_eq!(
            serde_json::to_value(&after.competitions).expect("serializable competitions"),
            serde_json::to_value(&before.competitions).expect("serializable competitions"),
            "a rejected finalisation has no partial competition mutation"
        );
        assert_eq!(
            after
                .players
                .iter()
                .map(|player| &player.stats)
                .collect::<Vec<_>>(),
            before
                .players
                .iter()
                .map(|player| &player.stats)
                .collect::<Vec<_>>(),
            "a rejected finalisation has no partial cumulative player statistics"
        );
    }

    /// Given two simultaneous M12 finalisation requests for one live session,
    /// when both reach the official finaliser, then one succeeds and the other is rejected.
    #[test]
    fn concurrent_m12_finalisation_consumes_one_live_session_once() {
        let state = Arc::new(StateManager::new());
        state.set_game(game_with_spatial_fixture());
        prepare_session(&state);
        let prepared = prepared_replay(&state);
        let first_state = Arc::clone(&state);
        let second_state = Arc::clone(&state);
        let first_report = prepared.report.clone();
        let second_report = prepared.report;

        let first = std::thread::spawn(move || finish_spatial_match(&first_state, first_report));
        let second = std::thread::spawn(move || finish_spatial_match(&second_state, second_report));
        let outcomes = [
            first.join().expect("first request thread"),
            second.join().expect("second request thread"),
        ];
        assert_eq!(outcomes.iter().filter(|outcome| outcome.is_ok()).count(), 1);
        assert_eq!(
            outcomes.iter().filter(|outcome| outcome.is_err()).count(),
            1
        );
        let game = state.get_game(Clone::clone).expect("active game");
        assert_eq!(game.competitions[0].standings[0].played, 1);
        assert_eq!(game.competitions[0].standings[1].played, 1);
    }

    /// Given an older save with no replay row and a replay row containing invalid JSON,
    /// when a fresh SaveManager reads them, then absence stays absent and corrupt bytes are
    /// returned unchanged for viewer validation rather than triggering a new simulation.
    #[test]
    fn old_and_corrupt_replays_are_loaded_without_simulation() {
        let directory = TempDir::new().expect("temporary saves directory");
        let game = game_with_spatial_fixture();
        let mut writer = SaveManager::init(directory.path()).expect("save manager");
        let save_id = writer
            .create_save(&game, "Replay compatibility")
            .expect("create save");
        assert_eq!(
            writer
                .load_match_replay(&save_id, "competition-m12-1", "fixture-m12-1")
                .expect("read old save without replay"),
            None
        );
        writer
            .save_match_replay(&save_id, "competition-m12-1", "fixture-m12-1", "{bad")
            .expect("persist corrupt test document");
        drop(writer);

        let mut reader = SaveManager::init(directory.path()).expect("fresh save manager");
        assert_eq!(
            reader
                .load_match_replay(&save_id, "competition-m12-1", "fixture-m12-1")
                .expect("load corrupt replay bytes"),
            Some("{bad".into())
        );
    }

    /// Given a career with a saved replay,
    /// when a replay write targets an unknown save id, then the write failure leaves the known
    /// replay byte-for-byte intact instead of partially replacing a document.
    #[test]
    fn a_failed_replay_write_leaves_existing_sqlite_data_unchanged() {
        let directory = TempDir::new().expect("temporary saves directory");
        let game = game_with_spatial_fixture();
        let mut manager = SaveManager::init(directory.path()).expect("save manager");
        let save_id = manager
            .create_save(&game, "Replay write failure")
            .expect("create save");
        manager
            .save_match_replay(&save_id, "competition-m12-1", "fixture-m12-1", "good")
            .expect("save baseline replay");

        let error = manager
            .save_match_replay("not-a-save", "competition-m12-1", "fixture-m12-1", "bad")
            .expect_err("unknown save write must fail");
        assert!(error.starts_with("be.error.saveNotFound"));
        assert_eq!(
            manager
                .load_match_replay(&save_id, "competition-m12-1", "fixture-m12-1")
                .expect("read baseline replay"),
            Some("good".into())
        );
    }
}
