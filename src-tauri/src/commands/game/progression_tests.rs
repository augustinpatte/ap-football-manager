//! Does a new career keep moving? The July 4 stall of the RC29.1 native run (a generated "Demo
//! world" career, Continue pressed from the first morning) left no seed or root behind, so its cause
//! could not be read back. This is the matrix the brief prescribes in its place: fresh careers on
//! the app's own start path, three distinct seeds, each driven by the three ways the Dashboard
//! moves time, with the frontend's own rules for what to do with each answer (see
//! `src/hooks/useAdvanceTime.ts`):
//!
//! * **Continue**: on the user's match day it first asks for confirmation (nothing is sent); then
//!   `advance_time_with_mode` in the saved match mode, which for the app's default `live` answers
//!   `live_match` and hands over to the match screen. A blocker is shown with "Continue anyway".
//! * **Continue to next event** (the digest): `advance_one_day`, a stop on the match day and on
//!   blockers, never a match played for the user.
//! * **Skip to match day**: `skip_to_match_day`.
//!
//! What must hold: every action the player takes either moves the date or is a stop that the next
//! visible action resolves; there is never a second zero-progress answer in a row; 90 days are
//! crossed, including the first friendly, the first competitive match and a transfer window.

use super::*;
use crate::application::interactive_match::{
    advance_interactive_match_internal, finish_interactive_match_internal,
    start_interactive_match_internal,
};
use crate::commands::time::{
    advance_one_day_internal, advance_time_with_blockers_internal, compute_blocking_actions,
    skip_to_match_day_internal,
};
use ofm_core::interactive_match::{AdvanceRequest, AdvanceTarget, StopReason};
use ofm_core::state::StateManager;

/// Days the full matrix crosses: past the first friendly (July 4), the first competitive match
/// (August 1) and a whole transfer window.
const DAYS_TO_CROSS: u32 = 95;
const ACTION_GUARD: u32 = 600;

fn date_of(state: &StateManager) -> chrono::NaiveDate {
    state
        .get_game(|game| game.clock.current_date.date_naive())
        .expect("an active game")
}

/// The user's fixture today, as the Dashboard would label it.
fn todays_match(state: &StateManager) -> Option<String> {
    state
        .get_game(|game| {
            let today = game.clock.current_date.format("%Y-%m-%d").to_string();
            let club = game.manager.team_id.clone()?;
            game.competitions.iter().find_map(|competition| {
                competition
                    .fixtures
                    .iter()
                    .find(|f| {
                        f.date == today
                            && f.status == domain::league::FixtureStatus::Scheduled
                            && (f.home_team_id == club || f.away_team_id == club)
                    })
                    .map(|f| {
                        format!(
                            "{}:{}",
                            if f.is_competitive() {
                                "competitive"
                            } else {
                                "friendly"
                            },
                            competition.id
                        )
                    })
            })
        })
        .flatten()
}

/// The match screen: play the live session to full time and finish it, as the player does.
fn play_the_match_screen(state: &StateManager) {
    start_interactive_match_internal(state).expect("the interactive match starts");
    for _ in 0..500 {
        let out = advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target: AdvanceTarget::ToEnd,
                stop_at_key_events: false,
            },
            0,
            false,
        )
        .expect("the match advances");
        if out.stop == StopReason::Finished {
            finish_interactive_match_internal(state).expect("the match is finalised");
            return;
        }
    }
    panic!("the match never reached full time");
}

#[derive(Default)]
struct Trace {
    lines: Vec<String>,
    days: u32,
    zero_progress_in_a_row: u32,
    first_friendly: Option<chrono::NaiveDate>,
    first_competitive: Option<chrono::NaiveDate>,
    windows: std::collections::BTreeSet<String>,
    blocker_ids: std::collections::BTreeSet<String>,
}

impl Trace {
    /// One answer to one thing the player did: the date before and after, and what it was.
    fn note(&mut self, state: &StateManager, before: chrono::NaiveDate, what: &str) {
        let after = date_of(state);
        if after > before {
            self.days += (after - before).num_days() as u32;
            self.zero_progress_in_a_row = 0;
        } else {
            self.zero_progress_in_a_row += 1;
        }
        assert!(
            self.zero_progress_in_a_row <= 1,
            "two answers in a row moved nothing (last: {what} on {before}); trace:\n{}",
            self.lines.join("\n")
        );
        if let Some(window) =
            state.get_game(|g| format!("{:?}", g.season_context.transfer_window.status))
        {
            self.windows.insert(window);
        }
        self.lines.push(format!("{before} -> {after}: {what}"));
    }

