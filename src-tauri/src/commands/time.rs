use log::info;
use std::sync::Arc;
use tauri::{AppHandle, State};

use super::autosave::encoded_with_autosave;
use crate::SaveManagerState;

pub use crate::application::time_advancement::AdvanceTimeWithModeResponse;
use crate::application::time_advancement::{advance_time_with_blocker_policy, BlockerPolicy};
use crate::application::time_blockers::compute_blocking_actions as compute_blocking_actions_service;
use ofm_core::advance_results::collect_advance_results;
use ofm_core::game::Game;
use ofm_core::state::StateManager;

/// The answer of the multi-day and one-day commands: the action that ended the call, the screen's
/// copy of the game, and what the call played. A typed struct, not `serde_json::json!`, because a
/// JSON value built from the game is a second copy of 28 MB (RC31.1 `perf_baseline`
/// `one_day_breakdown_ms`: `Game` to bytes 20 ms against `Game` to value 53 ms plus value to bytes
/// 26 ms, of a 224 ms day). The wire shape is exactly the old object's.
#[derive(Debug, serde::Serialize)]
pub struct DayResponse {
    pub action: String,
    pub game: Game,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blockers: Option<Vec<serde_json::Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub days_skipped: Option<u32>,
    pub results: Vec<ofm_core::advance_results::AdvanceMatchResult>,
}

impl DayResponse {
    fn new(action: &str, game: Game) -> Self {
        Self {
            action: action.to_string(),
            game,
            date: None,
            blockers: None,
            days_skipped: None,
            results: Vec::new(),
        }
    }
    fn on(mut self, date: &str) -> Self {
        self.date = Some(date.to_string());
        self
    }
    fn blocked_by(mut self, blockers: Vec<serde_json::Value>) -> Self {
        self.blockers = Some(blockers);
        self
    }
    fn after_days(mut self, days: u32) -> Self {
        self.days_skipped = Some(days);
        self
    }
    fn with_results(mut self, results: Vec<ofm_core::advance_results::AdvanceMatchResult>) -> Self {
        self.results = results;
        self
    }
    /// The object as a JSON value, for callers (MCP tools, tests) that read it by key.
    #[cfg(test)]
    pub fn into_value(self) -> Result<serde_json::Value, String> {
        serde_json::to_value(self).map_err(|err| format!("be.error.serializeFailed: {err}"))
    }
}

pub fn advance_time_internal(state: &StateManager) -> Result<Game, String> {
    let _operation = crate::application::live_session::idle_operation(state)?;
    crate::platform::keep_simulation_awake();
    // Process the day in place (no upfront clone of the whole world) and clone
    // only once for the response. Captures are appended after the game lock is
    // released to avoid holding two state locks at once.
    let mut captures = Vec::new();
    let advanced = state
        .update_game(|game| {
            info!(
                "[cmd] advance_time: date={}",
                game.clock.current_date.format("%Y-%m-%d")
            );
            ofm_core::turn::process_day_with_capture(game, &mut |capture| {
                captures.push(capture);
            });
            game.ui_clone()
        })
        .ok_or("be.error.noActiveGameSession".to_string())?;

    for capture in captures {
        state.append_stats_state(capture);
    }

    Ok(advanced)
}

/// `advance_time_with_mode` for the Dashboard: stops on unresolved blockers unless `ignore_blockers`
/// carries the manager's explicit "Continue anyway".
pub fn advance_time_with_blockers_internal(
    state: &StateManager,
    mode: &str,
    ignore_blockers: bool,
) -> Result<AdvanceTimeWithModeResponse, String> {
    let policy = if ignore_blockers {
        BlockerPolicy::Skip
    } else {
        BlockerPolicy::Enforce
    };
    advance_time_with_blocker_policy(state, mode, policy)
}

/// Advance time with a specific match mode.
/// mode: "live" | "spectator" | "delegate" | "instant"
/// If mode is "live" or "spectator" and there's a user match today,
/// it sets up the live match session instead of auto-simulating.
///
/// Runs on a blocking worker so the day's simulation never freezes the webview.
#[tauri::command]
pub async fn advance_time_with_mode(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    saves: State<'_, Arc<SaveManagerState>>,
    mode: String,
    ignore_blockers: Option<bool>,
) -> Result<tauri::ipc::Response, String> {
    let state = state.inner().clone();
    let saves = saves.inner().clone();
    run_off_thread(move || {
        let advanced =
            advance_time_with_blockers_internal(&state, &mode, ignore_blockers.unwrap_or(false));
        encoded_with_autosave(&app, &state, &saves, advanced)
    })
    .await
}

#[tauri::command]
pub async fn advance_time(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    saves: State<'_, Arc<SaveManagerState>>,
) -> Result<tauri::ipc::Response, String> {
    let state = state.inner().clone();
    let saves = saves.inner().clone();
    run_off_thread(move || {
        let advanced = advance_time_internal(&state);
        encoded_with_autosave(&app, &state, &saves, advanced)
    })
    .await
}

/// Run blocking simulation work on Tauri's blocking thread pool so the webview
/// (main) thread stays responsive while a turn is processed.
pub(super) async fn run_off_thread<T, F>(work: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| format!("be.error.taskJoinFailed: {err}"))?
}

pub fn compute_blocking_actions(game: &Game) -> Vec<serde_json::Value> {
    compute_blocking_actions_service(game)
}

#[tauri::command]
pub fn check_blocking_actions(
    state: State<'_, Arc<StateManager>>,
) -> Result<serde_json::Value, String> {
    log::debug!("[cmd] check_blocking_actions");
    // Read in place: this runs before every day, and copying the world to ask about it cost more
    // than the question.
    let (date, blockers) = state
        .get_game(|game| (game.clock.current_date, compute_blocking_actions(game)))
        .ok_or("be.error.noActiveGameSession")?;
    info!(
        "[cmd] check_blocking_actions: date={}, blocker_count={}",
        date.format("%Y-%m-%d"),
        blockers.len()
    );
    Ok(serde_json::json!(blockers))
}

#[tauri::command]
pub async fn skip_to_match_day(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    saves: State<'_, Arc<SaveManagerState>>,
    ignore_blockers: Option<bool>,
) -> Result<tauri::ipc::Response, String> {
    let state = state.inner().clone();
    let saves = saves.inner().clone();
    run_off_thread(move || {
        let skipped = skip_to_match_day_response(&state, ignore_blockers.unwrap_or(false));
        encoded_with_autosave(&app, &state, &saves, skipped)
    })
    .await
}

/// `ignore_blockers` is the manager's "Continue anyway": without it, blockers already standing
/// stop the skip before its first day is played.
#[cfg(test)]
pub fn skip_to_match_day_internal(
    state: &StateManager,
    ignore_blockers: bool,
) -> Result<serde_json::Value, String> {
    skip_to_match_day_response(state, ignore_blockers)?.into_value()
}

/// [`skip_to_match_day_internal`] as the typed answer the Tauri command sends.
pub fn skip_to_match_day_response(
    state: &StateManager,
    ignore_blockers: bool,
) -> Result<DayResponse, String> {
    let _operation = crate::application::live_session::idle_operation(state)?;
    crate::platform::keep_simulation_awake();
    info!("[cmd] skip_to_match_day");
    // Precondition: manager must be employed at entry — guarantees that any later
    // `team_id.is_none()` inside the loop is a real firing transition, not a stale state.
    // Clock date before any processing — every match dated on/after this was
    // played during the skip, which is what the results recap shows.
    let (user_team_id, start_date) = state
        .get_game(|g| {
            (
                g.manager.team_id.clone(),
                g.clock.current_date.format("%Y-%m-%d").to_string(),
            )
        })
        .ok_or("be.error.noActiveGameSession")?;
    let user_team_id = user_team_id.ok_or("be.error.noTeamAssigned")?;
    info!(
        "[cmd] skip_to_match_day: start_date={}, user_team_id={}",
        start_date, user_team_id
    );
    if !ignore_blockers {
        // Not "checked after each day": a blocker already standing must stop the skip before the
        // first day is played, whatever the caller did or did not check first.
        let standing = state
            .get_game(|game| {
                if game.user_has_scheduled_match_on(&start_date) {
                    Vec::new()
                } else {
                    compute_blocking_actions(game)
                }
            })
            .ok_or("be.error.noActiveGameSession")?;
        if !standing.is_empty() {
            let game = state
                .get_game(|game| game.ui_clone())
                .ok_or("be.error.noActiveGameSession")?;
            return Ok(DayResponse::new("blocked", game)
                .blocked_by(standing)
                .after_days(0));
        }
    }

    // One day per update_game call: each day is processed and persisted
    // atomically under the game lock, so concurrent GUI/MCP writes between
    // days are seen by the next iteration instead of being clobbered by a
    // single stale whole-loop clone — while never holding the lock for the
    // entire (up to 60-day) skip.
    let mut days_skipped = 0u32;
    // What ended the run, by the `action` the response names it with.
    let action = loop {
        let mut captures = Vec::new();
        let step = state
            .update_game(|game| {
                if let Some(stop) = stop_before_the_day(game, days_skipped) {
                    return Step::Stopped(stop);
                }
                ofm_core::turn::process_day_with_capture(game, &mut |capture| {
                    captures.push(capture);
                });
                // The function errors out above when the manager starts unemployed, so a missing
                // club here can only be a real employed → unemployed transition.
                match stop_after_the_day(game, &start_date, days_skipped + 1) {
                    Some(response) => Step::Terminal(Box::new(response)),
                    None => Step::Advanced,
                }
            })
            .ok_or("be.error.noActiveGameSession")?;
        for capture in captures {
            state.append_stats_state(capture);
        }

        match step {
            Step::Stopped(stop) => break stop.action(),
            Step::Terminal(response) => return Ok(*response),
            // Skipping to a match day never raises one; the arm keeps the match exhaustive.
            Step::AdvancedThenStop => {
                days_skipped += 1;
                break Stop::MatchDay.action();
            }
            Step::Advanced => days_skipped += 1,
        }
    };
    end_of_run_response(
        state,
        "skip_to_match_day",
        action,
        days_skipped,
        &start_date,
    )
}

