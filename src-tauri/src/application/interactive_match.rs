//! Application layer of the interactive match: start, advance, command, read and finish.
//!
//! Every function takes only the `StateManager`, so the Tauri commands stay thin adapters over
//! them. The football lives in `ofm_core::interactive_match` (the M12 session and its
//! controller); the career is changed only by `finish_interactive_match_internal`, which hands
//! the report to the one finalisation every match uses (`finish_spatial_match`).
//!
//! Errors are translation keys: the player sees them.

use log::info;
use ofm_core::interactive_match::{
    self, live_frames::LiveFrame, AdvanceOutcome, AdvanceRequest, FixtureIdentity,
    InteractiveMatch, InteractiveView, KeyEvent, OrderReceipt, StopReason, UserCommand,
};
use ofm_core::state::StateManager;
use serde::Serialize;

use super::live_match::{finish_spatial_match, FinishLiveMatchResponse};

const NO_ACTIVE_MATCH: &str = "be.error.interactive.noActiveMatch";

/// What the screen needs after any call: the state, and the key events it has not shown yet.
#[derive(Debug, Clone, Serialize)]
pub struct InteractiveSnapshot {
    pub view: InteractiveView,
    pub events: Vec<KeyEvent>,
    /// Ask for events from here next time.
    pub next_event_cursor: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdvanceSnapshot {
    pub stop: StopReason,
    pub snapshot: InteractiveSnapshot,
    /// The frames of the stretch just played, read from the engine's world; empty unless asked for.
    pub frames: Vec<LiveFrame>,
}

#[derive(Debug, Clone, Serialize)]
pub struct OrderSnapshot {
    pub receipt: OrderReceipt,
    pub snapshot: InteractiveSnapshot,
}

fn snapshot_of(m: &InteractiveMatch, cursor: usize) -> Result<InteractiveSnapshot, String> {
    let view = m.view().ok_or("be.error.interactive.alreadyCompleted")?;
    let (events, next_event_cursor) = m.events_since(cursor);
    Ok(InteractiveSnapshot {
        view,
        events,
        next_event_cursor,
    })
}

fn with_match<R>(
    state: &StateManager,
    f: impl FnOnce(&mut InteractiveMatch) -> Result<R, String>,
) -> Result<R, String> {
    state
        .with_interactive_match(f)
        .ok_or_else(|| NO_ACTIVE_MATCH.to_string())?
}

/// The fixture the live session has selected: the one identity every match of the day is
/// finalised against.
fn live_identity(state: &StateManager) -> Option<FixtureIdentity> {
    state.with_live_match(|session| FixtureIdentity {
        fixture_index: session.fixture_index,
        competition_id: session.competition_id.clone(),
        fixture_id: session.fixture_id.clone(),
    })
}

/// Starts the interactive match of the fixture the live session has selected. Starting twice
/// returns the match already under way (a double click starts nothing new), but only if it is
/// the match of the fixture selected now: one left over from another fixture is discarded.
pub fn start_interactive_match_internal(
    state: &StateManager,
) -> Result<InteractiveSnapshot, String> {
    let _operation = super::live_session::operation();
    info!("[cmd] start_interactive_match");
    let identity = live_identity(state).ok_or("be.error.noActiveLiveMatch")?;
    if let Some(existing) = state.with_interactive_match(|m| {
        (m.identity() == &identity).then(|| {
            m.reset_frame_sampling();
            snapshot_of(m, 0)
        })
    }) {
        if let Some(snapshot) = existing {
            return snapshot;
        }
        drop(state.take_interactive_match());
    }
    let started = state
        .get_game(|game| {
            InteractiveMatch::start(game, identity, &interactive_match::new_session_id())
        })
        .ok_or("be.error.noActiveGameSession")?
        .map_err(|e| e.translation_key())?;
    let snapshot = snapshot_of(&started, 0)?;
    state.set_interactive_match(started);
    Ok(snapshot)
}

pub fn get_interactive_match_state_internal(
    state: &StateManager,
    event_cursor: usize,
) -> Result<InteractiveSnapshot, String> {
    with_match(state, |m| snapshot_of(m, event_cursor))
}

/// Plays on. The computer-managed sides are consulted inside; the manager's own side is only
/// ever changed by his orders (or the assistant's, if he has handed the match over). With
/// `capture_frames` the answer also carries the frames of the stretch (the 2D screen asks for
/// them; the match played is the same either way).
pub fn advance_interactive_match_internal(
    state: &StateManager,
    request: AdvanceRequest,
    event_cursor: usize,
    capture_frames: bool,
) -> Result<AdvanceSnapshot, String> {
    with_match(state, |m| {
        let AdvanceOutcome { stop, frames, .. } = if capture_frames {
            m.advance_capturing(request)
        } else {
            m.advance(request)
        }
        .map_err(|e| e.translation_key())?;
        Ok(AdvanceSnapshot {
            stop,
            snapshot: snapshot_of(m, event_cursor)?,
            frames,
        })
    })
}

pub fn submit_match_command_internal(
    state: &StateManager,
    command: UserCommand,
    event_cursor: usize,
) -> Result<OrderSnapshot, String> {
    with_match(state, |m| {
        let receipt = m.submit(command).map_err(|e| e.translation_key())?;
        Ok(OrderSnapshot {
            receipt,
            snapshot: snapshot_of(m, event_cursor)?,
        })
    })
}

/// Pauses or resumes the clock. A paused match still takes orders.
pub fn set_interactive_pause_internal(
    state: &StateManager,
    paused: bool,
    event_cursor: usize,
) -> Result<InteractiveSnapshot, String> {
    with_match(state, |m| {
        if paused { m.pause() } else { m.resume() }.map_err(|e| e.translation_key())?;
        snapshot_of(m, event_cursor)
    })
}

/// Hands the player's side to the assistant, or takes it back.
pub fn set_interactive_assistant_internal(
    state: &StateManager,
    active: bool,
    event_cursor: usize,
) -> Result<InteractiveSnapshot, String> {
    with_match(state, |m| {
        m.set_assistant(active).map_err(|e| e.translation_key())?;
        snapshot_of(m, event_cursor)
    })
}

/// Applies the finished match to the career through the one finalisation every match uses.
///
/// A match that has not reached full time is refused, never finalised as if it had. If the
/// report cannot be applied (a stale fixture), the finished match is kept so the player can
/// try again, and the career is unchanged.
pub fn finish_interactive_match_internal(
    state: &StateManager,
) -> Result<FinishLiveMatchResponse, String> {
    let _operation = super::live_session::operation();
    info!("[cmd] finish_interactive_match");
    let mut interactive = state
        .take_interactive_match()
        .ok_or_else(|| NO_ACTIVE_MATCH.to_string())?;
    // A match that belongs to another fixture than the one now selected must never be applied
    // to it: its teams and score would land on the wrong fixture.
    if live_identity(state).as_ref() != Some(interactive.identity()) {
        return Err(NO_ACTIVE_MATCH.to_string());
    }
    let report = match interactive.complete() {
        Ok(report) => report.clone(),
        Err(error) => {
            state.set_interactive_match(interactive);
            return Err(error.translation_key());
        }
    };
    match finish_spatial_match(state, report) {
        Ok(response) => Ok(response),
        Err(error) => {
            state.set_interactive_match(interactive);
            Err(error)
        }
    }
}

/// After a career is loaded: resumes the match it was saved in the middle of, if any.
///
/// Nothing here can fail the load. A stored match that is stale (its fixture has been played), or
/// that cannot be trusted (another version, altered, or not reproducible by this engine), is
/// discarded; for the untrustworthy kinds the player is told once, and the fixture is still
/// scheduled, so the match can be played from kick-off.
pub fn restore_saved_match(
    state: &StateManager,
    saves: &mut db::save_manager::SaveManager,
    save_id: &str,
) {
    use ofm_core::interactive_match::saved;
    state.set_restore_notice(None);
    let stored = match saves.load_interactive_match(save_id) {
        Ok(Some(stored)) => stored,
        Ok(None) => return,
        Err(error) => {
            log::warn!("[restore] could not read the stored match: {error}");
            return;
        }
    };
    let discarded = || {
        state.set_restore_notice(Some(
            saved::RestoreProblem::Unusable.translation_key().into(),
        ))
    };
    let Ok(stored) = stored else {
        discarded();
        return;
    };
    let Ok((baselines, interactive)) = saved::decode(&stored.payload) else {
        discarded();
        return;
    };
    let identity = interactive.identity().clone();
    if identity.competition_id != stored.competition_id || identity.fixture_id != stored.fixture_id
    {
        discarded();
        return;
    }
    // The rules the match was started with must be the ones the bracket holds now. Checked before
    // anything is rebuilt: refusing here changes nothing, and the fixture starts from kick-off.
    if state
        .get_game(|game| saved::check_against_career(&interactive, game))
        .is_some_and(|verdict| verdict.is_err())
    {
        discarded();
        return;
    }
    // Rebuilding the live session is idempotent for the day's other fixtures (already played). A
    // fixture that is no longer scheduled means the match was finished: nothing to resume.
    if super::live_match::start_live_match_with_identity(
        state,
        identity.fixture_index,
        "live",
        false,
        Some(&identity.competition_id),
        Some(&identity.fixture_id),
    )
    .is_err()
    {
        return;
    }
    state.with_live_match(|session| baselines.apply(session));
    state.set_interactive_match(interactive);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::live_match::start_live_match_with_identity;
    use crate::commands::spatial_match::tests::game_with_spatial_fixture;
    use db::save_manager::SaveManager;
    use domain::league::FixtureStatus;
    use domain::team::PlayStyle;
    use ofm_core::game::Game;
    use ofm_core::interactive_match::{plan::TacticalChange, AdvanceTarget, UserOrder};
    use tempfile::TempDir;

    const COMPETITION: &str = "competition-m12-1";
    const FIXTURE: &str = "fixture-m12-1";

    fn begin(state: &StateManager) -> InteractiveSnapshot {
        start_live_match_with_identity(state, 0, "live", false, Some(COMPETITION), Some(FIXTURE))
            .expect("the live session that carries the fixture identity");
        start_interactive_match_internal(state).expect("interactive start")
    }

    fn advance(state: &StateManager, target: AdvanceTarget) -> AdvanceSnapshot {
        advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target,
                stop_at_key_events: false,
            },
            0,
            false,
        )
        .expect("advance")
    }

    /// Generous for a match of two halves: a request that never reaches the break fails the test.
    const MAX_STRETCHES: usize = 50;

    fn to_halftime(state: &StateManager) {
        for _ in 0..MAX_STRETCHES {
            let out = advance(state, AdvanceTarget::ToEnd);
            match out.stop {
                StopReason::PeriodBreak => return,
                StopReason::Finished => panic!("the match ended before the break"),
                _ => {}
            }
        }
        panic!("no break within {MAX_STRETCHES} stretches");
    }

    fn to_full_time(state: &StateManager) {
        for _ in 0..MAX_STRETCHES {
            if advance(state, AdvanceTarget::ToEnd).stop == StopReason::Finished {
                return;
            }
        }
        panic!("no full time within {MAX_STRETCHES} stretches");
    }

    fn snapshot(state: &StateManager) -> InteractiveSnapshot {
        get_interactive_match_state_internal(state, 0).expect("state")
    }

    fn order(state: &StateManager, id: &str, order: UserOrder) -> OrderSnapshot {
        let revision = snapshot(state).view.session.revision;
        submit_match_command_internal(
            state,
            UserCommand {
                command_id: id.into(),
                expected_revision: revision,
                order,
            },
            0,
        )
        .expect("order")
    }

    fn standings_played(game: &Game) -> u32 {
        game.competitions[0]
            .standings
            .iter()
            .map(|s| s.played)
            .sum()
    }

    /// A starter and a bench player of the user's side, both outfield.
    fn legal_swap(view: &InteractiveView) -> (String, String) {
        // the engine's position type is not this crate's to name: read it by its Debug name
        let off = view
            .session
            .home
            .on_pitch
            .iter()
            .find(|p| !format!("{:?}", p.role).contains("Gk"))
            .expect("an outfield starter");
        let on = view
            .session
            .home
            .bench
            .iter()
            .find(|p| !format!("{:?}", p.natural_position).contains("Gk"))
            .expect("an outfield substitute");
        (off.id.0.clone(), on.id.0.clone())
    }

    /// Given a real saved career and its fixture,
    /// When the user plays it interactively (halftime, a mentality change, a legal substitution,
    /// full time) and it is finalised through the canonical path,
    /// Then the fixture, table, appearances and report are written exactly once, nothing was
    /// written before finalisation, the substitution is in the record, and a fresh SQLite reload
    /// reads the same career. A second finish changes nothing.
    #[test]
    fn a_managed_match_is_finalised_once_and_survives_a_reload() {
        let directory = TempDir::new().expect("saves directory");
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "interactive").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);

        let start = begin(&state);
        assert_eq!(start.view.session.clock_ms, 0);

        to_halftime(&state);
        let at_break = snapshot(&state);
        assert!(at_break.view.session.clock_ms > 0);
        let before = state
            .get_game(|g| {
                (
                    standings_played(g),
                    g.competitions[0].fixtures[0].status.clone(),
                )
            })
            .unwrap();
        assert_eq!(
            before,
            (0, FixtureStatus::Scheduled),
            "nothing is written before finalisation"
        );

        let tactics = order(
            &state,
            "mentality",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
        );
        assert!(tactics.receipt.accepted, "{:?}", tactics.receipt);
        assert_eq!(tactics.snapshot.view.home_plan.style, PlayStyle::Attacking);

        let (off, on) = legal_swap(&tactics.snapshot.view);
        let swap = order(
            &state,
            "swap",
            UserOrder::Substitute {
                player_off_id: off.clone(),
                player_on_id: on.clone(),
            },
        );
        assert!(
            swap.receipt.accepted && swap.receipt.queued,
            "{:?}",
            swap.receipt
        );

        to_full_time(&state);
        let end = snapshot(&state);
        assert!(end.view.session.finished);
        assert!(end.view.session.home.on_pitch.iter().any(|p| p.id.0 == on));
        assert!(end.view.session.home.used.iter().any(|p| p.id.0 == off));
        let score = (end.view.session.score_home, end.view.session.score_away);
        let home_swaps = end
            .events
            .iter()
            .filter_map(|e| serde_json::to_value(&e.event).ok())
            .filter(|v| v["type"] == "substitution" && v["side"] == "home")
            .count();
        assert_eq!(
            home_swaps, 1,
            "the manager's substitution is one canonical event"
        );

        // still nothing in the career: the standings move only at finalisation
        assert_eq!(state.get_game(standings_played).unwrap(), 0);

        let finalised = finish_interactive_match_internal(&state).expect("canonical finalisation");
        let game = &finalised.game;
        let fixture = &game.competitions[0].fixtures[0];
        assert_eq!(fixture.status, FixtureStatus::Completed);
        let result = fixture.result.as_ref().expect("a stored result");
        assert_eq!((result.home_goals, result.away_goals), (score.0, score.1));
        assert_eq!(
            standings_played(game),
            2,
            "both clubs have one league match"
        );
        let appearances = |id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .map_or(0, |p| p.stats.appearances)
        };
        assert!(appearances(&off) >= 1, "the player who went off played");
        assert!(appearances(&on) >= 1, "the substitute played");
        let report = result.report.as_ref().expect("a compact report");
        let swaps: Vec<_> = report
            .events
            .iter()
            .filter(|e| e.event_type == "Substitution" && e.side == "Home")
            .collect();
        assert_eq!(
            swaps.len(),
            1,
            "the manager's substitution is in the stored record exactly once"
        );
        let ids = [
            swaps[0].player_id.as_deref(),
            swaps[0].secondary_player_id.as_deref(),
        ];
        assert!(ids.contains(&Some(off.as_str())) && ids.contains(&Some(on.as_str())));

        // fatigue persists, and substitutions change who carries it: the player who played
        // the whole match is more worn than the substitute, who is more worn than a man who
        // never left the bench
        let condition = |id: &str| {
            game.players
                .iter()
                .find(|p| p.id == id)
                .map(|p| p.condition)
        };
        let full_match = end
            .view
            .session
            .home
            .on_pitch
            .iter()
            .filter(|p| p.id.0 != on)
            .max_by(|a, b| a.minutes_played.total_cmp(&b.minutes_played))
            .map(|p| p.id.0.clone())
            .expect("a player who played throughout");
        let unused = end
            .view
            .session
            .home
            .bench
            .first()
            .map(|p| p.id.0.clone())
            .expect("a substitute who never came on");
        let (worn, sub, rested) = (
            condition(&full_match).expect("full-match player"),
            condition(&on).expect("substitute"),
            condition(&unused).expect("unused substitute"),
        );
        assert!(
            worn < sub,
            "90 minutes ({worn}) wear a player more than a half ({sub})"
        );
        assert!(
            sub <= rested,
            "a half ({sub}) costs more than none ({rested})"
        );

        // goals credited to players add up to the score, except the own goals, which count for the other
        // side and are credited to nobody (the stored record names the player who scored them)
        let credited: u32 = game.players.iter().map(|p| p.stats.goals).sum();
        let own_goals = report
            .events
            .iter()
            .filter(|e| e.event_type == "Goal" && e.own_goal_by.is_some())
            .count() as u32;
        assert_eq!(
            credited + own_goals,
            u32::from(result.home_goals) + u32::from(result.away_goals)
        );

        // the interactive state is gone; finishing again must not process the fixture twice
        assert!(state.with_interactive_match(|_| ()).is_none());
        assert_eq!(
            finish_interactive_match_internal(&state).unwrap_err(),
            "be.error.interactive.noActiveMatch"
        );
        assert_eq!(state.get_game(standings_played).unwrap(), 2);

        saves
            .save_game(&finalised.game, &save_id)
            .expect("save the career");
        drop(saves);
        let mut reader = SaveManager::init(directory.path()).expect("fresh reader");
        let reloaded = reader.load_game(&save_id).expect("reload");
        let fixture = &reloaded.competitions[0].fixtures[0];
        assert_eq!(fixture.status, FixtureStatus::Completed);
        let stored = fixture.result.as_ref().expect("persisted result");
        assert_eq!(
            (stored.home_goals, stored.away_goals),
            (result.home_goals, result.away_goals)
        );
        assert_eq!(standings_played(&reloaded), 2);
        assert!(reloaded
            .players
            .iter()
            .any(|p| p.id == on && p.stats.appearances >= 1));
    }

    /// Given a managed M12 match played to full time with a substitution,
    /// When it is finalised through the canonical path, saved and read back by a fresh reader,
    /// Then the stored compact report carries the team statistics the canonical timeline shows
    /// (shots, corners, fouls, cards) and still carries them after the reload, because the
    /// post-match page reads them from there and from nowhere else.
    #[test]
    fn the_stored_report_of_a_managed_match_agrees_with_its_timeline_and_survives_a_reload() {
        let directory = TempDir::new().expect("saves directory");
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "interactive").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);

        begin(&state);
        to_halftime(&state);
        let (off, on) = legal_swap(&snapshot(&state).view);
        let swap = order(
            &state,
            "swap",
            UserOrder::Substitute {
                player_off_id: off,
                player_on_id: on,
            },
        );
        assert!(swap.receipt.accepted, "{:?}", swap.receipt);
        to_full_time(&state);
        let end = snapshot(&state);
        let timeline: Vec<serde_json::Value> = end
            .events
            .iter()
            .filter_map(|e| serde_json::to_value(&e.event).ok())
            .collect();
        let count = |kind: &str, side: &str| {
            timeline
                .iter()
                .filter(|v| v["type"] == kind && v["side"] == side)
                .count() as u16
        };

        let finalised = finish_interactive_match_internal(&state).expect("finalisation");
        saves
            .save_game(&finalised.game, &save_id)
            .expect("save the career");
        drop(saves);
        let mut reader = SaveManager::init(directory.path()).expect("fresh reader");
        let reloaded = reader.load_game(&save_id).expect("reload");

        for (label, game) in [("finalised", &finalised.game), ("reloaded", &reloaded)] {
            let result = game.competitions[0].fixtures[0]
                .result
                .as_ref()
                .expect("a stored result");
            let report = result.report.as_ref().expect("a compact report");
            for (side, stats) in [("home", &report.home_stats), ("away", &report.away_stats)] {
                assert_eq!(stats.shots, count("shot", side), "{label} {side} shots");
                assert_eq!(
                    stats.corners,
                    count("corner", side),
                    "{label} {side} corners"
                );
                assert_eq!(stats.fouls, count("foul", side), "{label} {side} fouls");
                assert!(
                    stats.shots_on_target <= stats.shots,
                    "{label} {side}: on target cannot exceed shots"
                );
            }
            assert!(
                report.home_stats.shots + report.away_stats.shots
                    > u16::from(result.home_goals + result.away_goals),
                "{label}: a real match has more shots than goals"
            );
        }
        let record = serde_json::to_string_pretty(
            reloaded.competitions[0].fixtures[0]
                .result
                .as_ref()
                .unwrap(),
        )
        .unwrap();
        // The record the frontend fixture is made from: written only when asked.
        if let Ok(path) = std::env::var("OFM_WRITE_MATCH_FIXTURE") {
            std::fs::write(path, format!("{record}\n")).unwrap();
        }
        // The frontend test reads the committed copy as a real match. If the exporter's record has
        // moved (a field added to the report, say) the copy is stale and the frontend would be
        // tested against a shape the backend no longer writes.
        let committed = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/components/match/fixtures/managedMatchResult.json"
        ))
        .expect("the committed managed-match fixture");
        let (committed, exported): (serde_json::Value, serde_json::Value) = (
            serde_json::from_str(&committed).unwrap(),
            serde_json::from_str(&record).unwrap(),
        );
        assert_eq!(
            committed, exported,
            "managedMatchResult.json is stale: regenerate it with \
             OFM_WRITE_MATCH_FIXTURE=<repo>/src/components/match/fixtures/managedMatchResult.json \
             cargo test --lib the_stored_report_of_a_managed_match"
        );
    }

    /// Given a match that has not reached full time,
    /// When it is finished,
    /// Then it is refused with a key, the career is untouched, and the match can still be played.
    #[test]
    fn a_partial_match_is_never_finalised() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        advance(&state, AdvanceTarget::ForMinutes(20));

        assert_eq!(
            finish_interactive_match_internal(&state).unwrap_err(),
            "be.error.interactive.notFinished"
        );
        let (played, status) = state
            .get_game(|g| {
                (
                    standings_played(g),
                    g.competitions[0].fixtures[0].status.clone(),
                )
            })
            .unwrap();
        assert_eq!((played, status), (0, FixtureStatus::Scheduled));
        assert!(
            state.with_live_match(|_| ()).is_some(),
            "the live session is kept"
        );
        advance(&state, AdvanceTarget::ForMinutes(5));
        to_full_time(&state);
        assert!(finish_interactive_match_internal(&state).is_ok());
    }

    /// Given a finished match whose fixture was completed elsewhere meanwhile,
    /// When it is finished,
    /// Then finalisation is refused with the usual key, the career gets no second result, and
    /// the finished match is kept: put the fixture right and the same result can be applied.
    #[test]
    fn a_failed_finalisation_keeps_the_finished_match_for_a_retry() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        to_full_time(&state);
        state
            .update_game(|g| g.competitions[0].fixtures[0].status = FixtureStatus::Completed)
            .unwrap();

        let error = finish_interactive_match_internal(&state).unwrap_err();
        assert_eq!(error, "be.error.liveMatch.fixtureNotScheduled");
        assert_eq!(state.get_game(standings_played).unwrap(), 0);
        assert!(state.with_interactive_match(|_| ()).is_some());
        assert!(state.with_live_match(|_| ()).is_some());

        state
            .update_game(|g| g.competitions[0].fixtures[0].status = FixtureStatus::Scheduled)
            .unwrap();
        assert!(finish_interactive_match_internal(&state).is_ok());
        assert_eq!(state.get_game(standings_played).unwrap(), 2);
    }

    /// Given a finished match,
    /// When two requests finish it at the same moment,
    /// Then exactly one applies it and the table moves once.
    #[test]
    fn two_simultaneous_finishes_apply_the_match_once() {
        let state = std::sync::Arc::new(StateManager::new());
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        to_full_time(&state);
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let state = std::sync::Arc::clone(&state);
                std::thread::spawn(move || finish_interactive_match_internal(&state))
            })
            .collect();
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
        assert_eq!(state.get_game(standings_played).unwrap(), 2);
    }

    /// Given a match under way, a retry of the same start,
    /// Then it returns the same match instead of starting another, and a command addressed to
    /// nothing is refused with a key.
    #[test]
    fn starting_twice_returns_the_match_in_progress() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        let first = begin(&state);
        advance(&state, AdvanceTarget::ForMinutes(3));
        let again = start_interactive_match_internal(&state).unwrap();
        assert_eq!(again.view.session.session_id, first.view.session.session_id);
        assert!(
            again.view.session.clock_ms > 0,
            "the same match, not a new one"
        );

        let none = StateManager::new();
        assert_eq!(
            get_interactive_match_state_internal(&none, 0).unwrap_err(),
            "be.error.interactive.noActiveMatch"
        );
    }

    /// Given a career where the match cannot be built,
    /// When an interactive start is requested,
    /// Then it fails with a translation key and leaves the career and the live session as they were.
    #[test]
    fn a_match_that_cannot_start_leaves_the_pre_match_state() {
        let state = StateManager::new();
        let mut game = game_with_spatial_fixture();
        game.players
            .retain(|p| p.team_id.as_deref() != Some("away"));
        state.set_game(game);
        let live = start_live_match_with_identity(
            &state,
            0,
            "live",
            false,
            Some(COMPETITION),
            Some(FIXTURE),
        );
        if let Err(error) = live {
            // the classic session refuses an empty squad before M12 is asked: still a key
            assert!(error.starts_with("be.error."), "{error}");
            assert!(state.with_interactive_match(|_| ()).is_none());
            assert_eq!(state.get_game(standings_played).unwrap(), 0);
            return;
        }
        let error = start_interactive_match_internal(&state).unwrap_err();
        assert!(error.starts_with("be.error."), "{error}");
        assert!(state.with_interactive_match(|_| ()).is_none());
        assert!(state.with_live_match(|_| ()).is_some());
        assert_eq!(state.get_game(standings_played).unwrap(), 0);
    }

    /// Given an interactive match for one fixture and a live session that now identifies
    /// another,
    /// When the match is resumed, played out and finished,
    /// Then it is never resumed or applied to the other fixture: start discards it, finish
    /// refuses it, and the career is untouched.
    #[test]
    fn a_match_of_another_fixture_is_never_resumed_or_applied() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        to_full_time(&state);
        state
            .with_live_match(|session| session.fixture_id = "another-fixture".to_string())
            .expect("a live session");

        // finishing: refused, nothing applied
        assert_eq!(
            finish_interactive_match_internal(&state).unwrap_err(),
            "be.error.interactive.noActiveMatch"
        );
        assert_eq!(
            state.get_game(standings_played).unwrap(),
            0,
            "nothing was applied"
        );
        assert!(
            state.with_interactive_match(|_| ()).is_none(),
            "the stale match is gone"
        );

        // starting: a stale match still in the slot is discarded, not handed back
        state.set_game(game_with_spatial_fixture());
        let original = {
            state.with_live_match(|session| session.fixture_id = FIXTURE.to_string());
            begin_without_live(&state)
        };
        state.with_live_match(|session| session.fixture_id = "yet-another".to_string());
        let error = start_interactive_match_internal(&state).unwrap_err();
        assert!(error.starts_with("be.error."), "{error}");
        assert!(
            state.with_interactive_match(|_| ()).is_none(),
            "the match of {} was not resumed for another fixture",
            original.view.session.session_id
        );
    }

    /// Starts the interactive match for a live session that already exists.
    fn begin_without_live(state: &StateManager) -> InteractiveSnapshot {
        start_interactive_match_internal(state).expect("interactive start")
    }

    /// Given an interactive match under way,
    /// When the day's match is finished another way (the classic finish),
    /// Then the interactive match is discarded with it: it cannot be applied a second time.
    #[test]
    fn finishing_the_match_another_way_discards_the_interactive_one() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        advance(&state, AdvanceTarget::ForMinutes(10));
        crate::application::live_match::finish_live_match(&state).expect("classic finish");
        assert!(state.with_interactive_match(|_| ()).is_none());
        assert_eq!(
            finish_interactive_match_internal(&state).unwrap_err(),
            "be.error.interactive.noActiveMatch"
        );
        assert_eq!(
            state.get_game(standings_played).unwrap(),
            2,
            "applied once, by the classic path"
        );
    }

    /// Given a match under way,
    /// When it is paused, advanced and resumed,
    /// Then a paused match does not move (and says so), it still takes orders, and resuming
    /// lets the clock run again.
    #[test]
    fn a_paused_match_stands_still_but_takes_orders() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        advance(&state, AdvanceTarget::ForMinutes(5));
        let paused = set_interactive_pause_internal(&state, true, 0).unwrap();
        assert!(paused.view.session.paused);
        let clock = paused.view.session.clock_ms;

        let still = advance(&state, AdvanceTarget::ForMinutes(10));
        assert_eq!(still.stop, StopReason::Paused);
        assert_eq!(
            still.snapshot.view.session.clock_ms, clock,
            "the clock did not move"
        );

        let answer = order(
            &state,
            "while-paused",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Defensive),
                ..Default::default()
            }),
        );
        assert!(answer.receipt.accepted, "{:?}", answer.receipt);

        set_interactive_pause_internal(&state, false, 0).unwrap();
        let moving = advance(&state, AdvanceTarget::ForMinutes(2));
        assert!(moving.snapshot.view.session.clock_ms > clock);
    }

    /// Given a club that has not delegated match-day tactics,
    /// When the assistant is switched on,
    /// Then it is refused with its key and the match is unaffected.
    #[test]
    fn the_assistant_is_refused_without_delegation() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        assert_eq!(
            set_interactive_assistant_internal(&state, true, 0).unwrap_err(),
            "be.error.interactive.assistantNotDelegated"
        );
        assert!(!snapshot(&state).view.assistant_active);
    }

    /// Given an illegal substitution (a goalkeeper coming on for an outfield player),
    /// When it is ordered,
    /// Then the engine's reason comes back, nothing is queued, and the order is not repeated
    /// when retried with the same id.
    #[test]
    fn an_illegal_substitution_is_refused_with_its_reason() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        // the engine knows who its goalkeeper is once play has started
        advance(&state, AdvanceTarget::ForMinutes(1));
        let view = snapshot(&state).view;
        let off = view
            .session
            .home
            .on_pitch
            .iter()
            .find(|p| !format!("{:?}", p.role).contains("Gk"))
            .expect("an outfield starter")
            .id
            .0
            .clone();
        let keeper = view
            .session
            .home
            .bench
            .iter()
            .find(|p| format!("{:?}", p.natural_position).contains("Gk"))
            .expect("a goalkeeper on the bench")
            .id
            .0
            .clone();
        let swap = || UserOrder::Substitute {
            player_off_id: off.clone(),
            player_on_id: keeper.clone(),
        };
        let first = order(&state, "illegal", swap());
        assert!(!first.receipt.accepted);
        assert_eq!(
            first.receipt.rejection.as_deref(),
            Some("goalkeeper_mismatch")
        );
        assert!(first
            .snapshot
            .view
            .session
            .home
            .pending_substitutions
            .is_empty());

        let retry = order(&state, "illegal", swap());
        assert!(retry.receipt.duplicate);
        assert_eq!(
            retry.receipt.rejection.as_deref(),
            Some("goalkeeper_mismatch")
        );
    }

    // ------------------------------------------------------------- saved mid-match

    /// A career with a saved id on disk and a match played to 20 minutes.
    fn career_mid_match(directory: &TempDir) -> (StateManager, SaveManager, String) {
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "mid-match").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);
        begin(&state);
        advance(&state, AdvanceTarget::ForMinutes(20));
        (state, saves, save_id)
    }

    /// Reloads the career through the same function `load_game` and the MCP load call, into a
    /// fresh application state.
    fn reload(saves: &mut SaveManager, save_id: &str) -> StateManager {
        let state = StateManager::new();
        crate::application::career::load_saved_career(&state, saves, save_id, None).expect("load");
        state
    }

    /// Given a match 20 minutes in with an accepted order,
    /// When the career is saved and reloaded into a fresh state,
    /// Then the same match is there (clock, score, tactics), it plays on to a result, the fixture is
    /// finalised exactly once, and a later save holds no checkpoint.
    #[test]
    fn a_match_saved_in_progress_resumes_and_finishes_once() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        let tactics = order(
            &state,
            "mentality",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
        );
        assert!(tactics.receipt.accepted);
        let before = snapshot(&state).view;
        crate::application::saving::persist_active_game(&state, &mut saves)
            .expect("a match in progress can be saved");

        let resumed = reload(&mut saves, &save_id);
        assert!(resumed.take_restore_notice().is_none());
        let after = snapshot(&resumed).view;
        assert_eq!(after.session.clock_ms, before.session.clock_ms);
        assert_eq!(after.session.score_home, before.session.score_home);
        assert_eq!(after.home_plan.style, PlayStyle::Attacking);

        to_full_time(&resumed);
        let finished = finish_interactive_match_internal(&resumed).expect("finishes");
        let _ = finished;
        assert_eq!(
            resumed
                .get_game(|g| g.competitions[0].fixtures[0].status.clone())
                .unwrap(),
            FixtureStatus::Completed
        );
        assert!(
            finish_interactive_match_internal(&resumed).is_err(),
            "no second finalisation"
        );

        crate::application::saving::persist_active_game(&resumed, &mut saves).expect("save");
        assert!(saves.load_interactive_match(&save_id).unwrap().is_none());
        // nothing large is kept: an interactive match records no frames and stores no replay
        assert!(
            saves
                .load_match_replay(&save_id, COMPETITION, FIXTURE)
                .map(|replay| replay.is_none())
                .unwrap_or(true),
            "no positional replay is stored for an interactive match"
        );
    }

    fn half_time_talk(state: &StateManager) -> crate::application::interactions::Outcome {
        use crate::application::interactions::{commit, offer, Request};
        use domain::interactions::{Choice, InteractionKind};
        let request = Request {
            kind: InteractionKind::HalfTimeTalk,
            competition_id: None,
            fixture_id: None,
        };
        let offered = offer(state, &request).expect("offer");
        let topic = offered.topics.first().expect("a topic");
        let choice = Choice {
            topic: topic.id.clone(),
            option: topic.options[0].clone(),
        };
        commit(state, &request, &[choice], false).expect("held").0
    }

    fn final_events(state: &StateManager) -> Vec<KeyEvent> {
        to_full_time(state);
        state
            .with_interactive_match(|m| m.events_since(0).0)
            .expect("a match")
    }

    /// Given a half-time talk in a managed match, saved and reloaded at the break
    /// When both the original and the reloaded match play to full time
    /// Then they are the same match, the reloaded one still carries the words, and the record says
    ///      they reached the second half.
    #[test]
    fn a_half_time_talk_survives_a_save_and_reload() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        to_halftime(&state);
        let outcome = half_time_talk(&state);
        assert_eq!(
            outcome.match_effect,
            Some(domain::interactions::MatchEffect::SecondHalf)
        );
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");

        let resumed = reload(&mut saves, &save_id);

        assert!(resumed.take_restore_notice().is_none());
        assert_eq!(
            resumed
                .get_game(|g| g.interactions.records.last().and_then(|r| r.match_effect))
                .flatten(),
            Some(domain::interactions::MatchEffect::SecondHalf)
        );
        assert_eq!(final_events(&resumed), final_events(&state));
    }

    /// Given a half-time talk that loses the race with play resuming
    /// Then it is refused and no command reaches the match.
    #[test]
    fn a_half_time_talk_that_arrives_after_play_resumes_reaches_nobody() {
        use crate::application::interactions::{commit_after, offer, Request};
        use domain::interactions::{Choice, InteractionKind};
        let state = fresh_state();
        begin(&state);
        to_halftime(&state);
        let request = Request {
            kind: InteractionKind::HalfTimeTalk,
            competition_id: None,
            fixture_id: None,
        };
        let offered = offer(&state, &request).expect("offer");
        let topic = offered.topics.first().expect("a topic");
        let choice = Choice {
            topic: topic.id.clone(),
            option: topic.options[0].clone(),
        };

        let result = commit_after(&state, &request, &[choice], false, || {
            advance(&state, AdvanceTarget::ForMinutes(1));
        });

        assert!(result.is_err(), "accepted after play resumed: {result:?}");
        let commands = state
            .with_interactive_match(|m| {
                m.command_log()
                    .iter()
                    .filter(|e| e.envelope.command.name() == "set_mindset")
                    .count()
            })
            .expect("a match");
        assert_eq!(commands, 0);
    }

    /// Given a match 20 minutes in with an accepted order,
    /// When the player saves and returns to the menu, then reloads the career,
    /// Then the menu path cleared the live state, the same match resumes with the order in force,
    /// and it finishes exactly once.
    #[test]
    fn saving_and_returning_to_the_menu_keeps_the_match_resumable() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        let tactics = order(
            &state,
            "exit-mentality",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
        );
        assert!(tactics.receipt.accepted);
        let before = snapshot(&state).view;

        let saved = crate::application::saving::exit_to_menu(&state, &mut saves)
            .expect("a match in progress does not block the exit save");
        assert!(saved);
        assert!(state.get_game(|_| ()).is_none());
        assert!(
            state.with_live_match(|_| ()).is_none(),
            "the live session is cleared"
        );
        assert!(state.get_save_id().is_none());

        let resumed = reload(&mut saves, &save_id);
        assert!(resumed.take_restore_notice().is_none());
        let after = snapshot(&resumed).view;
        assert_eq!(after.session.clock_ms, before.session.clock_ms);
        assert_eq!(after.session.score_home, before.session.score_home);
        assert_eq!(after.home_plan.style, PlayStyle::Attacking);

        to_full_time(&resumed);
        finish_interactive_match_internal(&resumed).expect("finishes");
        assert!(
            finish_interactive_match_internal(&resumed).is_err(),
            "no second finalisation"
        );
    }

    /// Given a match 20 minutes in with a substitution still waiting for a stoppage and a tactical
    /// order already in force,
    /// When the career is saved, reloaded into a fresh state and played to full time,
    /// Then the waiting substitution is still waiting, comes into force exactly once, the tactical
    /// order is still in force, and no event is recorded twice (the event stream before the save is a
    /// prefix of the one after it, and finalisation, which refuses a duplicated event, succeeds).
    #[test]
    fn a_pending_substitution_and_a_tactical_order_survive_a_reload_without_duplicates() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        let tactics = order(
            &state,
            "press",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
        );
        assert!(tactics.receipt.accepted);
        let (off, on) = legal_swap(&snapshot(&state).view);
        let swap = order(
            &state,
            "swap",
            UserOrder::Substitute {
                player_off_id: off.clone(),
                player_on_id: on.clone(),
            },
        );
        assert!(swap.receipt.accepted, "{:?}", swap.receipt.rejection);
        let before = snapshot(&state);
        let waiting = before.view.session.home.pending_substitutions.clone();
        assert!(
            !waiting.is_empty(),
            "the scenario needs a substitution that is still waiting"
        );
        let events_before = before.next_event_cursor;
        crate::application::saving::persist_active_game(&state, &mut saves)
            .expect("a match with a waiting substitution can be saved");

        let resumed = reload(&mut saves, &save_id);
        assert!(resumed.take_restore_notice().is_none());
        let after = snapshot(&resumed);
        assert_eq!(
            after.view.session.home.pending_substitutions, waiting,
            "the substitution is still waiting, neither lost nor applied early"
        );
        assert_eq!(after.view.home_plan.style, PlayStyle::Attacking);
        assert_eq!(
            after.next_event_cursor, events_before,
            "restoring replays the match without emitting its events a second time"
        );

        to_full_time(&resumed);
        let report_events = snapshot(&resumed);
        let swaps = resumed
            .with_interactive_match(|m| {
                m.view()
                    .map(|v| v.session.home.substitutions_used)
                    .unwrap_or(0)
            })
            .expect("the match");
        assert_eq!(
            swaps, 1,
            "the waiting substitution came into force exactly once"
        );
        assert!(report_events
            .view
            .session
            .home
            .pending_substitutions
            .is_empty());
        finish_interactive_match_internal(&resumed)
            .expect("finalisation refuses a duplicated event, so this proves there is none");
    }

    /// Given interactive matches in which players are injured and sent off by the engine's referee,
    /// When they are finalised through the canonical path,
    /// Then injuries reach the career as injuries on the players hurt (and only on them), every
    /// dismissal is a red card in his season record, and every player sent off is suspended: three
    /// matches for a straight red, one for a second yellow, and nobody else.
    ///
    /// The seeds are scanned until the engine has produced both an injury and a dismissal on its
    /// own (the referee is calibrated to about one dismissal a six or seven matches), so nothing is
    /// forced and the test cannot pass by finding neither.
    #[test]
    fn injuries_and_dismissals_of_an_interactive_match_reach_the_career() {
        let (mut injuries_seen, mut injuries_in_career) = (0, 0);
        let (mut dismissals_seen, mut straight_reds, mut second_yellows) = (0, 0, 0);
        for seed in 1..=150u64 {
            let state = StateManager::new();
            let mut game = game_with_spatial_fixture();
            game.seed = seed;
            let reds_before: u32 = game.players.iter().map(|p| p.stats.red_cards).sum();
            state.set_game(game);
            begin(&state);
            to_full_time(&state);
            let events = snapshot(&state).events;
            let kinds: Vec<serde_json::Value> = events
                .iter()
                .map(|e| serde_json::to_value(&e.event.kind).expect("kind"))
                .collect();
            let injured_in_match: std::collections::BTreeSet<String> = kinds
                .iter()
                .filter(|k| k["type"] == "injury")
                .filter_map(|k| k["player"].as_str().map(str::to_string))
                .collect();
            // (player, colour) of every dismissal; a straight red is `red`, a second caution
            // `second_yellow`
            let dismissals: Vec<(String, String)> = kinds
                .iter()
                .filter(|k| k["type"] == "card" && k["colour"] != "yellow")
                .filter_map(|k| {
                    Some((
                        k["player"].as_str()?.to_string(),
                        k["colour"].as_str()?.to_string(),
                    ))
                })
                .collect();
            finish_interactive_match_internal(&state).expect("finishes");
            let (injured_after, reds_after, banned) = state
                .get_game(|g| {
                    (
                        g.players
                            .iter()
                            .filter(|p| p.injury.is_some())
                            .map(|p| p.id.clone())
                            .collect::<std::collections::BTreeSet<_>>(),
                        g.players.iter().map(|p| p.stats.red_cards).sum::<u32>(),
                        g.players
                            .iter()
                            .filter(|p| p.suspended_matches > 0)
                            .map(|p| (p.id.clone(), p.suspended_matches))
                            .collect::<std::collections::BTreeMap<_, _>>(),
                    )
                })
                .expect("game");
            // The club's medical staff catch some knocks before they become injuries (the same roll
            // for every match, `match_injuries`), so the career can hold fewer injuries than the
            // match recorded, never others.
            assert!(
                injured_after.is_subset(&injured_in_match),
                "seed {seed}: only players hurt in the match are injured in the career"
            );
            injuries_in_career += injured_after.len();
            injuries_seen += injured_in_match.len();
            let straight = dismissals.iter().filter(|(_, c)| c == "red").count() as u32;
            assert_eq!(
                reds_after - reds_before,
                dismissals.len() as u32,
                "seed {seed}: every dismissal is a red card on a record"
            );
            let expected: std::collections::BTreeMap<String, u8> = dismissals
                .iter()
                .map(|(id, colour)| {
                    (
                        id.clone(),
                        if colour == "red" {
                            ofm_core::suspension::DIRECT_RED_BAN
                        } else {
                            ofm_core::suspension::SECOND_YELLOW_BAN
                        },
                    )
                })
                .collect();
            assert_eq!(
                banned, expected,
                "seed {seed}: the players sent off, and only they, are suspended"
            );
            dismissals_seen += dismissals.len();
            straight_reds += straight as usize;
            second_yellows += dismissals.len() - straight as usize;
            if injuries_in_career > 0 && dismissals_seen > 0 && seed >= 40 {
                break;
            }
        }
        assert!(
            injuries_seen > 0,
            "the seeds must include injuries to prove anything"
        );
        assert!(
            injuries_in_career > 0,
            "injuries of an interactive match must reach the career, not all be caught"
        );
        assert!(
            dismissals_seen > 0,
            "the referee must have sent somebody off in these seeds, or this proves nothing about cards"
        );
        println!(
            "{injuries_seen} injuries in matches, {injuries_in_career} in the career; {dismissals_seen} dismissals ({straight_reds} straight, {second_yellows} second yellows)"
        );
    }

    /// Given an interactive match in which a defender puts the ball into his own net, produced by the
    /// engine on its own (the seeds are scanned until one does; nothing is forced),
    /// When it is finalised through the canonical path,
    /// Then the goal counts for the other side in the score; the player who scored it belongs to the
    /// side that conceded; nobody is credited with a goal, an assist or a scorer entry for it; the
    /// match history (the compact record kept on the fixture) names him; and the totals agree: goals
    /// credited to players plus own goals equal the goals in the score.
    #[test]
    fn a_natural_own_goal_is_credited_to_the_other_side_and_names_its_player() {
        for seed in 1..=400u64 {
            let state = StateManager::new();
            let mut game = game_with_spatial_fixture();
            game.seed = seed;
            state.set_game(game);
            begin(&state);
            to_full_time(&state);
            let own: Vec<(String, String)> = snapshot(&state)
                .events
                .iter()
                .filter_map(|e| {
                    let k = serde_json::to_value(&e.event.kind).ok()?;
                    (k["type"] == "goal" && k["own_goal"] == true).then(|| {
                        (
                            k["scorer"].as_str().unwrap_or_default().to_string(),
                            serde_json::to_value(e.event.side)
                                .ok()
                                .and_then(|v| v.as_str().map(str::to_string))
                                .unwrap_or_default(),
                        )
                    })
                })
                .collect();
            if own.is_empty() {
                continue;
            }
            finish_interactive_match_internal(&state).expect("finishes");
            let game = state.get_game(|g| g.clone()).expect("game");
            let fixture = &game.competitions[0].fixtures[0];
            let result = fixture.result.as_ref().expect("a result");
            let report = result.report.as_ref().expect("a stored report");
            let credited: u32 = game.players.iter().map(|p| p.stats.goals).sum();
            let scored = u32::from(result.home_goals) + u32::from(result.away_goals);
            assert_eq!(
                credited + own.len() as u32,
                scored,
                "seed {seed}: goals credited to players plus own goals are the goals in the score"
            );
            assert_eq!(
                result.home_scorers.len() + result.away_scorers.len(),
                scored as usize - own.len(),
                "seed {seed}: nobody is a scorer of an own goal"
            );
            for (player, benefiting_side) in &own {
                let club = game
                    .players
                    .iter()
                    .find(|p| &p.id == player)
                    .and_then(|p| p.team_id.clone())
                    .expect("the player belongs to a club");
                let conceding_club = if benefiting_side == "home" {
                    &fixture.away_team_id
                } else {
                    &fixture.home_team_id
                };
                assert_eq!(
                    &club, conceding_club,
                    "seed {seed}: he plays for the side that conceded"
                );
                assert!(
                    report
                        .events
                        .iter()
                        .any(|e| e.own_goal_by.as_deref() == Some(player.as_str())
                            && e.player_id.is_none()
                            && e.side.to_lowercase() == *benefiting_side),
                    "seed {seed}: the match history names {player} for the {benefiting_side} side"
                );
            }
            println!("natural own goal at seed {seed}: {own:?}");
            return;
        }
        panic!("no own goal in 400 seeds: the engine should produce some on its own");
    }

    /// Given a match saved 20 minutes in,
    /// Then the stored checkpoint is compact (inputs and accepted commands, not frames).
    #[test]
    fn a_stored_checkpoint_is_compact() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");
        let stored = saves
            .load_interactive_match(&save_id)
            .unwrap()
            .expect("a match is stored")
            .expect("and it is readable");
        assert!(
            stored.payload.len() < 400_000,
            "{} bytes at minute 20",
            stored.payload.len()
        );
    }

    /// Given a stored checkpoint that was altered on disk,
    /// When the career is loaded,
    /// Then it loads, no match is resumed, the player is told once, and the fixture is still
    /// scheduled so it can be played from kick-off.
    #[test]
    fn a_damaged_saved_match_is_discarded_with_one_notice() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");
        let db_file = std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "db"))
            .expect("the save file");
        let database = db::game_database::GameDatabase::open_save(&db_file).unwrap();
        database
            .conn()
            .execute(
                "UPDATE interactive_match_checkpoint SET payload = payload || ' '",
                [],
            )
            .unwrap();
        drop(database);

        let resumed = reload(&mut saves, &save_id);
        assert!(resumed.with_interactive_match(|_| ()).is_none());
        assert_eq!(
            resumed.take_restore_notice().as_deref(),
            Some("be.error.interactive.savedMatchDiscarded")
        );
        assert!(resumed.take_restore_notice().is_none(), "told once");
        assert_eq!(
            resumed
                .get_game(|g| g.competitions[0].fixtures[0].status.clone())
                .unwrap(),
            FixtureStatus::Scheduled
        );
    }

    /// Given a stored checkpoint whose world digest this build cannot reproduce, as when the match
    ///   was saved by a build of another profile (the private engine's output differs between a
    ///   debug and a release build: GAMEPLAY28.1, section 5),
    /// When the career is loaded,
    /// Then it loads, the match is not resumed from a world that is not the one saved, the player
    ///   is told once, and the fixture can be played from kick-off. Nothing is corrupted.
    #[test]
    fn a_checkpoint_from_a_build_that_plays_differently_is_refused_not_resumed() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");
        let db_file = std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "db"))
            .expect("the save file");
        let database = db::game_database::GameDatabase::open_save(&db_file).unwrap();
        // Rewritten through the repository's own writer, so the envelope's checksum is valid and
        // only the engine's digest is wrong: the refusal must come from the digest, not from damage.
        let mut stored = db::interactive_match_repo::load(database.conn())
            .expect("the checkpoint reads")
            .expect("one is stored")
            .expect("it is readable before the change");
        let mut payload: serde_json::Value =
            serde_json::from_str(&stored.payload).expect("the payload is JSON");
        // The engine's digest of the world, wherever the envelope nests it.
        fn rewrite_digests(value: &mut serde_json::Value) -> usize {
            match value {
                serde_json::Value::Object(map) => {
                    let mut changed = 0;
                    for (key, inner) in map.iter_mut() {
                        if key == "world_digest" && inner.is_string() {
                            *inner = serde_json::json!("0000000000000000");
                            changed += 1;
                        } else {
                            changed += rewrite_digests(inner);
                        }
                    }
                    changed
                }
                serde_json::Value::Array(items) => items.iter_mut().map(rewrite_digests).sum(),
                _ => 0,
            }
        }
        assert!(
            rewrite_digests(&mut payload) >= 1,
            "the checkpoint carries a world digest to rewrite"
        );
        stored.payload = payload.to_string();
        db::interactive_match_repo::replace(database.conn(), Some(&stored)).expect("rewritten");
        assert!(
            matches!(
                db::interactive_match_repo::load(database.conn()),
                Ok(Some(Ok(_)))
            ),
            "the rewritten checkpoint is intact as an envelope: its checksum matches"
        );
        drop(database);

        let resumed = reload(&mut saves, &save_id);
        assert!(resumed.with_interactive_match(|_| ()).is_none());
        assert_eq!(
            resumed.take_restore_notice().as_deref(),
            Some("be.error.interactive.savedMatchDiscarded")
        );
        assert!(resumed.take_restore_notice().is_none(), "told once");
        assert_eq!(
            resumed
                .get_game(|g| g.competitions[0].fixtures[0].status.clone())
                .unwrap(),
            FixtureStatus::Scheduled
        );
    }

    /// Given a career saved with no match in progress (every old save is like this),
    /// When it is loaded,
    /// Then nothing is restored and nothing is announced.
    #[test]
    fn a_career_without_a_saved_match_loads_as_before() {
        let directory = TempDir::new().expect("dir");
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "plain").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");
        let loaded = reload(&mut saves, &save_id);
        assert!(loaded.with_interactive_match(|_| ()).is_none());
        assert!(loaded.with_live_match(|_| ()).is_none());
        assert!(loaded.take_restore_notice().is_none());
    }

    /// Given a live match that is not an interactive one,
    /// When a save is requested,
    /// Then it is still refused, as before.
    #[test]
    fn a_non_interactive_live_match_still_blocks_saving() {
        let directory = TempDir::new().expect("dir");
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "live").expect("save");
        state.set_save_id(save_id);
        state.set_game(game);
        start_live_match_with_identity(&state, 0, "live", false, Some(COMPETITION), Some(FIXTURE))
            .expect("live");
        assert_eq!(
            crate::application::saving::persist_active_game(&state, &mut saves).unwrap_err(),
            "be.error.liveMatch.inProgress"
        );
    }

    /// What a finalised match leaves in the career, as categories every simulation mode owes.
    #[derive(Debug, PartialEq, Eq)]
    struct Consequences {
        fixture_completed_with_result: bool,
        table_rows_played: Vec<u32>,
        players_credited_with_an_appearance: bool,
        everyone_credited_played_minutes: bool,
        match_lines_captured: bool,
        two_team_lines_captured: bool,
        players_who_played_are_tired: bool,
        goals_credited_within_the_score: bool,
        a_second_finish_is_refused: bool,
    }

    fn consequences_of(state: &StateManager, second_finish: Result<(), String>) -> Consequences {
        let (fixture, table, credited, minutes_ok, tired, goals_ok) = state
            .get_game(|g| {
                let competition = &g.competitions[0];
                let fixture = &competition.fixtures[0];
                let played: Vec<_> = g
                    .players
                    .iter()
                    .filter(|p| p.stats.appearances > 0)
                    .collect();
                let result = fixture.result.clone();
                let credited_goals: u32 = g.players.iter().map(|p| p.stats.goals).sum();
                // An own goal is credited to nobody, so the credited goals are at most the score.
                let scored = result
                    .as_ref()
                    .map_or(0, |r| u32::from(r.home_goals) + u32::from(r.away_goals));
                (
                    fixture.status == FixtureStatus::Completed && result.is_some(),
                    competition
                        .standings
                        .iter()
                        .map(|s| s.played)
                        .collect::<Vec<_>>(),
                    !played.is_empty(),
                    played.iter().all(|p| p.stats.minutes_played > 0),
                    played.iter().all(|p| p.condition < 100),
                    credited_goals <= scored,
                )
            })
            .expect("game");
        let (players, teams) = state
            .get_stats_state(|s| (s.player_matches.len(), s.team_matches.len()))
            .expect("stats");
        Consequences {
            fixture_completed_with_result: fixture,
            table_rows_played: table,
            players_credited_with_an_appearance: credited,
            everyone_credited_played_minutes: minutes_ok,
            match_lines_captured: players >= 22,
            two_team_lines_captured: teams == 2,
            players_who_played_are_tired: tired,
            goals_credited_within_the_score: goals_ok,
            a_second_finish_is_refused: second_finish.is_err(),
        }
    }

    fn fresh_state() -> StateManager {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        state
    }

    /// Given the same fixture of the same career,
    /// When it is finalised as an interactive M12 match, as an instant M12 match and as an OFM
    ///      engine match played instantly,
    /// Then each leaves the same categories of consequences in the career — the fixture settled,
    ///      both table rows, appearances with minutes, the match's lines captured, condition spent,
    ///      the goals credited within the score — and a second finish is refused by every one.
    /// The scores differ between engines; the career they update does not.
    #[test]
    fn every_simulation_mode_updates_the_same_career_systems() {
        let interactive = fresh_state();
        begin(&interactive);
        to_full_time(&interactive);
        finish_interactive_match_internal(&interactive).expect("interactive finish");
        let interactive_consequences = consequences_of(
            &interactive,
            finish_interactive_match_internal(&interactive).map(|_| ()),
        );

        let instant_m12 = fresh_state();
        start_live_match_with_identity(
            &instant_m12,
            0,
            "instant",
            false,
            Some(COMPETITION),
            Some(FIXTURE),
        )
        .expect("live session");
        let report = instant_m12
            .get_game(|g| {
                ofm_core::spatial_runner::build_selected_fixture_report(g, 0, COMPETITION, FIXTURE)
            })
            .expect("game")
            .expect("M12 report");
        crate::application::live_match::finish_spatial_match(&instant_m12, report)
            .expect("instant M12 finish");
        let instant_consequences = consequences_of(
            &instant_m12,
            crate::application::live_match::finish_live_match(&instant_m12).map(|_| ()),
        );

        let ofm_engine = fresh_state();
        start_live_match_with_identity(
            &ofm_engine,
            0,
            "instant",
            false,
            Some(COMPETITION),
            Some(FIXTURE),
        )
        .expect("live session");
        crate::application::live_match::finish_live_match(&ofm_engine).expect("OFM finish");
        let ofm_engine_consequences = consequences_of(
            &ofm_engine,
            crate::application::live_match::finish_live_match(&ofm_engine).map(|_| ()),
        );

        assert_eq!(
            interactive_consequences,
            Consequences {
                fixture_completed_with_result: true,
                table_rows_played: vec![1, 1],
                players_credited_with_an_appearance: true,
                everyone_credited_played_minutes: true,
                match_lines_captured: true,
                two_team_lines_captured: true,
                players_who_played_are_tired: true,
                goals_credited_within_the_score: true,
                a_second_finish_is_refused: true,
            }
        );
        assert_eq!(
            instant_consequences, interactive_consequences,
            "instant M12"
        );
        assert_eq!(
            ofm_engine_consequences, interactive_consequences,
            "OFM engine"
        );
    }

    /// Given a match about to kick off, watched on the 2D screen,
    /// When the first frame is read,
    /// Then each side stands in its own half in a full eleven (the kicker on the centre line), the
    /// goalkeepers are on their goal lines and the ball is on the centre spot, still: the opening
    /// picture the manager sees is a kick-off, not a scramble.
    #[test]
    fn the_opening_frame_is_a_proper_kickoff() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        let out = watch(&state, 0);
        let json = serde_json::to_value(&out).expect("json");
        let roster = json["snapshot"]["view"]["roster"]
            .as_array()
            .expect("roster");
        let frame = &json["frames"][0];
        let ball = frame["ball"].as_array().expect("ball");
        assert_eq!(
            (ball[0].as_f64(), ball[1].as_f64(), ball[2].as_f64()),
            (Some(52.5), Some(34.0), Some(0.0)),
            "the ball is on the centre spot"
        );
        let (mut home, mut away) = (Vec::new(), Vec::new());
        for sample in frame["players"].as_array().expect("players") {
            let sample = sample.as_array().expect("[roster, x, y, heading]");
            let index = sample[0].as_u64().expect("roster index") as usize;
            let x = sample[1].as_f64().expect("x");
            match roster[index]["side"].as_str().expect("side") {
                "home" => home.push(x),
                _ => away.push(x),
            }
        }
        assert_eq!((home.len(), away.len()), (11, 11));
        assert!(
            home.iter().all(|x| *x <= 52.5),
            "home stay in their half: {home:?}"
        );
        assert!(
            away.iter().all(|x| *x >= 52.5),
            "away stay in their half: {away:?}"
        );
        let home_keeper = home.iter().cloned().fold(f64::MAX, f64::min);
        let away_keeper = away.iter().cloned().fold(f64::MIN, f64::max);
        assert!(
            home_keeper <= 6.0 && away_keeper >= 99.0,
            "keepers on their lines"
        );
    }

    /// The 2D screen's way of playing: seconds at a time, frames captured.
    fn watch(state: &StateManager, seconds: u32) -> AdvanceSnapshot {
        advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target: AdvanceTarget::ForSeconds(seconds),
                stop_at_key_events: false,
            },
            0,
            true,
        )
        .expect("advance with frames")
    }

    /// Given a match watched on the 2D screen from kickoff, second by second, with an order at
    /// the break,
    /// When it reaches full time and is finalised,
    /// Then the frames the screen drew form one unbroken timeline whose last score is the result
    /// the career records, the career records it once, and a second finish (a double click, a
    /// retry after a reload) is refused and changes nothing.
    #[test]
    fn a_match_watched_on_the_2d_screen_is_finalised_once_with_the_score_it_showed() {
        let directory = TempDir::new().expect("saves directory");
        let state = StateManager::new();
        let game = game_with_spatial_fixture();
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "watched").expect("save");
        state.set_save_id(save_id);
        state.set_game(game);
        begin(&state);

        let mut frames = Vec::new();
        frames.extend(watch(&state, 0).frames);
        let mut order_given = false;
        let mut stretches = 0;
        let last_frame = loop {
            stretches += 1;
            assert!(stretches <= 400, "the match never reached full time");
            let out = watch(&state, 45);
            frames.extend(out.frames);
            match out.stop {
                StopReason::PeriodBreak if !order_given => {
                    let view = snapshot(&state).view;
                    let (off, on) = legal_swap(&view);
                    let swap = order(
                        &state,
                        "break-swap",
                        UserOrder::Substitute {
                            player_off_id: off,
                            player_on_id: on,
                        },
                    );
                    assert!(swap.receipt.accepted, "{:?}", swap.receipt);
                    order_given = true;
                }
                StopReason::Finished => break frames.last().cloned().expect("frames"),
                _ => {}
            }
        };
        assert!(order_given, "the match went through the break");
        assert!(
            frames.windows(2).all(|w| w[1].t_ms > w[0].t_ms),
            "one strictly increasing timeline"
        );
        assert!(
            frames.windows(2).all(|w| w[1].t_ms - w[0].t_ms <= 1_000),
            "no stretch of the match is missing from the picture"
        );
        assert_eq!(
            serde_json::to_value(last_frame.state).expect("serialises"),
            "full_time"
        );
        let shown = (last_frame.score[0], last_frame.score[1]);

        let finalised = finish_interactive_match_internal(&state).expect("finalisation");
        let result = finalised.game.competitions[0].fixtures[0]
            .result
            .as_ref()
            .expect("a result");
        assert_eq!(
            (u64::from(result.home_goals), u64::from(result.away_goals)),
            (u64::from(shown.0), u64::from(shown.1))
        );
        let played = state.get_game(standings_played).unwrap();
        assert_eq!(played, 2);
        assert!(finish_interactive_match_internal(&state).is_err());
        assert_eq!(state.get_game(standings_played).unwrap(), played);
    }

    /// Given a match under way whose screen was closed and opened again,
    /// When the new screen asks for the first frame,
    /// Then it gets the match's current instant (a screen that was handed nothing would show a blank
    /// pitch until the next kick-off) and the frames carry on from there without a gap.
    #[test]
    fn a_screen_that_takes_over_a_match_under_way_is_given_the_current_frame() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        let first = watch(&state, 20);
        let seen_until = first.frames.last().expect("frames").t_ms;
        // the screen is closed and opened again: start answers with the match already under way
        start_interactive_match_internal(&state).expect("takes over");
        let again = watch(&state, 0);
        assert_eq!(again.frames.len(), 1, "exactly the current instant");
        assert_eq!(again.frames[0].t_ms, seen_until);
        let next = watch(&state, 5);
        assert!(next.frames[0].t_ms > seen_until);
    }

    /// Given a captured advance,
    /// Then its JSON has the exact shape the screen's types read: frames as arrays of numbers
    /// indexed by roster, a roster with a side per player, and the clock of the period.
    #[test]
    fn the_wire_format_of_a_captured_advance_is_what_the_screen_reads() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        let out = watch(&state, 3);
        let json = serde_json::to_value(&out).expect("serialises");
        let frame = &json["frames"][0];
        assert_eq!(frame["t_ms"], 0);
        assert_eq!(frame["period"], "first_half");
        assert_eq!(frame["state"], "kickoff_pending");
        assert_eq!(frame["ball"].as_array().map(Vec::len), Some(3));
        assert_eq!(frame["score"], serde_json::json!([0, 0]));
        assert!(frame["holder"].is_null() && frame["possession_side"].is_null());
        let players = frame["players"].as_array().expect("players");
        assert_eq!(players.len(), 22);
        for p in players {
            let p = p.as_array().expect("[roster, x, y, heading]");
            assert_eq!(p.len(), 4);
            assert!(p[0].is_u64() && p[1].is_number() && p[2].is_number() && p[3].is_number());
        }
        let view = &json["snapshot"]["view"];
        let roster = view["roster"].as_array().expect("roster");
        assert!(roster.len() >= 22);
        assert!(roster
            .iter()
            .all(|r| r["id"].is_string() && (r["side"] == "home" || r["side"] == "away")));
        assert_eq!(view["clock"]["period_start_ms"], 0);
        assert_eq!(view["clock"]["period_base_ms"], 0);
        assert!(view["clock"]["added_time_ms"].is_null());
        // every roster index a frame uses exists
        assert!(players
            .iter()
            .all(|p| p[0].as_u64().unwrap() < roster.len() as u64));
    }

    /// Given a match watched for a minute and then another thirty seconds, as the 2D screen does
    /// (with frames),
    /// When an order quoted against the revision of the first view is sent after the second,
    /// Then the engine refuses it as stale and changes nothing, and the same order quoted against
    /// the current revision is accepted. (Asked for frames the engine steps once per 500 ms frame,
    /// so the revision moves about twice per simulated second; a view a few stretches old is never
    /// current. Without frames it moves once per stretch.)
    #[test]
    fn an_order_quoted_against_an_older_revision_is_refused_and_changes_nothing() {
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        watch(&state, 60);
        let seen = snapshot(&state).view;
        watch(&state, 30);
        let now = snapshot(&state).view;
        assert!(
            now.session.revision >= seen.session.revision + 30,
            "the revision moves with the match when frames are captured: {} then {}",
            seen.session.revision,
            now.session.revision
        );

        let change = || {
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            })
        };
        let stale = submit_match_command_internal(
            &state,
            UserCommand {
                command_id: "late".into(),
                expected_revision: seen.session.revision,
                order: change(),
            },
            0,
        )
        .expect("a stale order is answered, not an error");
        assert!(!stale.receipt.accepted);
        assert_eq!(stale.receipt.rejection.as_deref(), Some("stale_revision"));
        assert_eq!(stale.snapshot.view.home_plan.style, now.home_plan.style);
        assert_eq!(
            stale.snapshot.view.session.revision, now.session.revision,
            "a refused order does not touch the match"
        );

        let current = submit_match_command_internal(
            &state,
            UserCommand {
                command_id: "on-time".into(),
                expected_revision: now.session.revision,
                order: change(),
            },
            0,
        )
        .expect("order");
        assert!(current.receipt.accepted, "{:?}", current.receipt);
        assert_eq!(current.snapshot.view.home_plan.style, PlayStyle::Attacking);
    }

    /// Given an order accepted under a command id before the career was saved,
    /// When the career is reloaded and a different order is sent under the same id,
    /// Then the engine answers it as a repeat of the first and applies nothing: ids are remembered
    /// across a reload. This is why the screen must make every id its own (a counter that starts
    /// again at 1 on a reopened screen would have its first order swallowed).
    #[test]
    fn a_command_id_used_before_a_reload_is_still_remembered_after_it() {
        let directory = TempDir::new().expect("dir");
        let (state, mut saves, save_id) = career_mid_match(&directory);
        let first = order(
            &state,
            "same-id",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
        );
        assert!(first.receipt.accepted);
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");

        let resumed = reload(&mut saves, &save_id);
        let again = order(
            &resumed,
            "same-id",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Defensive),
                ..Default::default()
            }),
        );
        assert!(again.receipt.duplicate);
        assert_eq!(again.snapshot.view.home_plan.style, PlayStyle::Attacking);
        let fresh = order(
            &resumed,
            "another-id",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Defensive),
                ..Default::default()
            }),
        );
        assert!(fresh.receipt.accepted && !fresh.receipt.duplicate);
        assert_eq!(fresh.snapshot.view.home_plan.style, PlayStyle::Defensive);
    }

    /// Given a managed match the engine ends with goals (the seeds are scanned until one does;
    /// nothing is forced),
    /// When it is finalised,
    /// Then the fixture's result is the score the match view showed at full time, and the table
    /// credits exactly those goals to the two clubs: a 0-0 would pass a copy of the wrong field.
    #[test]
    fn a_match_that_ends_with_goals_is_finalised_with_those_goals() {
        for seed in 1..=120u64 {
            let state = StateManager::new();
            let mut game = game_with_spatial_fixture();
            game.seed = seed;
            state.set_game(game);
            begin(&state);
            to_full_time(&state);
            let session = snapshot(&state).view.session;
            let (home, away) = (u32::from(session.score_home), u32::from(session.score_away));
            if home == away || home + away < 2 {
                continue; // want a decisive, multi-goal match so home/away cannot be confused
            }
            let finalised = finish_interactive_match_internal(&state).expect("finalisation");
            let result = finalised.game.competitions[0].fixtures[0]
                .result
                .as_ref()
                .expect("a result");
            assert_eq!(
                (u32::from(result.home_goals), u32::from(result.away_goals)),
                (home, away),
                "seed {seed}"
            );
            let (scored, conceded) = state
                .get_game(|g| {
                    let table = &g.competitions[0].standings;
                    (
                        table.iter().map(|s| s.goals_for).sum::<u32>(),
                        table.iter().map(|s| s.goals_against).sum::<u32>(),
                    )
                })
                .expect("game");
            assert_eq!(
                (scored, conceded),
                (home + away, home + away),
                "seed {seed}"
            );
            return;
        }
        panic!("no seed produced a decisive match with goals; the scan proves nothing");
    }

    /// Writes real payloads of the second half of a match for the screen's own tests: the stop at
    /// half time, the two orders a manager gives there, the start of the second half and full time.
    /// Frames are trimmed to the last few of each stretch (the screen's tests need the shapes of the
    /// views, clocks and receipts at these moments, not forty minutes of positions):
    /// `APFM_WRITE_LIVE_FIXTURE=1 cargo test --lib write_break_fixture -- --ignored`
    #[test]
    #[ignore = "writes src/components/match/liveMatch.break.generated.json; run on purpose"]
    fn write_break_fixture() {
        if std::env::var("APFM_WRITE_LIVE_FIXTURE").is_err() {
            return;
        }
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        begin(&state);
        let play = |target: AdvanceTarget, cursor: usize| {
            advance_interactive_match_internal(
                &state,
                AdvanceRequest {
                    target,
                    stop_at_key_events: false,
                },
                cursor,
                true,
            )
            .expect("advance with frames")
        };
        let trimmed = |mut reply: AdvanceSnapshot, keep: usize| {
            let drop = reply.frames.len().saturating_sub(keep);
            reply.frames.drain(..drop);
            reply
        };
        let mut halftime = play(AdvanceTarget::ToEnd, 0);
        while halftime.stop != StopReason::PeriodBreak {
            halftime = play(AdvanceTarget::ToEnd, 0);
        }
        let mut cursor = halftime.snapshot.next_event_cursor;
        let halftime = trimmed(halftime, 6);
        let view = halftime.snapshot.view.clone();
        let (off, on) = legal_swap(&view);
        let command = |id: &str, order: UserOrder, state: &StateManager, cursor: usize| {
            let revision = get_interactive_match_state_internal(state, cursor)
                .expect("state")
                .view
                .session
                .revision;
            submit_match_command_internal(
                state,
                UserCommand {
                    command_id: id.into(),
                    expected_revision: revision,
                    order,
                },
                cursor,
            )
            .expect("order")
        };
        let tactics = command(
            "fixture-tactics",
            UserOrder::Tactics(TacticalChange {
                style: Some(PlayStyle::Attacking),
                ..Default::default()
            }),
            &state,
            cursor,
        );
        cursor = tactics.snapshot.next_event_cursor;
        let substitution = command(
            "fixture-swap",
            UserOrder::Substitute {
                player_off_id: off,
                player_on_id: on,
            },
            &state,
            cursor,
        );
        cursor = substitution.snapshot.next_event_cursor;
        let second_half = play(AdvanceTarget::ForSeconds(20), cursor);
        cursor = second_half.snapshot.next_event_cursor;
        let mut full_time = play(AdvanceTarget::ToEnd, cursor);
        while full_time.stop != StopReason::Finished {
            cursor = full_time.snapshot.next_event_cursor;
            full_time = play(AdvanceTarget::ToEnd, cursor);
        }
        let full_time = trimmed(full_time, 6);
        // Serialised straight to text, as the IPC does (see `write_live_fixture`).
        let fixture = format!(
            "{{\"halftime\":{},\"tactics\":{},\"substitution\":{},\"second_half\":{},\"full_time\":{}}}",
            serde_json::to_string(&halftime).unwrap(),
            serde_json::to_string(&tactics).unwrap(),
            serde_json::to_string(&substitution).unwrap(),
            serde_json::to_string(&second_half).unwrap(),
            serde_json::to_string(&full_time).unwrap(),
        );
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/components/match/liveMatch.break.generated.json"
        );
        std::fs::write(path, fixture).expect("written");
    }

    /// Writes the engine's own view of a match in each supported formation, for measuring the
    /// formation panel in a real browser (a probe, not a test fixture: the output is not committed):
    /// `APFM_FORMATION_PROBE_OUT=/path/formations.json cargo test --lib write_formation_probe -- --ignored`
    #[test]
    #[ignore = "writes a probe file for the browser measurement; run on purpose"]
    fn write_formation_probe() {
        let out = std::env::var("APFM_FORMATION_PROBE_OUT")
            .expect("set APFM_FORMATION_PROBE_OUT to the file to write");
        let mut views = Vec::new();
        for formation in ["4-4-2", "4-3-3", "3-5-2", "4-2-3-1", "5-3-2", "4-5-1"] {
            let state = StateManager::new();
            state.set_game(game_with_spatial_fixture());
            begin(&state);
            let view = get_interactive_match_state_internal(&state, 0)
                .expect("state")
                .view;
            // The side already plays the first one: there is nothing to change to.
            if view.home_plan.formation != formation {
                let receipt = submit_match_command_internal(
                    &state,
                    UserCommand {
                        command_id: format!("probe-{formation}"),
                        expected_revision: view.session.revision,
                        order: UserOrder::Tactics(TacticalChange {
                            formation: Some(formation.to_string()),
                            ..Default::default()
                        }),
                    },
                    0,
                )
                .expect("order");
                assert!(
                    receipt.receipt.accepted,
                    "{formation}: {:?}",
                    receipt.receipt
                );
            }
            watch(&state, 40);
            let snapshot = get_interactive_match_state_internal(&state, 0).expect("state");
            assert_eq!(snapshot.view.session.home.formation, formation);
            views.push(format!(
                "{{\"formation\":\"{formation}\",\"snapshot\":{}}}",
                serde_json::to_string(&snapshot).unwrap()
            ));
        }
        std::fs::write(out, format!("[{}]", views.join(","))).expect("written");
    }

    /// Writes the real frames of the first minutes of a match for the screen's own tests, which
    /// read them as the engine's real output instead of a hand-built stand-in:
    /// `APFM_WRITE_LIVE_FIXTURE=1 cargo test --lib write_live_fixture -- --ignored`
    #[test]
    #[ignore = "writes src/components/match/liveMatch.real.generated.json; run on purpose"]
    fn write_live_fixture() {
        if std::env::var("APFM_WRITE_LIVE_FIXTURE").is_err() {
            return;
        }
        let state = StateManager::new();
        state.set_game(game_with_spatial_fixture());
        let start = begin(&state);
        // Serialised straight to text, as the IPC does: going through a `Value` would widen every
        // f32 to f64 and print 21.83 as 21.829999923706055.
        let mut replies = vec![serde_json::to_string(&watch(&state, 0)).unwrap()];
        for _ in 0..6 {
            replies.push(serde_json::to_string(&watch(&state, 30)).unwrap());
        }
        let fixture = format!(
            "{{\"start\":{},\"replies\":[{}]}}",
            serde_json::to_string(&start).unwrap(),
            replies.join(",")
        );
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/components/match/liveMatch.real.generated.json"
        );
        std::fs::write(path, fixture).expect("written");
    }

    // ---- a return leg saved by a build that did not decide ties on the aggregate

    /// The test league's one fixture made the return leg of a two-legged tie, with a first leg
    /// already played: `first_leg` is (return leg's home club, its away club) goals over both legs'
    /// first meeting, so `(2, 0)` is the home club ahead by two.
    fn return_leg_game(first_leg: (u8, u8)) -> ofm_core::game::Game {
        use domain::league::{Fixture, FixtureCompetition, MatchResult};
        use domain::league_phase::{KnockoutStage, KnockoutTie, LeaguePhaseState};
        let mut game = game_with_spatial_fixture();
        let first = Fixture {
            id: "fixture-first-leg".into(),
            competition_id: COMPETITION.into(),
            matchday: 0,
            date: "2025-06-08".into(),
            home_team_id: "away".into(),
            away_team_id: "home".into(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Completed,
            result: Some(MatchResult {
                home_goals: first_leg.1,
                away_goals: first_leg.0,
                ..Default::default()
            }),
            postponement: None,
        };
        let tie = KnockoutTie {
            id: "tie-1".into(),
            stage: KnockoutStage::Playoffs,
            seeded_team_id: "home".into(),
            unseeded_team_id: "away".into(),
            fixture_ids: vec![first.id.clone(), FIXTURE.into()],
            ..Default::default()
        };
        for league in game.league.iter_mut().chain(game.competitions.iter_mut()) {
            league.fixtures.push(first.clone());
            league.rules.format = domain::league::CompetitionFormat::LeaguePhaseAndKnockout;
            league.league_phase = Some(LeaguePhaseState {
                ties: vec![tie.clone()],
                ..Default::default()
            });
        }
        game
    }

    /// Rewrites the stored checkpoint of the only save in `directory` through the repository's own
    /// writer, so the envelope's checksum stays valid and only the payload's content differs.
    fn rewrite_stored_payload(directory: &TempDir, edit: impl FnOnce(&mut serde_json::Value)) {
        let db_file = std::fs::read_dir(directory.path())
            .unwrap()
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "db"))
            .expect("the save file");
        let database = db::game_database::GameDatabase::open_save(&db_file).unwrap();
        let mut stored = db::interactive_match_repo::load(database.conn())
            .expect("reads")
            .expect("one is stored")
            .expect("readable");
        let mut payload: serde_json::Value = serde_json::from_str(&stored.payload).unwrap();
        edit(&mut payload);
        stored.payload = payload.to_string();
        db::interactive_match_repo::replace(database.conn(), Some(&stored)).expect("rewritten");
    }

    fn remove_everywhere(value: &mut serde_json::Value, key: &str) -> usize {
        match value {
            serde_json::Value::Object(map) => {
                usize::from(map.remove(key).is_some())
                    + map
                        .values_mut()
                        .map(|inner| remove_everywhere(inner, key))
                        .sum::<usize>()
            }
            serde_json::Value::Array(items) => items
                .iter_mut()
                .map(|item| remove_everywhere(item, key))
                .sum(),
            _ => 0,
        }
    }

    fn saved_return_leg_at_half_time(
        directory: &TempDir,
        first_leg: (u8, u8),
    ) -> (SaveManager, String) {
        let state = StateManager::new();
        let game = return_leg_game(first_leg);
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "return-leg").expect("save");
        state.set_save_id(save_id.clone());
        state.set_game(game);
        begin(&state);
        to_halftime(&state);
        crate::application::saving::persist_active_game(&state, &mut saves).expect("save");
        (saves, save_id)
    }

    /// Given a return leg saved at half-time by this build, over a first leg won by 2-0 by either
    ///   club,
    /// When the career is loaded,
    /// Then the match resumes: nothing about a current checkpoint is refused.
    #[test]
    fn a_current_return_leg_checkpoint_resumes_over_a_nonzero_aggregate() {
        for first_leg in [(2, 0), (0, 2)] {
            let directory = TempDir::new().expect("dir");
            let (mut saves, save_id) = saved_return_leg_at_half_time(&directory, first_leg);

            let resumed = reload(&mut saves, &save_id);

            assert!(resumed.take_restore_notice().is_none(), "{first_leg:?}");
            assert!(
                resumed.with_interactive_match(|_| ()).is_some(),
                "{first_leg:?}"
            );
        }
    }

    /// Given a return leg saved at half-time by a build whose checkpoint carries no earlier-leg
    ///   score (the payload is this build's own with that one field removed, which is what the
    ///   earlier engine pin wrote), over a first leg won 2-0 by either club,
    /// When the career is loaded,
    /// Then the match is refused with one notice before the live session is rebuilt, nothing in the
    ///   career differs from a load with no stored match, and the fixture starts again from kick-off,
    ///   is decided on the aggregate (a shootout when level) and is finalised once.
    #[test]
    fn a_legacy_return_leg_is_refused_before_anything_changes_and_restarts_on_the_aggregate() {
        for first_leg in [(2, 0), (0, 2)] {
            let directory = TempDir::new().expect("dir");
            let (mut saves, save_id) = saved_return_leg_at_half_time(&directory, first_leg);
            rewrite_stored_payload(&directory, |payload| {
                assert_eq!(remove_everywhere(payload, "prior_leg_goals"), 2);
            });

            let refused = reload(&mut saves, &save_id);

            assert!(
                refused.with_interactive_match(|_| ()).is_none(),
                "{first_leg:?}"
            );
            assert!(
                refused.with_live_match(|_| ()).is_none(),
                "no session was rebuilt"
            );
            assert_eq!(
                refused.take_restore_notice().as_deref(),
                Some("be.error.interactive.savedMatchDiscarded")
            );
            assert!(refused.take_restore_notice().is_none(), "told once");
            let fixture_status = |state: &StateManager| {
                state
                    .get_game(|g| g.competitions[0].fixtures[0].status.clone())
                    .unwrap()
            };
            assert_eq!(fixture_status(&refused), FixtureStatus::Scheduled);
            let refused_game = refused
                .get_game(|g| serde_json::to_value(g).unwrap())
                .unwrap();
            // The same career with no stored match at all: the refusal changed nothing more.
            let database = {
                let db_file = std::fs::read_dir(directory.path())
                    .unwrap()
                    .filter_map(Result::ok)
                    .map(|e| e.path())
                    .find(|p| p.extension().is_some_and(|x| x == "db"))
                    .unwrap();
                db::game_database::GameDatabase::open_save(&db_file).unwrap()
            };
            db::interactive_match_repo::replace(database.conn(), None).expect("cleared");
            drop(database);
            let plain = reload(&mut saves, &save_id);
            assert_eq!(
                plain
                    .get_game(|g| serde_json::to_value(g).unwrap())
                    .unwrap(),
                refused_game,
                "{first_leg:?}: refusing the checkpoint must leave the career as a plain load does"
            );

            begin(&refused);
            to_full_time(&refused);
            finish_interactive_match_internal(&refused).expect("finishes");
            let result = refused
                .get_game(|g| g.competitions[0].fixtures[0].result.clone())
                .unwrap()
                .expect("a result");
            let home = u16::from(result.home_goals) + u16::from(first_leg.0);
            let away = u16::from(result.away_goals) + u16::from(first_leg.1);
            if home == away {
                let (h, a) = (result.home_penalties, result.away_penalties);
                assert!(
                    matches!((h, a), (Some(h), Some(a)) if h != a),
                    "{first_leg:?}: level on aggregate and no winning shootout"
                );
            }
            assert!(
                finish_interactive_match_internal(&refused).is_err(),
                "no second finalisation"
            );
        }
    }

    /// Given a checkpoint whose fixture identity is valid but whose earlier-leg score is not the
    ///   one the bracket holds (here 3-0 stored over a recorded 2-0),
    /// When the career is loaded,
    /// Then it is refused before the live session is rebuilt, with one notice.
    #[test]
    fn a_checkpoint_with_another_earlier_leg_score_than_the_bracket_is_refused() {
        let directory = TempDir::new().expect("dir");
        let (mut saves, save_id) = saved_return_leg_at_half_time(&directory, (2, 0));
        fn rewrite(value: &mut serde_json::Value) -> usize {
            match value {
                serde_json::Value::Object(map) => {
                    let mut changed = 0;
                    for (key, inner) in map.iter_mut() {
                        if key == "prior_leg_goals" {
                            *inner = serde_json::json!([3, 0]);
                            changed += 1;
                        } else {
                            changed += rewrite(inner);
                        }
                    }
                    changed
                }
                serde_json::Value::Array(items) => items.iter_mut().map(rewrite).sum(),
                _ => 0,
            }
        }
        rewrite_stored_payload(&directory, |payload| assert_eq!(rewrite(payload), 2));

        let refused = reload(&mut saves, &save_id);

        assert!(refused.with_interactive_match(|_| ()).is_none());
        assert!(refused.with_live_match(|_| ()).is_none());
        assert_eq!(
            refused.take_restore_notice().as_deref(),
            Some("be.error.interactive.savedMatchDiscarded")
        );
    }

    /// Given a deciding return leg whose report ends level on the aggregate with no shootout (a
    ///   wrong or incomplete output, which the engines do not produce),
    /// When the live match is finalised with it,
    /// Then it is refused with its own key, nothing in the career changes, the live session is still
    ///   there, and finalising the match's genuine report afterwards succeeds exactly once.
    #[test]
    fn a_deciding_report_that_leaves_the_tie_level_is_refused_and_can_be_retried() {
        let directory = TempDir::new().expect("dir");
        let state = StateManager::new();
        let game = return_leg_game((1, 0));
        let mut saves = SaveManager::init(directory.path()).expect("save manager");
        let save_id = saves.create_save(&game, "return-leg").expect("save");
        state.set_save_id(save_id);
        state.set_game(game);
        begin(&state);
        to_full_time(&state);
        let genuine = state
            .with_interactive_match(|m| m.complete().expect("completed").clone())
            .expect("a match");
        let mut level = genuine.clone();
        // 0-1 over a first leg of 1-0 for the home club: level on aggregate, no shootout.
        (level.home_goals, level.away_goals) = (0, 1);
        (level.home_penalties, level.away_penalties) = (None, None);
        // `state_revision` is the lock's own write counter, which any attempt to write moves.
        let content = |state: &StateManager| {
            let mut value = state
                .get_game(|g| serde_json::to_value(g).unwrap())
                .unwrap();
            value.as_object_mut().unwrap().remove("state_revision");
            value
        };
        let before = content(&state);

        let refused = crate::application::live_match::finish_spatial_match(&state, level);

        assert_eq!(
            refused.err().as_deref(),
            Some(crate::application::live_match::TIE_UNDECIDED_ERROR)
        );
        assert_eq!(content(&state), before, "a refused report changes nothing");
        assert!(
            state.with_live_match(|_| ()).is_some(),
            "the session is kept for a retry"
        );
        crate::application::live_match::finish_spatial_match(&state, genuine)
            .expect("the genuine report is accepted");
        assert_eq!(
            state
                .get_game(|g| g.competitions[0].fixtures[0].status.clone())
                .unwrap(),
            FixtureStatus::Completed
        );
    }
}