    fn the_match_of(&mut self, state: &StateManager, kind: &str) {
        let today = date_of(state);
        if kind.starts_with("friendly") {
            self.first_friendly.get_or_insert(today);
        } else {
            self.first_competitive.get_or_insert(today);
        }
    }
}

fn blockers_of(state: &StateManager) -> Vec<String> {
    state
        .get_game(|game| {
            compute_blocking_actions(game)
                .iter()
                .filter_map(|b| b["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// A match the player confirms on the match day, in the app's default mode.
fn confirm_and_play(state: &StateManager, trace: &mut Trace, kind: &str) {
    let before = date_of(state);
    trace.the_match_of(state, kind);
    let answer = advance_time_with_blockers_internal(state, "live", false).expect("the match day");
    assert_eq!(
        answer.action, "live_match",
        "a confirmed match day opens the match screen, not {}",
        answer.action
    );
    play_the_match_screen(state);
    trace.note(
        state,
        before,
        &format!("match day ({kind}) confirmed, played live"),
    );
}

fn plain_continue(state: &StateManager, target: u32) -> Trace {
    let mut trace = Trace::default();
    for _ in 0..ACTION_GUARD {
        if trace.days >= target {
            break;
        }
        if let Some(kind) = todays_match(state) {
            confirm_and_play(state, &mut trace, &kind);
            continue;
        }
        let before = date_of(state);
        let standing = blockers_of(state);
        let ignore = !standing.is_empty();
        trace.blocker_ids.extend(standing.iter().cloned());
        let answer = advance_time_with_blockers_internal(state, "live", ignore).expect("a day");
        let what = format!("Continue{}", if ignore { " anyway" } else { "" });
        match answer.action.as_str() {
            "advanced" => trace.note(state, before, &what),
            "fired" => {
                trace.note(state, before, "fired");
                break;
            }
            other => panic!(
                "Continue answered {other}; trace:\n{}",
                trace.lines.join("\n")
            ),
        }
    }
    trace
}

fn continue_to_next_event(state: &StateManager, target: u32) -> Trace {
    let mut trace = Trace::default();
    for _ in 0..ACTION_GUARD {
        if trace.days >= target {
            break;
        }
        let before = date_of(state);
        let answer = advance_one_day_internal(state, false).expect("a day");
        match answer["action"].as_str().unwrap_or_default() {
            "advanced" => trace.note(state, before, "advanced"),
            "match_day" => {
                trace.note(state, before, "stopped on the match day");
                let kind = todays_match(state).expect("a match today");
                confirm_and_play(state, &mut trace, &kind);
            }
            "blocked" => {
                trace.blocker_ids.extend(blockers_of(state));
                trace.note(state, before, "stopped on a blocker");
                let before = date_of(state);
                let answer = advance_one_day_internal(state, true).expect("continue anyway");
                assert_eq!(answer["action"], "advanced");
                trace.note(state, before, "continued anyway");
            }
            "fired" => {
                trace.note(state, before, "fired");
                break;
            }
            other => panic!(
                "the digest answered {other}; trace:\n{}",
                trace.lines.join("\n")
            ),
        }
    }
    trace
}

fn skip_to_match_day(state: &StateManager, target: u32) -> Trace {
    let mut trace = Trace::default();
    for _ in 0..ACTION_GUARD {
        if trace.days >= target {
            break;
        }
        if let Some(kind) = todays_match(state) {
            confirm_and_play(state, &mut trace, &kind);
            continue;
        }
        let before = date_of(state);
        let standing = blockers_of(state);
        trace.blocker_ids.extend(standing.iter().cloned());
        let answer = skip_to_match_day_internal(state, !standing.is_empty()).expect("a skip");
        match answer["action"].as_str().unwrap_or_default() {
            "arrived" | "blocked" | "day_limit" => {
                let what = format!("Skip: {}", answer["action"]);
                trace.note(state, before, &what);
            }
            "fired" | "season_complete" => break,
            other => panic!("Skip answered {other}; trace:\n{}", trace.lines.join("\n")),
        }
    }
    trace
}

fn career_for(
    seed: u64,
    history_depth_years: u32,
) -> (ofm_core::game::Game, domain::stats::StatsState, String) {
    let sources = ofm_core::generator::DefinitionSources::embedded_only();
    let world = ofm_core::generator::generate_world_data_seeded(seed, &sources);
    let options = StartupOptions {
        start_year: 2026,
        start_phase: ofm_core::career::StartPhase::SeasonStart,
        history_depth_years,
    };
    let clock = game_clock_for_world(&options, &world.metadata).expect("a clock");
    let manager = domain::manager::Manager::new(
        "mgr_user".into(),
        "Close".into(),
        "Journey".into(),
        "1985-03-12".into(),
        "France".into(),
    );
    let authored = world_load::AuthoredReputations::new();
    let (game, stats) = super::build_game_from_world_data_ranked(
        clock,
        manager,
        &options,
        world,
        ofm_core::generator::ReputationBasis::Authored(&authored),
    );
    let club = game.teams[0].id.clone();
    (game, stats, club)
}

/// Starts the career the way the two screens do: the manager first, then the club.
fn start(seed: u64, history_depth_years: u32) -> (StateManager, tempfile::TempDir) {
    let (game, stats, club) = career_for(seed, history_depth_years);
    let state = StateManager::new();
    let dir = tempfile::tempdir().expect("a folder");
    let mut saves = db::save_manager::SaveManager::init(dir.path()).expect("saves");
    super::install_new_game(&state, (game, stats), vec![]);
    super::select_team_internal(&state, &mut saves, &club, None, None).expect("a club is taken");
    (state, dir)
}

fn report(seed: u64, flow: &str, trace: &Trace) {
    eprintln!(
        "PROGRESSION seed={seed} flow={flow} days={} first_friendly={:?} first_competitive={:?} windows={:?} blockers={:?} actions={}",
        trace.days,
        trace.first_friendly,
        trace.first_competitive,
        trace.windows,
        trace.blocker_ids,
        trace.lines.len()
    );
}

type Flow = fn(&StateManager, u32) -> Trace;

const FLOWS: [(&str, Flow); 3] = [
    ("continue", plain_continue),
    ("continue-to-next-event", continue_to_next_event),
    ("skip-to-match-day", skip_to_match_day),
];

fn run_matrix(seeds: &[u64], target: u32, history_depth_years: u32, must_reach_competitive: bool) {
    for &seed in seeds {
        for (flow, run) in FLOWS {
            let (state, _dir) = start(seed, history_depth_years);
            let started = date_of(&state);
            let trace = run(&state, target);
            report(seed, flow, &trace);
            assert!(
                trace.days >= target,
                "seed {seed} {flow}: only {} days from {started}; trace:\n{}",
                trace.days,
                trace.lines.join("\n")
            );
            assert!(
                trace.first_friendly.is_some(),
                "seed {seed} {flow}: no friendly in {target} days from {started}"
            );
            if must_reach_competitive {
                assert!(
                    trace.first_competitive.is_some(),
                    "seed {seed} {flow}: no competitive match in {target} days from {started}"
                );
                assert!(
                    trace.windows.len() > 1,
                    "seed {seed} {flow}: the transfer window never changed state: {:?}",
                    trace.windows
                );
            }
        }
    }
}

/// Given a new generated career and each way of moving time,
/// When the player presses it for forty days (the first match day, 4 July, is the 33rd),
/// Then every action moves the date or is one stop that the next visible action resolves. The first
///      match day of a new career is the July 4 friendly: that is where Continue pauses on purpose.
#[test]
fn a_new_career_crosses_its_first_match_day_whichever_way_time_is_advanced() {
    run_matrix(&[11], 40, 0, false);
}

/// The full matrix: three distinct seeds, ninety-five days each, with the app's default history
/// depth. About twenty minutes in a debug build, so it is run on demand:
/// `cargo test --release --lib progression_tests -- --ignored --nocapture`.
#[test]
#[ignore = "nine careers of ninety-five days; run with --release -- --ignored"]
fn a_new_career_keeps_moving_for_ninety_five_days_whichever_way_time_is_advanced() {
    run_matrix(
        &[11, 23, 37],
        DAYS_TO_CROSS,
        startup::DEFAULT_GENERATED_HISTORY_DEPTH_YEARS,
        true,
    );
}