/// How a multi-day run's one day ended, inside the game lock.
enum Step {
    /// The run ends before this day is played.
    Stopped(Stop),
    /// The run ends here with this response (fired / blocked).
    Terminal(Box<DayResponse>),
    /// The day was processed and it raised something to show: the run ends after it.
    /// (Only "continue to the next event" stops for attention.)
    AdvancedThenStop,
    /// Quiet day processed; keep going.
    Advanced,
}

/// Why a run stopped before playing a day.
#[derive(Debug, Clone, Copy)]
enum Stop {
    /// The user's match day: it is played interactively, never auto-simulated.
    MatchDay,
    /// The player's own season is over: the rollover is theirs to start.
    SeasonComplete,
    /// The run used its days without reaching anything.
    DayLimit,
}

impl Stop {
    /// The `action` a response names it with. Only a match day is an "arrival".
    fn action(self) -> &'static str {
        match self {
            Self::MatchDay => "arrived",
            Self::SeasonComplete => "season_complete",
            Self::DayLimit => "day_limit",
        }
    }
}

/// What ends a run before the next day is played, in this order: the user's match (across all
/// their competitions, the source of truth, not the legacy `league` mirror, which misses cups),
/// then a finished season, then the cap. The match comes first so one on the last allowed day is a
/// match day, not the cap.
fn stop_before_the_day(game: &Game, days_skipped: u32) -> Option<Stop> {
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    if game.user_has_scheduled_match_on(&today) {
        info!("[cmd] multi-day run: match_day={today}, days_skipped={days_skipped}");
        Some(Stop::MatchDay)
    } else if ofm_core::end_of_season::is_season_complete(game) {
        Some(Stop::SeasonComplete)
    } else if days_skipped >= MAX_DAYS_PER_RUN {
        Some(Stop::DayLimit)
    } else {
        None
    }
}

/// What the day just processed ends a run with, if anything: the manager lost their post, or an
/// action-required blocker arose. `days_played` counts that day.
fn stop_after_the_day(game: &Game, start_date: &str, days_played: u32) -> Option<DayResponse> {
    if game.manager.team_id.is_none() {
        info!("[cmd] multi-day run: manager fired after {days_played} days");
        return Some(
            DayResponse::new("fired", game.ui_clone())
                .after_days(days_played)
                .with_results(collect_advance_results(game, start_date)),
        );
    }
    let blockers = compute_blocking_actions(game);
    if blockers.is_empty() {
        return None;
    }
    info!(
        "[cmd] multi-day run: blocked_after_days={days_played}, date={}, blocker_count={}",
        game.clock.current_date.format("%Y-%m-%d"),
        blockers.len()
    );
    Some(
        DayResponse::new("blocked", game.ui_clone())
            .blocked_by(blockers)
            .after_days(days_played)
            .with_results(collect_advance_results(game, start_date)),
    )
}

/// The answer to a run that ended by a [`Stop`] or by an attention event: the screen's copy of the
/// game, as every other response of these commands and of `advance_time` carries.
fn end_of_run_response(
    state: &StateManager,
    command: &str,
    action: &str,
    days_skipped: u32,
    start_date: &str,
) -> Result<DayResponse, String> {
    let game = state
        .get_game(|g| g.ui_clone())
        .ok_or("be.error.noActiveGameSession")?;
    info!(
        "[cmd] {command}: {action} after_days={days_skipped}, final_date={}",
        game.clock.current_date.format("%Y-%m-%d")
    );
    let results = collect_advance_results(&game, start_date);
    Ok(DayResponse::new(action, game)
        .after_days(days_skipped)
        .with_results(results))
}

/// Days one multi-day run may play before it hands control back.
const MAX_DAYS_PER_RUN: u32 = 60;

/// Advance exactly one day, surfacing what happened so the frontend can build a
/// per-day digest feed instead of a silent batch spinner.
///
/// Stop conditions are checked **before** advancing so the user can never
/// auto-simulate their own match or skip past an unresolved blocker:
///   - `match_day`  — user has a scheduled fixture today; game state unchanged
///   - `blocked`    — action-required blocker exists; game state unchanged
///   - `season_complete` — the player's season is over; nothing is played
///   - `fired`      — manager was dismissed during today's processing
///   - `advanced`   — quiet day processed successfully; game state updated
///
/// `ignore_blockers` is the manager's "continue anyway" on the blockers just shown: today is
/// played without asking again, and the contract warnings among them are recorded as dealt with,
/// so the same warning does not stop every following day. It is not a standing permission:
/// tomorrow's blockers are checked as usual.
#[cfg(test)]
pub fn advance_one_day_internal(
    state: &StateManager,
    ignore_blockers: bool,
) -> Result<serde_json::Value, String> {
    advance_one_day_response(state, ignore_blockers)?.into_value()
}

/// [`advance_one_day_internal`] as the typed answer the Tauri command sends.
pub fn advance_one_day_response(
    state: &StateManager,
    ignore_blockers: bool,
) -> Result<DayResponse, String> {
    let _operation = crate::application::live_session::idle_operation(state)?;
    // The whole check-process-respond sequence runs under the game lock
    // (update_game) so a concurrent GUI/MCP write is never clobbered by a
    // stale clone written back afterwards.
    let mut captures = Vec::new();
    let response = state
        .update_game(|game| {
            let today = game.clock.current_date.format("%Y-%m-%d").to_string();
            info!("[cmd] advance_one_day: date={}", today);

            if game.user_has_scheduled_match_on(&today) {
                info!("[cmd] advance_one_day: match_day={}", today);
                return DayResponse::new("match_day", game.ui_clone()).on(&today);
            }

            // A completed season is the player's to close; a run in progress must not play past it.
            if ofm_core::end_of_season::is_season_complete(game) {
                info!("[cmd] advance_one_day: season_complete date={}", today);
                return DayResponse::new("season_complete", game.ui_clone()).on(&today);
            }

            if ignore_blockers {
                let acknowledged = ofm_core::contracts::acknowledge_user_team_contract_warnings(game);
                info!("[cmd] advance_one_day: continuing past blockers, {acknowledged} contract warning(s) dealt with");
            }
            let blockers = if ignore_blockers {
                Vec::new()
            } else {
                compute_blocking_actions(game)
            };
            if !blockers.is_empty() {
                info!(
                    "[cmd] advance_one_day: blocked date={} count={}",
                    today,
                    blockers.len()
                );
                return DayResponse::new("blocked", game.ui_clone())
                    .on(&today)
                    .blocked_by(blockers);
            }

            // Unlike the multi-day handlers there is no employment guard at
            // entry — this is the unemployed manager's only way to advance
            // time — so "fired" must mean a transition during today's
            // processing, not a dismissal from an earlier day.
            let was_employed = game.manager.team_id.is_some();
            ofm_core::turn::process_day_with_capture(game, &mut |capture| {
                captures.push(capture);
            });

            if was_employed && game.manager.team_id.is_none() {
                info!("[cmd] advance_one_day: manager fired on date={}", today);
                let results = collect_advance_results(game, &today);
                return DayResponse::new("fired", game.ui_clone())
                    .on(&today)
                    .with_results(results);
            }

            let results = collect_advance_results(game, &today);
            info!(
                "[cmd] advance_one_day: advanced from={} to={}",
                today,
                game.clock.current_date.format("%Y-%m-%d")
            );
            DayResponse::new("advanced", game.ui_clone())
                .on(&today)
                .with_results(results)
        })
        .ok_or("be.error.noActiveGameSession")?;
    for capture in captures {
        state.append_stats_state(capture);
    }
    Ok(response)
}

#[tauri::command]
pub async fn advance_one_day(
    app: AppHandle,
    state: State<'_, Arc<StateManager>>,
    saves: State<'_, Arc<SaveManagerState>>,
    ignore_blockers: Option<bool>,
) -> Result<tauri::ipc::Response, String> {
    let state = state.inner().clone();
    let saves = saves.inner().clone();
    run_off_thread(move || {
        let advanced = advance_one_day_response(&state, ignore_blockers.unwrap_or(false));
        encoded_with_autosave(&app, &state, &saves, advanced)
    })
    .await
}

/// The manager chose to carry on past the contract warnings showing: they are dealt with until
/// the player's contract reaches its next stage. Returns how many players that covered.
pub fn acknowledge_contract_warnings_internal(state: &StateManager) -> Result<usize, String> {
    state
        .update_game(ofm_core::contracts::acknowledge_user_team_contract_warnings)
        .ok_or_else(|| "be.error.noActiveGameSession".to_string())
}

#[tauri::command]
pub async fn acknowledge_contract_warnings(
    state: State<'_, Arc<StateManager>>,
) -> Result<usize, String> {
    acknowledge_contract_warnings_internal(&state)
}

fn count_high_priority_messages(game: &Game) -> usize {
    game.messages
        .iter()
        .filter(|message| message.priority == domain::message::MessagePriority::High)
        .count()
}

/// Whether the day just processed produced something the user should pause on:
/// a transfer deadline, the window opening, or a fresh high-priority inbox item.
/// (Match days and blockers are handled separately in the loop.)
fn continue_reached_attention_event(
    transfer_status: &domain::season::TransferWindowStatus,
    opens_on: Option<&str>,
    today: &str,
    high_priority_before: usize,
    high_priority_after: usize,
) -> bool {
    *transfer_status == domain::season::TransferWindowStatus::DeadlineDay
        || opens_on == Some(today)
        || high_priority_after > high_priority_before
}

#[tauri::command]
pub async fn advance_to_next_event(
    state: State<'_, Arc<StateManager>>,
) -> Result<DayResponse, String> {
    let state = state.inner().clone();
    run_off_thread(move || advance_to_next_event_response(&state)).await
}

/// Roll the clock forward day by day until the next thing the user should see:
/// their next match, an action-required blocker, a transfer deadline / window
/// opening, or a new high-priority inbox item. A run ends at the cap of 60 days as `day_limit`,
/// and at a finished season as `season_complete`, rather than as an arrival. Mirrors
/// `skip_to_match_day` but with the broader stop conditions of an opt-in
/// "smart Continue".
#[cfg(test)]
pub fn advance_to_next_event_internal(state: &StateManager) -> Result<serde_json::Value, String> {
    advance_to_next_event_response(state)?.into_value()
}

/// [`advance_to_next_event_internal`] as the typed answer the Tauri command sends.
pub fn advance_to_next_event_response(state: &StateManager) -> Result<DayResponse, String> {
    let _operation = crate::application::live_session::idle_operation(state)?;
    info!("[cmd] advance_to_next_event");
    // Require an employed manager at entry so a later `team_id.is_none()` in the
    // loop is a genuine firing transition.
    let (user_team_id, start_date) = state
        .get_game(|g| {
            (
                g.manager.team_id.clone(),
                g.clock.current_date.format("%Y-%m-%d").to_string(),
            )
        })
        .ok_or("be.error.noActiveGameSession")?;
    let _user_team_id = user_team_id.ok_or("be.error.noTeamAssigned")?;

    // Per-day atomic steps under the game lock — see skip_to_match_day for why.
    let mut days_skipped = 0u32;
    // "arrived" is an arrival: a match day or an attention event. Running out of days, or of
    // season, is named for what it is.
    let action = loop {
        let mut captures = Vec::new();
        let step = state
            .update_game(|game| {
                if let Some(stop) = stop_before_the_day(game, days_skipped) {
                    return Step::Stopped(stop);
                }
                let high_priority_before = count_high_priority_messages(game);
                ofm_core::turn::process_day_with_capture(game, &mut |capture| {
                    captures.push(capture);
                });
                if let Some(response) = stop_after_the_day(game, &start_date, days_skipped + 1) {
                    return Step::Terminal(Box::new(response));
                }
                let new_today = game.clock.current_date.format("%Y-%m-%d").to_string();
                if continue_reached_attention_event(
                    &game.season_context.transfer_window.status,
                    game.season_context.transfer_window.opens_on.as_deref(),
                    &new_today,
                    high_priority_before,
                    count_high_priority_messages(game),
                ) {
                    return Step::AdvancedThenStop;
                }
                Step::Advanced
            })
            .ok_or("be.error.noActiveGameSession")?;
        for capture in captures {
            state.append_stats_state(capture);
        }

        match step {
            Step::Stopped(stop) => break stop.action(),
            Step::Terminal(response) => return Ok(*response),
            Step::AdvancedThenStop => {
                days_skipped += 1;
                break Stop::MatchDay.action();
            }
            Step::Advanced => days_skipped += 1,
        }
    };
    end_of_run_response(
        state,
        "advance_to_next_event",
        action,
        days_skipped,
        &start_date,
    )
}

#[cfg(test)]
mod tests {
    use super::{
        advance_time_with_blockers_internal, compute_blocking_actions,
        continue_reached_attention_event,
    };
    use chrono::{TimeZone, Utc};
    use domain::league::{Fixture, FixtureCompetition, FixtureStatus};
    use domain::manager::Manager;
    use domain::message::{InboxMessage, MessagePriority};
    use domain::player::{
        ContractExitIntent, ContractRenewalState, Injury, Player, PlayerAttributes, Position,
        RenewalSessionStatus,
    };
    use domain::season::TransferWindowStatus;
    use domain::stats::StatsState;
    use domain::team::Team;
    use ofm_core::clock::GameClock;
    use ofm_core::game::Game;
    use ofm_core::state::StateManager;
    use serde_json::Value;

    fn default_attrs() -> PlayerAttributes {
        PlayerAttributes {
            pace: 60,
            stamina: 60,
            strength: 60,
            agility: 60,
            passing: 60,
            shooting: 60,
            tackling: 60,
            dribbling: 60,
            defending: 60,
            positioning: 60,
            vision: 60,
            decisions: 60,
            composure: 60,
            aggression: 60,
            teamwork: 60,
            leadership: 60,
            handling: 60,
            reflexes: 60,
            aerial: 60,
        }
    }

    fn make_player(id: &str, name: &str, team_id: &str, position: Position) -> Player {
        let mut player = Player::new(
            id.to_string(),
            name.to_string(),
            name.to_string(),
            "2000-01-01".to_string(),
            "England".to_string(),
            position,
            default_attrs(),
        );
        player.team_id = Some(team_id.to_string());
        player
    }

    fn make_game(roster_size: usize) -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "mgr1".to_string(),
            "Alex".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("team1".to_string());

        let players: Vec<Player> = (1..=roster_size)
            .map(|idx| {
                let position = if idx == 1 {
                    Position::Goalkeeper
                } else if idx <= 5 {
                    Position::Defender
                } else if idx <= 9 {
                    Position::Midfielder
                } else {
                    Position::Forward
                };

                make_player(
                    &format!("p{}", idx),
                    &format!("Player {}", idx),
                    "team1",
                    position,
                )
            })
            .collect();

        let mut team = Team::new(
            "team1".to_string(),
            "Test FC".to_string(),
            "TST".to_string(),
            "England".to_string(),
            "Testville".to_string(),
            "Test Ground".to_string(),
            20_000,
        );
        team.starting_xi_ids = players
            .iter()
            .take(11)
            .map(|player| player.id.clone())
            .collect();

        Game::new(clock, manager, vec![team], players, vec![], vec![])
    }

    fn make_game_with_matchday() -> Game {
        let mut game = make_game(22);
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        let mut opponent_team = Team::new(
            "team2".to_string(),
            "Rival FC".to_string(),
            "RIV".to_string(),
            "England".to_string(),
            "Rivaltown".to_string(),
            "Rival Ground".to_string(),
            21_000,
        );
        opponent_team.starting_xi_ids = game
            .players
            .iter()
            .skip(11)
            .take(11)
            .map(|p| p.id.clone())
            .collect();
        game.teams.push(opponent_team);

        for player in game.players.iter_mut().skip(11) {
            player.team_id = Some("team2".to_string());
        }

        game.teams[0].starting_xi_ids =
            game.players.iter().take(11).map(|p| p.id.clone()).collect();
        game.league = Some(domain::league::League {
            id: "league-1".to_string(),
            name: "League".to_string(),
            season: 2025,
            fixtures: vec![Fixture {
                postponement: None,
                id: "fixture-1".to_string(),
                competition_id: "league-1".to_string(),
                matchday: 1,
                date: today,
                home_team_id: "team1".to_string(),
                away_team_id: "team2".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
            }],
            standings: vec![
                domain::league::StandingEntry::new("team1".to_string()),
                domain::league::StandingEntry::new("team2".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..domain::league::League::default()
        });
        game
    }

    /// Like `make_game_with_matchday` but stores the fixture in `game.competitions`
    /// (the source of truth for `user_has_scheduled_match_on`).
    fn make_game_with_competition_matchday() -> Game {
        let mut game = make_game(22);
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        let mut opponent_team = Team::new(
            "team2".to_string(),
            "Rival FC".to_string(),
            "RIV".to_string(),
            "England".to_string(),
            "Rivaltown".to_string(),
            "Rival Ground".to_string(),
            21_000,
        );
        opponent_team.starting_xi_ids = game
            .players
            .iter()
            .skip(11)
            .take(11)
            .map(|p| p.id.clone())
            .collect();
        game.teams.push(opponent_team);
        for player in game.players.iter_mut().skip(11) {
            player.team_id = Some("team2".to_string());
        }
        game.teams[0].starting_xi_ids =
            game.players.iter().take(11).map(|p| p.id.clone()).collect();

        game.competitions = vec![domain::league::League {
            id: "comp-1".to_string(),
            name: "League".to_string(),
            season: 2025,
            fixtures: vec![Fixture {
                postponement: None,
                id: "fx-1".to_string(),
                competition_id: "comp-1".to_string(),
                matchday: 1,
                date: today,
                home_team_id: "team1".to_string(),
                away_team_id: "team2".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
            }],
            standings: vec![
                domain::league::StandingEntry::new("team1".to_string()),
                domain::league::StandingEntry::new("team2".to_string()),
            ],
            ..domain::league::League::default()
        }];
        game.league = None;
        game
    }

    #[test]
    fn user_match_day_is_detected_from_competitions_not_legacy_league() {
        let mut game = make_game(2);
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        // The user's fixture lives in a competition; the legacy mirror is empty,
        // so the old game.league check would have missed this match day and the
        // skip/continue loops would have auto-simulated the user's match.
        game.league = None;
        game.competitions = vec![domain::league::League {
            id: "comp-1".to_string(),
            name: "League".to_string(),
            season: 2025,
            fixtures: vec![Fixture {
                postponement: None,
                id: "fx-1".to_string(),
                competition_id: "comp-1".to_string(),
                matchday: 2,
                date: today.clone(),
                home_team_id: "team1".to_string(),
                away_team_id: "team2".to_string(),
                competition: FixtureCompetition::League,
                status: FixtureStatus::Scheduled,
                result: None,
            }],
            ..domain::league::League::default()
        }];

        assert!(
            game.user_has_scheduled_match_on(&today),
            "a match day held only in a competition must be detected"
        );
        assert!(!game.user_has_scheduled_match_on("2099-01-01"));
    }

    fn make_message(id: &str, priority: MessagePriority, read: bool) -> InboxMessage {
        let mut message = InboxMessage::new(
            id.to_string(),
            "Subject".to_string(),
            "Body".to_string(),
            "Board".to_string(),
            "2025-06-15".to_string(),
        )
        .with_priority(priority);
        message.read = read;
        message
    }

    fn blocker_by_id<'a>(blockers: &'a [Value], id: &str) -> Option<&'a Value> {
        blockers
            .iter()
            .find(|blocker| blocker.get("id").and_then(Value::as_str) == Some(id))
    }

    fn mark_player_let_expire(game: &mut Game, player_id: &str) {
        let player = game
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            .unwrap();
        player.stage_contract_end(Some("2025-08-01".to_string()));
        player.morale_core.renewal_state = Some(ContractRenewalState {
            status: RenewalSessionStatus::Blocked,
            manager_blocked_until: None,
            last_attempt_date: Some("2025-06-15".to_string()),
            last_assistant_attempt_date: None,
            last_outcome: None,
            conversation_round: 0,
            exit_intent: Some(ContractExitIntent::LetExpire {
                set_on: "2025-06-15".to_string(),
                reason: Some("test".to_string()),
            }),
            warning_handled: None,
        });
    }

    #[test]
    fn continue_stops_on_deadline_open_day_or_new_high_priority_mail() {
        // Deadline day always stops.
        assert!(continue_reached_attention_event(
            &TransferWindowStatus::DeadlineDay,
            None,
            "2026-08-31",
            0,
            0,
        ));
        // The window's opening day stops.
        assert!(continue_reached_attention_event(
            &TransferWindowStatus::Open,
            Some("2026-07-01"),
            "2026-07-01",
            0,
            0,
        ));
        // A freshly arrived high-priority message stops.
        assert!(continue_reached_attention_event(
            &TransferWindowStatus::Closed,
            None,
            "2026-07-05",
            1,
            2,
        ));
        // A quiet day mid-window with no new mail keeps rolling.
        assert!(!continue_reached_attention_event(
            &TransferWindowStatus::Open,
            Some("2026-07-01"),
            "2026-07-10",
            3,
            3,
        ));
    }

    #[test]
    fn advance_time_records_match_history_in_active_stats_state() {
        let state = StateManager::new();
        state.set_game(make_game_with_matchday());
        state.set_stats_state(StatsState::default());

        let advanced = super::advance_time_internal(&state).unwrap();
        let stats = state.get_stats_state(|current| current.clone()).unwrap();

        assert_eq!(
            advanced.clock.current_date.date_naive(),
            Utc.with_ymd_and_hms(2025, 6, 16, 12, 0, 0)
                .unwrap()
                .date_naive()
        );
        assert!(
            !stats.player_matches.is_empty(),
            "expected player match history to be recorded"
        );
        assert_eq!(stats.team_matches.len(), 2);
        assert_eq!(stats.player_matches[0].fixture_id, "fixture-1");
    }

    #[test]
    fn healthy_squad_with_no_urgent_messages_has_no_blockers() {
        let game = make_game(11);

        let blockers = compute_blocking_actions(&game);

        assert!(blockers.is_empty());
    }

    #[test]
    fn injured_starters_trigger_injury_and_incomplete_xi_blockers() {
        let mut game = make_game(11);
        for player_id in ["p2", "p5"] {
            let player = game
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .unwrap();
            player.injury = Some(Injury {
                name: "Hamstring".to_string(),
                days_remaining: 7,
            });
        }

        let blockers = compute_blocking_actions(&game);

        let injured = blocker_by_id(&blockers, "injured_xi").unwrap();
        assert_eq!(
            injured.get("severity").and_then(Value::as_str),
            Some("warn")
        );
        assert_eq!(injured.get("tab").and_then(Value::as_str), Some("Squad"));
        assert_eq!(
            injured.get("text_key").and_then(Value::as_str),
            Some("notifications.blockers.injuredXi")
        );
        assert_eq!(
            injured
                .get("text_params")
                .and_then(|params| params.get("count"))
                .and_then(Value::as_str),
            Some("2")
        );
        assert_eq!(
            injured
                .get("text_params")
                .and_then(|params| params.get("players"))
                .and_then(Value::as_str),
            Some("Player 2, Player 5")
        );

        let incomplete = blocker_by_id(&blockers, "incomplete_xi").unwrap();
        assert_eq!(
            incomplete.get("severity").and_then(Value::as_str),
            Some("warn")
        );
        assert_eq!(incomplete.get("tab").and_then(Value::as_str), Some("Squad"));
        assert_eq!(
            incomplete.get("text_key").and_then(Value::as_str),
            Some("notifications.blockers.incompleteXi")
        );
        assert_eq!(
            incomplete
                .get("text_params")
                .and_then(|params| params.get("count"))
                .and_then(Value::as_str),
            Some("9")
        );
    }

    #[test]
    fn incomplete_xi_is_not_reported_when_roster_has_fewer_than_eleven_players() {
        let mut game = make_game(10);
        let player = game
            .players
            .iter_mut()
            .find(|player| player.id == "p3")
            .unwrap();
        player.injury = Some(Injury {
            name: "Knee".to_string(),
            days_remaining: 14,
        });

        let blockers = compute_blocking_actions(&game);

        assert!(blocker_by_id(&blockers, "injured_xi").is_some());
        assert!(blocker_by_id(&blockers, "incomplete_xi").is_none());
        assert!(blocker_by_id(&blockers, "squad_size_crisis").is_some());
    }

    #[test]
    fn unsafe_planned_contract_exits_trigger_squad_crisis_blocker() {
        let mut game = make_game(11);
        mark_player_let_expire(&mut game, "p11");

        let blockers = compute_blocking_actions(&game);

        let planned_exit = blocker_by_id(&blockers, "planned_contract_exit_crisis").unwrap();
        assert_eq!(
            planned_exit.get("severity").and_then(Value::as_str),
            Some("warn")
        );
        assert_eq!(
            planned_exit.get("tab").and_then(Value::as_str),
            Some("Squad")
        );
        assert_eq!(
            planned_exit.get("text_key").and_then(Value::as_str),
            Some("notifications.blockers.plannedContractExitCrisis")
        );
        assert_eq!(
            planned_exit
                .get("text_params")
                .and_then(|params| params.get("healthyPlayers"))
                .and_then(Value::as_str),
            Some("10")
        );
        assert_eq!(
            planned_exit
                .get("text_params")
                .and_then(|params| params.get("players"))
                .and_then(Value::as_str),
            Some("Player 11")
        );
    }

    #[test]
    fn safe_planned_contract_exits_do_not_trigger_squad_crisis_blocker() {
        let mut game = make_game(12);
        mark_player_let_expire(&mut game, "p12");

        let blockers = compute_blocking_actions(&game);

        assert!(blocker_by_id(&blockers, "planned_contract_exit_crisis").is_none());
    }

    #[test]
    fn incomplete_xi_is_not_reported_when_a_partial_saved_lineup_can_be_filled_by_healthy_players()
    {
        let mut game = make_game(11);
        game.teams[0].starting_xi_ids = vec![
            "p1".to_string(),
            "p2".to_string(),
            "p3".to_string(),
            "p4".to_string(),
            "p5".to_string(),
            "p6".to_string(),
            "p7".to_string(),
            "p8".to_string(),
        ];

        let blockers = compute_blocking_actions(&game);

        assert!(blocker_by_id(&blockers, "injured_xi").is_none());
        assert!(blocker_by_id(&blockers, "incomplete_xi").is_none());
    }

    #[test]
    fn only_unread_urgent_messages_produce_message_blockers() {
        let mut game = make_game(11);
        game.messages = vec![
            make_message("urgent-1", MessagePriority::Urgent, false),
            make_message("urgent-2", MessagePriority::Urgent, false),
            make_message("urgent-read", MessagePriority::Urgent, true),
            make_message("high", MessagePriority::High, false),
        ];

        let blockers = compute_blocking_actions(&game);

        assert_eq!(blockers.len(), 1);
        let urgent = blocker_by_id(&blockers, "urgent_messages").unwrap();
        assert_eq!(urgent.get("severity").and_then(Value::as_str), Some("info"));
        assert_eq!(urgent.get("tab").and_then(Value::as_str), Some("Inbox"));
        assert_eq!(
            urgent.get("text_key").and_then(Value::as_str),
            Some("notifications.blockers.urgentMessages")
        );
        assert_eq!(
            urgent
                .get("text_params")
                .and_then(|params| params.get("count"))
                .and_then(Value::as_str),
            Some("2")
        );
    }

    #[test]
    fn key_player_contract_risk_triggers_squad_blocker() {
        let mut game = make_game(11);

        let first_key_player = game
            .players
            .iter_mut()
            .find(|player| player.id == "p10")
            .unwrap();
        first_key_player.stage_contract_end(Some("2025-08-01".to_string()));
        first_key_player.stage_wage(35_000);
        first_key_player.attributes.pace = 92;
        first_key_player.attributes.shooting = 94;
        first_key_player.attributes.dribbling = 90;

        let second_key_player = game
            .players
            .iter_mut()
            .find(|player| player.id == "p11")
            .unwrap();
        second_key_player.stage_contract_end(Some("2025-09-01".to_string()));
        second_key_player.stage_wage(25_000);
        second_key_player.attributes.pace = 90;
        second_key_player.attributes.shooting = 91;
        second_key_player.attributes.dribbling = 89;

        let blockers = compute_blocking_actions(&game);

        let contract_blocker = blocker_by_id(&blockers, "key_contract_risk").unwrap();
        assert_eq!(
            contract_blocker.get("severity").and_then(Value::as_str),
            Some("warn")
        );
        assert_eq!(
            contract_blocker.get("tab").and_then(Value::as_str),
            Some("Squad")
        );

        assert_eq!(
            contract_blocker.get("text_key").and_then(Value::as_str),
            Some("notifications.blockers.keyContractRisk")
        );
        assert_eq!(
            contract_blocker
                .get("text_params")
                .and_then(|params| params.get("players"))
                .and_then(Value::as_str),
            Some("Player 10, Player 11")
        );
    }

    #[test]
    fn large_at_risk_wage_share_triggers_finance_blocker() {
        let mut game = make_game(11);
        game.teams[0].wage_budget = 50_000;

        let first_risk = game
            .players
            .iter_mut()
            .find(|player| player.id == "p10")
            .unwrap();
        first_risk.stage_contract_end(Some("2025-08-01".to_string()));
        first_risk.stage_wage(35_000);

        let second_risk = game
            .players
            .iter_mut()
            .find(|player| player.id == "p11")
            .unwrap();
        second_risk.stage_contract_end(Some("2025-09-01".to_string()));
        second_risk.stage_wage(25_000);

        let blockers = compute_blocking_actions(&game);

        let finance_blocker = blocker_by_id(&blockers, "contract_wage_risk").unwrap();
        assert_eq!(
            finance_blocker.get("severity").and_then(Value::as_str),
            Some("warn")
        );
        assert_eq!(
            finance_blocker.get("tab").and_then(Value::as_str),
            Some("Finances")
        );

        assert_eq!(
            finance_blocker.get("text_key").and_then(Value::as_str),
            Some("notifications.blockers.contractWageRisk")
        );
        assert_eq!(
            finance_blocker
                .get("text_params")
                .and_then(|params| params.get("amount"))
                .and_then(Value::as_str),
            Some("60000")
        );
    }

    #[test]
    fn let_expire_intent_suppresses_contract_pressure_blockers() {
        let mut game = make_game(12);
        game.teams[0].wage_budget = 50_000;

        let first_key_player = game
            .players
            .iter_mut()
            .find(|player| player.id == "p10")
            .unwrap();
        first_key_player.stage_contract_end(Some("2025-08-01".to_string()));
        first_key_player.stage_wage(35_000);
        first_key_player.attributes.pace = 92;
        first_key_player.attributes.shooting = 94;
        first_key_player.attributes.dribbling = 90;
        first_key_player.morale_core.renewal_state = Some(ContractRenewalState {
            status: RenewalSessionStatus::Blocked,
            manager_blocked_until: None,
            last_attempt_date: Some("2025-06-15".to_string()),
            last_assistant_attempt_date: None,
            last_outcome: None,
            conversation_round: 0,
            exit_intent: Some(ContractExitIntent::LetExpire {
                set_on: "2025-06-15".to_string(),
                reason: Some("test".to_string()),
            }),
            warning_handled: None,
        });

        let second_key_player = game
            .players
            .iter_mut()
            .find(|player| player.id == "p11")
            .unwrap();
        second_key_player.stage_contract_end(Some("2025-09-01".to_string()));
        second_key_player.stage_wage(25_000);
        second_key_player.attributes.pace = 90;
        second_key_player.attributes.shooting = 91;
        second_key_player.attributes.dribbling = 89;
        second_key_player.morale_core.renewal_state = Some(ContractRenewalState {
            status: RenewalSessionStatus::Blocked,
            manager_blocked_until: None,
            last_attempt_date: Some("2025-06-15".to_string()),
            last_assistant_attempt_date: None,
            last_outcome: None,
            conversation_round: 0,
            exit_intent: Some(ContractExitIntent::LetExpire {
                set_on: "2025-06-15".to_string(),
                reason: Some("test".to_string()),
            }),
            warning_handled: None,
        });

        let blockers = compute_blocking_actions(&game);

        assert!(blocker_by_id(&blockers, "key_contract_risk").is_none());
        assert!(blocker_by_id(&blockers, "contract_wage_risk").is_none());
        assert!(blocker_by_id(&blockers, "planned_contract_exit_crisis").is_some());
    }

    fn make_round_summary_game() -> Game {
        let clock = GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap());
        let mut manager = Manager::new(
            "mgr1".to_string(),
            "Alex".to_string(),
            "Manager".to_string(),
            "1980-01-01".to_string(),
            "England".to_string(),
        );
        manager.hire("team1".to_string());

        let teams = vec![
            Team::new(
                "team1".to_string(),
                "Test FC".to_string(),
                "TST".to_string(),
                "England".to_string(),
                "Testville".to_string(),
                "Test Ground".to_string(),
                20_000,
            ),
            Team::new(
                "team2".to_string(),
                "Rival FC".to_string(),
                "RIV".to_string(),
                "England".to_string(),
                "Rivaltown".to_string(),
                "Rival Ground".to_string(),
                20_000,
            ),
            Team::new(
                "team3".to_string(),
                "Third FC".to_string(),
                "THI".to_string(),
                "England".to_string(),
                "Thirdtown".to_string(),
                "Third Ground".to_string(),
                20_000,
            ),
            Team::new(
                "team4".to_string(),
                "Fourth FC".to_string(),
                "FOU".to_string(),
                "England".to_string(),
                "Fourthtown".to_string(),
                "Fourth Ground".to_string(),
                20_000,
            ),
        ];

        let mut players = Vec::new();
        for (team_id, prefix) in [
            ("team1", "a"),
            ("team2", "b"),
            ("team3", "c"),
            ("team4", "d"),
        ] {
            players.push(make_player(
                &format!("{}-gk", prefix),
                &format!("{} GK", prefix),
                team_id,
                Position::Goalkeeper,
            ));
            for idx in 0..4 {
                players.push(make_player(
                    &format!("{}-def{}", prefix, idx),
                    &format!("{} Def{}", prefix, idx),
                    team_id,
                    Position::Defender,
                ));
            }
            for idx in 0..4 {
                players.push(make_player(
                    &format!("{}-mid{}", prefix, idx),
                    &format!("{} Mid{}", prefix, idx),
                    team_id,
                    Position::Midfielder,
                ));
            }
            for idx in 0..2 {
                players.push(make_player(
                    &format!("{}-fwd{}", prefix, idx),
                    &format!("{} Fwd{}", prefix, idx),
                    team_id,
                    Position::Forward,
                ));
            }
        }

        let league = domain::league::League {
            id: "league1".to_string(),
            name: "Test League".to_string(),
            season: 1,
            fixtures: vec![
                domain::league::Fixture {
                    postponement: None,
                    id: "fix1".to_string(),
                    competition_id: "league1".to_string(),
                    matchday: 1,
                    date: "2025-06-15".to_string(),
                    home_team_id: "team1".to_string(),
                    away_team_id: "team2".to_string(),
                    competition: FixtureCompetition::League,
                    status: FixtureStatus::Scheduled,
                    result: None,
                },
                Fixture {
                    postponement: None,
                    id: "fix2".to_string(),
                    competition_id: "league1".to_string(),
                    matchday: 1,
                    date: "2025-06-15".to_string(),
                    home_team_id: "team3".to_string(),
                    away_team_id: "team4".to_string(),
                    competition: FixtureCompetition::League,
                    status: domain::league::FixtureStatus::Scheduled,
                    result: None,
                },
            ],
            standings: vec![
                domain::league::StandingEntry::new("team1".to_string()),
                domain::league::StandingEntry::new("team2".to_string()),
                domain::league::StandingEntry::new("team3".to_string()),
                domain::league::StandingEntry::new("team4".to_string()),
            ],
            transfer_log: vec![],
            transfer_rumours: vec![],
            ..domain::league::League::default()
        };

        let mut game = Game::new(clock, manager, teams, players, vec![], vec![]);
        game.league = Some(league);
        game
    }

    #[test]
    fn advance_time_with_mode_live_returns_partial_round_summary() {
        let state = StateManager::new();
        state.set_game(make_round_summary_game());

        let response = advance_time_with_blockers_internal(&state, "live", true)
            .expect("live advance response");

        assert_eq!(response.action, "live_match");
        assert_eq!(response.competition_id.as_deref(), Some("league1"));
        assert_eq!(response.fixture_id.as_deref(), Some("fix1"));
        let round_summary = response.round_summary.expect("round summary");
        assert!(!round_summary.is_complete);
        assert_eq!(round_summary.pending_fixture_count, 1);
        assert_eq!(round_summary.completed_results.len(), 1);
    }

    #[test]
    fn advance_time_with_mode_delegate_returns_completed_round_summary() {
        let state = StateManager::new();
        state.set_game(make_round_summary_game());

        let response = advance_time_with_blockers_internal(&state, "delegate", true)
            .expect("delegate advance response");

        assert_eq!(response.action, "advanced");
        let round_summary = response.round_summary.expect("round summary");
        assert!(round_summary.is_complete);
        assert_eq!(round_summary.pending_fixture_count, 0);
        assert_eq!(round_summary.completed_results.len(), 2);
    }

    #[test]
    fn advance_one_day_stops_on_match_day_without_advancing() {
        let state = StateManager::new();
        // Must use a competition-based fixture because user_has_scheduled_match_on
        // checks game.competitions, not the legacy game.league mirror.
        state.set_game(make_game_with_competition_matchday());

        let result =
            super::advance_one_day_internal(&state, false).expect("advance_one_day result");

        assert_eq!(
            result.get("action").and_then(Value::as_str),
            Some("match_day")
        );
        // Clock must not have advanced — the match should be played interactively.
        let game: ofm_core::game::Game =
            serde_json::from_value(result["game"].clone()).expect("game deserializable");
        assert_eq!(
            game.clock.current_date.date_naive().to_string(),
            "2025-06-15",
            "clock must not advance on a match day stop"
        );
    }

    #[test]
    fn advance_one_day_stops_on_blocker_without_advancing() {
        let state = StateManager::new();
        let mut game = make_game(11);
        // Inject two injured starters to trigger the injured_xi blocker.
        for player_id in ["p2", "p5"] {
            let player = game.players.iter_mut().find(|p| p.id == player_id).unwrap();
            player.injury = Some(Injury {
                name: "Hamstring".to_string(),
                days_remaining: 7,
            });
        }
        state.set_game(game);

        let result =
            super::advance_one_day_internal(&state, false).expect("advance_one_day result");

        assert_eq!(
            result.get("action").and_then(Value::as_str),
            Some("blocked")
        );
        let blockers = result.get("blockers").and_then(Value::as_array).unwrap();
        assert!(!blockers.is_empty(), "blockers array must be populated");
    }

    fn make_key_players_with_expiring_contracts(game: &mut Game) {
        for (id, end) in [("p10", "2025-08-01"), ("p11", "2025-09-01")] {
            let player = game.players.iter_mut().find(|p| p.id == id).unwrap();
            player.stage_contract_end(Some(end.to_string()));
            player.attributes.pace = 92;
            player.attributes.shooting = 94;
            player.attributes.dribbling = 90;
        }
    }

    fn action_of(result: &Value) -> &str {
        result.get("action").and_then(Value::as_str).unwrap_or("")
    }

    /// Given key players whose contracts are about to expire, which blocks the day-by-day advance
    /// When the manager chooses "continue anyway"
    /// Then that day is played, and the next day is not blocked again by the same warning.
    #[test]
    fn continuing_anyway_does_not_raise_the_same_contract_warning_every_day() {
        let state = StateManager::new();
        let mut game = make_game(12);
        make_key_players_with_expiring_contracts(&mut game);
        state.set_game(game);

        let blocked = super::advance_one_day_internal(&state, false).unwrap();
        assert_eq!(action_of(&blocked), "blocked");
        let ids: Vec<&str> = blocked["blockers"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|b| b.get("id").and_then(Value::as_str))
            .collect();
        assert!(ids.contains(&"key_contract_risk"), "{ids:?}");

        let carried_on = super::advance_one_day_internal(&state, true).unwrap();
        assert_eq!(action_of(&carried_on), "advanced");
        let next_day = super::advance_one_day_internal(&state, false).unwrap();
        // The fixture's tiny squad raises its own (urgent-mail) blocker; what matters is that the
        // contract warning is not among the reasons.
        let reasons: Vec<&str> = next_day["blockers"]
            .as_array()
            .map(|blockers| {
                blockers
                    .iter()
                    .filter_map(|b| b.get("id").and_then(Value::as_str))
                    .collect()
            })
            .unwrap_or_default();
        assert!(
            !reasons.contains(&"key_contract_risk") && !reasons.contains(&"contract_wage_risk"),
            "the warning was dealt with and does not stop the next day: {reasons:?}"
        );
    }

    /// Given a real, unresolved squad problem (two injured starters)
    /// When the manager continues anyway
    /// Then only that day is played: the problem is raised again the next day.
    #[test]
    fn continuing_anyway_is_not_a_standing_permission_for_squad_problems() {
        let state = StateManager::new();
        let mut game = make_game(11);
        for player_id in ["p2", "p5"] {
            let player = game.players.iter_mut().find(|p| p.id == player_id).unwrap();
            player.injury = Some(Injury {
                name: "Hamstring".to_string(),
                days_remaining: 30,
            });
        }
        state.set_game(game);

        assert_eq!(
            action_of(&super::advance_one_day_internal(&state, true).unwrap()),
            "advanced"
        );
        assert_eq!(
            action_of(&super::advance_one_day_internal(&state, false).unwrap()),
            "blocked"
        );
    }

    /// Given a contract warning
    /// When the warning reaches its next stage
    /// Then it stops the advance once more: a real new decision.
    #[test]
    fn a_dealt_with_contract_warning_returns_at_the_next_stage() {
        let state = StateManager::new();
        let mut game = make_game(12);
        make_key_players_with_expiring_contracts(&mut game);
        state.set_game(game);
        assert_eq!(
            super::acknowledge_contract_warnings_internal(&state).unwrap(),
            2
        );
        assert_eq!(
            action_of(&super::advance_one_day_internal(&state, false).unwrap()),
            "advanced"
        );

        // Jump to the last weeks of p10's contract (2025-08-01): final-weeks is a new stage.
        state
            .update_game(|game| {
                game.clock.current_date = Utc.with_ymd_and_hms(2025, 7, 10, 12, 0, 0).unwrap();
            })
            .unwrap();

        let blocked = super::advance_one_day_internal(&state, false).unwrap();
        assert_eq!(action_of(&blocked), "blocked");
    }

    #[test]
    fn advance_one_day_advances_quiet_day_and_returns_date() {
        let state = StateManager::new();
        // No match today, no blockers.
        state.set_game(make_game(11));

        let result =
            super::advance_one_day_internal(&state, false).expect("advance_one_day result");

        assert_eq!(
            result.get("action").and_then(Value::as_str),
            Some("advanced")
        );
        assert_eq!(
            result.get("date").and_then(Value::as_str),
            Some("2025-06-15"),
            "returned date must be the day that was processed"
        );
        // Game clock should now be 2025-06-16.
        let game: ofm_core::game::Game =
            serde_json::from_value(result["game"].clone()).expect("game deserializable");
        assert_eq!(
            game.clock.current_date.date_naive().to_string(),
            "2025-06-16"
        );
    }

    /// Given the screen reads every one-day, skip and continue answer by these keys
    /// When a quiet day, a blocked day and a multi-day run are answered through the typed response
    /// Then each is the object it always was: no key added, none renamed, optional ones absent
    ///   rather than null, and the bytes sent equal the bytes of the value the tests read.
    #[test]
    fn the_typed_answers_keep_the_wire_shape_the_screen_reads() {
        fn keys(value: &Value) -> Vec<String> {
            let mut keys: Vec<String> = value.as_object().unwrap().keys().cloned().collect();
            keys.sort();
            keys
        }
        let state = StateManager::new();
        state.set_game(make_game(11));
        let quiet = super::advance_one_day_response(&state, false).expect("a quiet day");
        let sent = serde_json::to_vec(&quiet).expect("the answer is sent");
        let read = quiet.into_value().expect("as a value");
        assert_eq!(keys(&read), ["action", "date", "game", "results"]);
        // Literal oracles, not a second reading of the same derive.
        assert_eq!(read["action"], "advanced");
        assert_eq!(read["date"], "2025-06-15");
        assert_eq!(read["results"], serde_json::json!([]));
        assert!(!sent.is_empty());

        let blocked_state = StateManager::new();
        let mut game = make_game(11);
        for player_id in ["p2", "p5"] {
            let player = game.players.iter_mut().find(|p| p.id == player_id).unwrap();
            player.injury = Some(Injury {
                name: "Hamstring".to_string(),
                days_remaining: 7,
            });
        }
        blocked_state.set_game(game);
        let blocked = super::advance_one_day_response(&blocked_state, false)
            .and_then(|r| r.into_value())
            .expect("a blocked day");
        assert_eq!(
            keys(&blocked),
            ["action", "blockers", "date", "game", "results"]
        );

        let run = super::skip_to_match_day_response(&state, true)
            .and_then(|r| r.into_value())
            .expect("a run");
        // This quiet world meets a blocker on the way; either ending carries the same run keys, and a
        // blocked one names its blockers.
        let expected: &[&str] = if run["action"] == "blocked" {
            &["action", "blockers", "days_skipped", "game", "results"]
        } else {
            &["action", "days_skipped", "game", "results"]
        };
        assert_eq!(keys(&run), expected, "{}", run["action"]);
    }

    #[test]
    fn advance_one_day_while_unemployed_advances_instead_of_refiring() {
        let state = StateManager::new();
        let mut game = make_game(11);
        // Manager sacked on an earlier day; the digest keeps calling
        // advance_one_day while job hunting, and each quiet day must advance
        // rather than re-report the old dismissal as a fresh "fired" stop.
        game.manager.fire("2025-06-10");
        state.set_game(game);

        let result =
            super::advance_one_day_internal(&state, false).expect("advance_one_day result");

        assert_eq!(
            result.get("action").and_then(Value::as_str),
            Some("advanced")
        );
        let game: ofm_core::game::Game =
            serde_json::from_value(result["game"].clone()).expect("game deserializable");
        assert_eq!(
            game.clock.current_date.date_naive().to_string(),
            "2025-06-16"
        );
    }

    fn with_urgent_unread_message(mut game: Game) -> Game {
        game.messages
            .push(make_message("urgent-1", MessagePriority::Urgent, false));
        game
    }

    fn clock_date(state: &StateManager) -> String {
        state
            .get_game(|game| game.clock.current_date.format("%Y-%m-%d").to_string())
            .unwrap()
    }

    /// Given an unresolved blocker and no acknowledgement,
    /// When the Dashboard's single-day advance runs,
    /// Then the backend itself refuses: action `blocked`, the blockers listed, the day not played.
    #[test]
    fn a_continue_is_refused_by_the_backend_while_a_blocker_stands() {
        let state = StateManager::new();
        state.set_game(with_urgent_unread_message(make_game(11)));
        state.set_stats_state(StatsState::default());
        let before = clock_date(&state);

        let response = advance_time_with_blockers_internal(&state, "delegate", false).unwrap();

        assert_eq!(response.action, "blocked");
        assert_eq!(response.blockers.len(), 1);
        assert_eq!(response.blockers[0]["id"], "urgent_messages");
        assert_eq!(clock_date(&state), before, "the day must not be played");
    }

    /// Given the same blocker and the manager's explicit "Continue anyway",
    /// When the advance runs,
    /// Then the day is played.
    #[test]
    fn an_acknowledged_continue_plays_the_day_past_the_blocker() {
        let state = StateManager::new();
        state.set_game(with_urgent_unread_message(make_game(11)));
        state.set_stats_state(StatsState::default());
        let before = clock_date(&state);

        let response = advance_time_with_blockers_internal(&state, "delegate", true).unwrap();

        assert_eq!(response.action, "advanced");
        assert!(response.blockers.is_empty());
        assert_ne!(clock_date(&state), before);
    }

    /// Given no blocker, when an enforced advance runs, then the day is played as before.
    #[test]
    fn an_enforced_continue_with_nothing_blocking_plays_the_day() {
        let state = StateManager::new();
        state.set_game(make_game(11));
        state.set_stats_state(StatsState::default());
        let before = clock_date(&state);

        let response = advance_time_with_blockers_internal(&state, "delegate", false).unwrap();

        assert_eq!(response.action, "advanced");
        assert_ne!(clock_date(&state), before);
    }

    /// Given a blocker standing on the user's match day,
    /// When Continue runs in delegate mode,
    /// Then the match day is handled as before (the pre-match flow owns it), not refused here.
    #[test]
    fn match_day_is_not_refused_by_the_blocker_check() {
        let state = StateManager::new();
        state.set_game(with_urgent_unread_message(
            make_game_with_competition_matchday(),
        ));
        state.set_stats_state(StatsState::default());

        let response = advance_time_with_blockers_internal(&state, "delegate", false).unwrap();

        assert_ne!(response.action, "blocked");
    }

    /// Given an unresolved blocker and no acknowledgement,
    /// When skip-to-match-day runs,
    /// Then it stops before its first day with `blocked`, zero days skipped and the clock unmoved.
    #[test]
    fn a_skip_is_refused_before_its_first_day_while_a_blocker_stands() {
        let state = StateManager::new();
        state.set_game(with_urgent_unread_message(make_game(11)));
        state.set_stats_state(StatsState::default());
        let before = clock_date(&state);

        let response = super::skip_to_match_day_internal(&state, false).unwrap();

        assert_eq!(response["action"], "blocked");
        assert_eq!(response["days_skipped"], 0);
        assert_eq!(response["blockers"][0]["id"], "urgent_messages");
        assert_eq!(clock_date(&state), before);
    }

    /// Given the same blocker and "Continue anyway", when the skip runs, then it plays days.
    #[test]
    fn an_acknowledged_skip_plays_past_the_standing_blocker() {
        let state = StateManager::new();
        state.set_game(with_urgent_unread_message(make_game(11)));
        state.set_stats_state(StatsState::default());
        let before = clock_date(&state);

        let response = super::skip_to_match_day_internal(&state, true).unwrap();

        assert_ne!(clock_date(&state), before);
        assert_ne!(response["days_skipped"], 0);
    }

    /// A game with one season of career history on a player, so a response that carries the whole
    /// game can be told from one that carries the screen's copy.
    fn game_with_a_player_career() -> (Game, String) {
        // The user plays today, so skip and continue stop at once and arrive (a day played first
        // would end in a blocker, which already carries the screen's copy).
        let mut game = make_game_with_competition_matchday();
        let player = game.players.first_mut().expect("the game has players");
        player.career.push(domain::player::CareerEntry {
            season: 2025,
            team_id: "t".to_string(),
            team_name: "T".to_string(),
            appearances: 20,
            goals: 2,
            assists: 3,
            synthetic: false,
        });
        let id = player.id.clone();
        (game, id)
    }

    fn career_in(response: &Value, player_id: &str) -> usize {
        response["game"]["players"]
            .as_array()
            .expect("the response carries the players")
            .iter()
            .find(|player| player["id"] == player_id)
            .and_then(|player| player["career"].as_array().map(Vec::len))
            .expect("the player is in the response")
    }

    /// Given a career with history on a player,
    /// When skip-to-match-day and then "continue to the next event" arrive,
    /// Then each response carries the screen's copy (no per-season history), while the game the
    ///      server keeps still holds it.
    #[test]
    fn the_skip_and_continue_responses_send_the_screens_copy_without_player_history() {
        let (game, id) = game_with_a_player_career();
        let state = StateManager::new();
        state.set_game(game);
        state.set_stats_state(StatsState::default());

        let skipped = super::skip_to_match_day_internal(&state, true).unwrap();
        let continued = super::advance_to_next_event_internal(&state).unwrap();

        // Both arrive at once, on the user's match day: the response that carries the whole game.
        assert_eq!(skipped["action"], "arrived");
        assert_eq!(continued["action"], "arrived");
        assert_eq!(career_in(&skipped, &id), 0, "skip_to_match_day");
        assert_eq!(career_in(&continued, &id), 0, "advance_to_next_event");
        let kept = state
            .get_game(|game| {
                game.players
                    .iter()
                    .find(|player| player.id == id)
                    .map(|player| player.career.len())
            })
            .flatten();
        assert_eq!(kept, Some(1), "the server's game keeps the history");
    }

    /// The user's one fixture, `days` after the clock, in a game with nothing else to stop on.
    fn game_whose_next_match_is_in(days: i64) -> Game {
        let mut game = make_game_with_competition_matchday();
        // Early October: no transfer window opens or closes in the next two months.
        game.clock.current_date = Utc.with_ymd_and_hms(2025, 10, 1, 12, 0, 0).unwrap();
        // The first day of a new game brings its welcome mail, which blocks until read: play it
        // and read it, so what follows is the quiet stretch the scenario is about.
        // No saved XI and a deep squad: a random injury cannot raise the XI blockers (nobody is
        // in a saved XI, and healthy players can always fill one), so nothing but the calendar
        // can end the run. The match is never played in these tests.
        game.teams[0].starting_xi_ids.clear();
        for n in 100..110 {
            game.players.push(make_player(
                &format!("p{n}"),
                &format!("Reserve {n}"),
                "team1",
                Position::Midfielder,
            ));
        }
        game.competitions[0].fixtures[0].date = "2099-01-01".to_string();
        ofm_core::turn::process_day_with_capture(&mut game, &mut |_| {});
        for message in &mut game.messages {
            message.read = true;
        }
        let day = game.clock.current_date + chrono::Duration::days(days);
        game.competitions[0].fixtures[0].date = day.format("%Y-%m-%d").to_string();
        game
    }

    fn fixture_status(state: &StateManager) -> FixtureStatus {
        state
            .get_game(|game| game.competitions[0].fixtures[0].status.clone())
            .expect("the game is loaded")
    }

    /// Given an employed manager whose next match is more than 60 quiet days away,
    /// When the skip runs out of days before any match,
    /// Then it says so ("day_limit"), never "arrived", and plays no match of the user's.
    #[test]
    fn a_skip_that_hits_the_day_cap_does_not_claim_a_match_day() {
        let state = StateManager::new();
        state.set_game(game_whose_next_match_is_in(100));
        state.set_stats_state(StatsState::default());

        let response = super::skip_to_match_day_internal(&state, false).unwrap();

        assert_eq!(response["action"], "day_limit", "{response}");
        assert_eq!(response["days_skipped"], 60);
        assert_eq!(clock_date(&state), "2025-12-01", "60 days after 2025-10-02");
        assert_eq!(fixture_status(&state), FixtureStatus::Scheduled);
    }

    /// Given the match falls on exactly the 60th day,
    /// When the skip has used its 60 days,
    /// Then it has arrived on the match day: the cap does not hide a match that is today.
    #[test]
    fn a_skip_whose_sixtieth_day_is_the_match_day_arrives() {
        let state = StateManager::new();
        state.set_game(game_whose_next_match_is_in(60));
        state.set_stats_state(StatsState::default());

        let response = super::skip_to_match_day_internal(&state, false).unwrap();

        assert_eq!(response["action"], "arrived");
        assert_eq!(response["days_skipped"], 60);
        assert_eq!(clock_date(&state), "2025-12-01");
    }

    /// Given the match falls on the 59th day, the skip arrives one day early of the cap.
    #[test]
    fn a_skip_that_reaches_a_match_before_the_cap_arrives() {
        let state = StateManager::new();
        state.set_game(game_whose_next_match_is_in(59));
        state.set_stats_state(StatsState::default());

        let response = super::skip_to_match_day_internal(&state, false).unwrap();

        assert_eq!(response["action"], "arrived");
        assert_eq!(response["days_skipped"], 59);
    }

    /// The same three outcomes for "continue to the next event": the cap is not a match day.
    #[test]
    fn continue_to_the_next_event_does_not_claim_a_match_day_at_the_cap() {
        let state = StateManager::new();
        state.set_game(game_whose_next_match_is_in(100));
        state.set_stats_state(StatsState::default());

        let response = super::advance_to_next_event_internal(&state).unwrap();

        assert_eq!(response["action"], "day_limit", "{response}");
        assert_eq!(response["days_skipped"], 60);
        assert_eq!(fixture_status(&state), FixtureStatus::Scheduled);
    }

    /// A user league of two clubs with both legs played: the season is over, the rollover is the
    /// player's to start.
    fn game_whose_season_has_just_ended() -> Game {
        let mut game = make_game_with_competition_matchday();
        let today = game.clock.current_date.format("%Y-%m-%d").to_string();
        let mut second_leg = game.competitions[0].fixtures[0].clone();
        second_leg.id = "fx-2".to_string();
        second_leg.home_team_id = "team2".to_string();
        second_leg.away_team_id = "team1".to_string();
        game.competitions[0].fixtures.push(second_leg);
        for fixture in &mut game.competitions[0].fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(domain::league::MatchResult::default());
            fixture.date = today.clone();
        }
        game.competitions[0].participant_ids = vec!["team1".to_string(), "team2".to_string()];
        game
    }

    /// Given the user's own season has been completed,
    /// When the player skips to the match day,
    /// Then it stops at once as "season_complete" instead of waiting months for a match that the
    ///      next season has not drawn yet, and the clock has not moved.
    #[test]
    fn a_skip_stops_at_a_completed_season_instead_of_rolling_on() {
        let state = StateManager::new();
        state.set_game(game_whose_season_has_just_ended());
        state.set_stats_state(StatsState::default());
        assert!(state
            .get_game(ofm_core::end_of_season::is_season_complete)
            .unwrap());

        let response = super::skip_to_match_day_internal(&state, false).unwrap();

        assert_eq!(response["action"], "season_complete");
        assert_eq!(response["days_skipped"], 0);
        assert_eq!(clock_date(&state), "2025-06-15");
    }

    /// The employed → unemployed transition, in every way of playing a single day: plain Continue
    /// (a quiet day), delegate (the user's match day), and the digest's one day. Same fixture,
    /// same verdict.
    fn game_the_board_dismisses_today(match_today: bool) -> Game {
        let mut game = if match_today {
            make_game_with_competition_matchday()
        } else {
            make_game(22)
        };
        game.manager.satisfaction = 1;
        game.manager.warning_stage = 2;
        game
    }

    #[test]
    fn the_digest_reports_the_dismissal_of_a_quiet_day_as_fired() {
        let state = StateManager::new();
        state.set_game(game_the_board_dismisses_today(false));
        state.set_stats_state(StatsState::default());

        let response = super::advance_one_day_internal(&state, true).unwrap();

        assert_eq!(response["action"], "fired");
        assert!(state.get_game(|g| g.manager.team_id.is_none()).unwrap());
    }

    #[test]
    fn continue_reports_the_dismissal_of_a_quiet_day_as_fired() {
        let state = StateManager::new();
        state.set_game(game_the_board_dismisses_today(false));
        state.set_stats_state(StatsState::default());

        let response =
            super::advance_time_with_blockers_internal(&state, "delegate", true).unwrap();

        assert_eq!(response.action, "fired");
        assert!(response.game.is_some(), "the screen needs the new state");
    }

    #[test]
    fn a_delegated_match_day_reports_the_dismissal_as_fired() {
        let state = StateManager::new();
        state.set_game(game_the_board_dismisses_today(true));
        state.set_stats_state(StatsState::default());

        let response =
            super::advance_time_with_blockers_internal(&state, "delegate", true).unwrap();

        assert_eq!(response.action, "fired");
    }

    /// Given a manager who is already unemployed,
    /// When a single Continue plays a day,
    /// Then it is a plain advance: an old dismissal is not announced again.
    #[test]
    fn continue_does_not_announce_a_dismissal_that_already_happened() {
        let state = StateManager::new();
        let mut game = game_the_board_dismisses_today(false);
        game.manager.fire("2025-06-10");
        state.set_game(game);
        state.set_stats_state(StatsState::default());

        let response =
            super::advance_time_with_blockers_internal(&state, "delegate", true).unwrap();

        assert_eq!(response.action, "advanced");
    }

    /// Given the user's season is complete,
    /// When the digest asks for another day,
    /// Then nothing is played: it answers "season_complete" with the clock where it was.
    #[test]
    fn the_digest_does_not_play_past_a_completed_season() {
        let state = StateManager::new();
        state.set_game(game_whose_season_has_just_ended());
        state.set_stats_state(StatsState::default());

        let response = super::advance_one_day_internal(&state, true).unwrap();

        assert_eq!(response["action"], "season_complete", "{response}");
        assert_eq!(clock_date(&state), "2025-06-15");
    }

    /// Given an unemployed manager and a world whose domestic ladders have all played out,
    /// When the digest asks for another day,
    /// Then it stops there too: waiting months for a match in a finished season is not an option.
    #[test]
    fn the_digest_does_not_play_an_unemployed_managers_world_past_its_season() {
        let state = StateManager::new();
        let mut game = game_whose_season_has_just_ended();
        game.manager.fire("2025-06-10");
        state.set_game(game);
        state.set_stats_state(StatsState::default());
        let over = state
            .get_game(ofm_core::end_of_season::is_season_complete)
            .unwrap();
        assert!(over, "the fixture is a finished world: {over}");

        let response = super::advance_one_day_internal(&state, true).unwrap();

        assert_eq!(response["action"], "season_complete", "{response}");
        assert_eq!(clock_date(&state), "2025-06-15");
    }

    /// Given the next match falls on exactly the 60th day,
    /// When "continue to the next event" has used its 60 days,
    /// Then it has arrived: the cap does not hide a match that is today.
    #[test]
    fn continue_to_the_next_event_arrives_when_the_sixtieth_day_is_the_match_day() {
        let state = StateManager::new();
        state.set_game(game_whose_next_match_is_in(60));
        state.set_stats_state(StatsState::default());

        let response = super::advance_to_next_event_internal(&state).unwrap();

        assert_eq!(response["action"], "arrived", "{response}");
        assert_eq!(response["days_skipped"], 60);
    }

    /// Given the user's season is complete,
    /// When "continue to the next event" is asked for,
    /// Then it stops at once as "season_complete" and plays nothing.
    #[test]
    fn continue_to_the_next_event_stops_at_a_completed_season() {
        let state = StateManager::new();
        state.set_game(game_whose_season_has_just_ended());
        state.set_stats_state(StatsState::default());

        let response = super::advance_to_next_event_internal(&state).unwrap();

        assert_eq!(response["action"], "season_complete", "{response}");
        assert_eq!(response["days_skipped"], 0);
        assert_eq!(clock_date(&state), "2025-06-15");
    }
}
