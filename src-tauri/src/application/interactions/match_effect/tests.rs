//! The words reach the pitch: through the real command path, on real match sessions.

use std::collections::BTreeMap;

use domain::interactions::{InteractionKind, MatchEffect, ReactionBand};
use engine::{MatchCommand, MatchPhase, Side};
use ofm_core::interactive_match::{AdvanceRequest, AdvanceTarget, StopReason};
use ofm_core::state::StateManager;

use crate::application::interactions::{commit, offer, Offer, Outcome, Request};
use crate::application::interactive_match::{
    advance_interactive_match_internal, start_interactive_match_internal,
};
use crate::application::live_match::{apply_match_command, start_live_match_with_identity};
use crate::commands::spatial_match::tests::game_with_spatial_fixture;
use domain::interactions::Choice;

const COMPETITION: &str = "competition-m12-1";
const FIXTURE: &str = "fixture-m12-1";

fn fresh() -> StateManager {
    let state = StateManager::new();
    state.set_game(game_with_spatial_fixture());
    start_live_match_with_identity(&state, 0, "live", false, Some(COMPETITION), Some(FIXTURE))
        .expect("the classic session");
    state
}

fn request(kind: InteractionKind) -> Request {
    Request {
        kind,
        competition_id: (kind != InteractionKind::TeamMeeting).then(|| COMPETITION.into()),
        fixture_id: (kind != InteractionKind::TeamMeeting).then(|| FIXTURE.into()),
    }
}

/// The first offered option of the first topic.
fn first_choice(offered: &Offer) -> Vec<Choice> {
    let topic = offered.topics.first().expect("a topic");
    vec![Choice {
        topic: topic.id.clone(),
        option: topic.options[0].clone(),
    }]
}

fn talk(state: &StateManager, kind: InteractionKind) -> Outcome {
    let offered = offer(state, &request(kind)).expect("an offer");
    assert!(offered.available, "{kind:?}: {:?}", offered.unavailable);
    commit(state, &request(kind), &first_choice(&offered), false)
        .expect("held")
        .0
}

/// The classic session's mindsets of the home side, starters and bench.
fn classic_mindsets(state: &StateManager) -> BTreeMap<String, i8> {
    state
        .with_live_match(|session| {
            let snapshot = session.snapshot();
            snapshot
                .home_team
                .players
                .iter()
                .chain(&snapshot.home_bench)
                .map(|p| (p.id.clone(), p.mindset))
                .collect()
        })
        .expect("a session")
}

fn expected(outcome: &Outcome) -> BTreeMap<String, i8> {
    outcome
        .reactions
        .iter()
        .map(|r| {
            let mindset = match r.band {
                ReactionBand::Positive => 35,
                ReactionBand::Neutral => 0,
                ReactionBand::Negative => -70,
            };
            (r.player_id.clone(), mindset)
        })
        .collect()
}

fn to_half_time(state: &StateManager) {
    for _ in 0..50 {
        let out = advance_interactive_match_internal(
            state,
            AdvanceRequest {
                target: AdvanceTarget::ToEnd,
                stop_at_key_events: false,
            },
            0,
            false,
        )
        .expect("advance");
        if out.stop == StopReason::PeriodBreak {
            return;
        }
    }
    panic!("no half time");
}

fn mindset_commands(state: &StateManager) -> usize {
    state
        .with_interactive_match(|m| {
            m.command_log()
                .iter()
                .filter(|e| e.envelope.command.name() == "set_mindset")
                .count()
        })
        .expect("a managed match")
}

/// Given a classic session already built for today's match
/// When the manager talks to his side before kick-off
/// Then the session's players take the words for the whole match, and the record says so.
#[test]
fn a_pre_match_talk_reaches_the_session_already_built() {
    let state = fresh();
    assert!(classic_mindsets(&state).values().all(|m| *m == 0));

    let outcome = talk(&state, InteractionKind::PreMatchTalk);

    assert_eq!(outcome.match_effect, Some(MatchEffect::WholeMatch));
    let heard = expected(&outcome);
    assert!(
        heard.values().any(|m| *m != 0),
        "somebody reacted: {heard:?}"
    );
    let played = classic_mindsets(&state);
    for (id, mindset) in &heard {
        assert_eq!(played.get(id), Some(mindset), "{id}");
    }
    let recorded = state
        .get_game(|g| g.interactions.records.last().and_then(|r| r.match_effect))
        .flatten();
    assert_eq!(recorded, Some(MatchEffect::WholeMatch));
}

/// Given a managed 2D match at half time
/// When the manager talks, and then asks again
/// Then one journaled command puts the second half under the words, the first half is unchanged,
///   and the repeat adds nothing.
#[test]
fn a_half_time_talk_reaches_the_managed_match_once() {
    let state = fresh();
    start_interactive_match_internal(&state).expect("interactive");
    to_half_time(&state);
    let events_before = state
        .with_interactive_match(|m| m.events_since(0).0.len())
        .expect("match");
    assert_eq!(mindset_commands(&state), 0);

    let outcome = talk(&state, InteractionKind::HalfTimeTalk);
    let again = commit(&state, &request(InteractionKind::HalfTimeTalk), &[], false)
        .expect("answered")
        .0;

    assert_eq!(outcome.match_effect, Some(MatchEffect::SecondHalf));
    assert_eq!(again.match_effect, Some(MatchEffect::SecondHalf));
    assert!(again.already_held);
    assert_eq!(mindset_commands(&state), 1);
    assert_eq!(
        state.with_interactive_match(|m| m.events_since(0).0.len()),
        Some(events_before),
        "nothing already played changed"
    );
}

/// Given a half-time talk declined
/// Then no command reaches the match.
#[test]
fn a_declined_half_time_talk_reaches_nobody() {
    let state = fresh();
    start_interactive_match_internal(&state).expect("interactive");
    to_half_time(&state);

    let outcome = commit(&state, &request(InteractionKind::HalfTimeTalk), &[], true)
        .expect("declined")
        .0;

    assert_eq!(outcome.match_effect, None);
    assert_eq!(mindset_commands(&state), 0);
}

/// Given a squad meeting with no match in hand
/// Then it moves morale only, and says so.
#[test]
fn a_meeting_reaches_no_pitch() {
    let state = StateManager::new();
    state.set_game(game_with_spatial_fixture());
    let outcome = talk(&state, InteractionKind::TeamMeeting);
    assert_eq!(outcome.match_effect, None);
}

/// The state of mind the last journaled command gave each player of the managed match.
fn commanded_mindsets(state: &StateManager) -> BTreeMap<String, i8> {
    let command = state
        .with_interactive_match(|m| {
            m.command_log()
                .iter()
                .rev()
                .find(|e| e.envelope.command.name() == "set_mindset")
                .map(|e| serde_json::to_value(&e.envelope.command).expect("json"))
        })
        .expect("a managed match")
        .expect("a mindset command");
    fn players(value: &serde_json::Value) -> Option<&Vec<serde_json::Value>> {
        let object = value.as_object()?;
        object
            .get("players")
            .and_then(|p| p.as_array())
            .or_else(|| object.values().find_map(players))
    }
    players(&command)
        .expect("the players named")
        .iter()
        .map(|entry| {
            (
                entry["player"].as_str().expect("an id").to_string(),
                i8::try_from(entry["mindset"].as_i64().expect("a figure")).expect("in range"),
            )
        })
        .collect()
}

fn play_classic_until(state: &StateManager, phase: MatchPhase) {
    state
        .with_live_match(|session| {
            for _ in 0..200 {
                if session.match_state.phase() == phase {
                    return;
                }
                session.step();
            }
            panic!("never reached {phase:?}");
        })
        .expect("a session");
}

fn set_home_morale(state: &StateManager, morale: u8) {
    state.update_game(|game| {
        for player in &mut game.players {
            if player.team_id.as_deref() == Some("home") {
                player.morale = morale;
            }
        }
    });
}

/// Given a managed 2D match at half time
/// When the manager talks
/// Then the command puts each of his players under the words as he took them.
#[test]
fn the_half_time_command_carries_how_each_player_took_the_words() {
    let state = fresh();
    start_interactive_match_internal(&state).expect("interactive");
    to_half_time(&state);

    let outcome = talk(&state, InteractionKind::HalfTimeTalk);

    let heard = expected(&outcome);
    assert!(
        heard.values().any(|m| *m != 0),
        "somebody reacted: {heard:?}"
    );
    let commanded = commanded_mindsets(&state);
    for (id, mindset) in &heard {
        assert_eq!(commanded.get(id), Some(mindset), "{id}");
    }
}

/// Given a classic match at half time
/// When the manager talks
/// Then the session's players take the words for the second half, and the record says so.
#[test]
fn a_half_time_talk_reaches_the_classic_session() {
    let state = fresh();
    play_classic_until(&state, MatchPhase::HalfTime);

    let outcome = talk(&state, InteractionKind::HalfTimeTalk);

    assert_eq!(outcome.match_effect, Some(MatchEffect::SecondHalf));
    let heard = expected(&outcome);
    let played = classic_mindsets(&state);
    assert!(
        heard.values().any(|m| *m != 0),
        "somebody reacted: {heard:?}"
    );
    for (id, mindset) in &heard {
        assert_eq!(played.get(id), Some(mindset), "{id}");
    }
}

/// Given a classic match whose second half has begun by the time the words are carried to it
/// When they are
/// Then nothing claims they reached the pitch.
#[test]
fn words_that_arrive_after_play_resumed_claim_nothing() {
    let state = fresh();
    let mut outcome = talk(&state, InteractionKind::PreMatchTalk);
    play_classic_until(&state, MatchPhase::SecondHalf);
    outcome.kind = InteractionKind::HalfTimeTalk;
    outcome.match_effect = None;

    state.update_game(|game| super::reach_the_pitch(&state, game, &mut outcome));

    assert_eq!(outcome.match_effect, None);
    let recorded = state
        .get_game(|g| g.interactions.records.last().and_then(|r| r.match_effect))
        .flatten();
    assert_eq!(
        recorded,
        Some(MatchEffect::WholeMatch),
        "the record is untouched"
    );
}

/// Given a classic session built before the squad's morale changed
/// When the manager then answers the press before the match
/// Then the session reads the squad again.
#[test]
fn pre_match_questions_are_read_into_the_session() {
    let state = fresh();
    set_home_morale(&state, 100);
    let asked = request(InteractionKind::PreMatchPress);
    let choices: Vec<Choice> = offer(&state, &asked)
        .expect("an offer")
        .topics
        .iter()
        .map(|topic| Choice {
            topic: topic.id.clone(),
            option: topic.options[0].clone(),
        })
        .collect();

    commit(&state, &asked, &choices, false).expect("answered");

    assert!(classic_mindsets(&state).values().any(|m| *m > 0));
}

/// Given a classic session built before the squad's morale changed
/// When the manager changes his eleven before kick-off
/// Then the session reads the squad again.
#[test]
fn a_change_to_the_eleven_is_read_into_the_session() {
    let state = fresh();
    set_home_morale(&state, 100);
    let (off, on) = state
        .with_live_match(|session| {
            let snapshot = session.snapshot();
            (
                snapshot.home_team.players[10].id.clone(),
                snapshot.home_bench[0].id.clone(),
            )
        })
        .expect("a session");

    apply_match_command(
        &state,
        MatchCommand::PreMatchSwap {
            side: Side::Home,
            player_off_id: off,
            player_on_id: on,
        },
    )
    .expect("swapped");

    assert!(classic_mindsets(&state).values().all(|m| *m == 15));
}

/// Given a managed match at half time and a save that is reading the career and the match,
/// When the manager's half-time talk arrives at the one moment between the two reads,
/// Then the snapshot is one moment: the talk waits for the snapshot (it is recorded in neither the
///   career nor the match), and a snapshot taken after it holds it in both. The save never
///   writes a match that holds the order beside a career with no record of the talk.
///
/// The seam places the talk at the gap exactly; the check that it is held back is bounded (the
/// talk cannot finish while the snapshot holds the career), and a split read lets it finish.
#[test]
fn a_save_never_holds_the_half_time_order_without_the_record_or_the_record_without_the_order() {
    use crate::application::saving::{snapshot_for_save, test_seam, SaveSnapshot};
    use ofm_core::interactive_match::saved;
    use std::sync::{mpsc, Arc};
    use std::time::Duration;

    let state = Arc::new(fresh());
    start_interactive_match_internal(&state).expect("interactive");
    to_half_time(&state);
    let (done_tx, done_rx) = mpsc::channel();
    let (handle_tx, handle_rx) = mpsc::channel();
    let talked = {
        let state = Arc::clone(&state);
        move || {
            let state = Arc::clone(&state);
            let done = done_tx.clone();
            let handle = std::thread::spawn(move || {
                talk(&state, InteractionKind::HalfTimeTalk);
                let _ = done.send(());
            });
            let _ = handle_tx.send(handle);
            // A talk that can finish now was not held back by the snapshot. Under a split read
            // it finishes within milliseconds; held back, it cannot finish at all, so the wait
            // runs out. (The bound only decides how long a failure would have to be slow.)
            done_rx.recv_timeout(Duration::from_secs(1)).is_ok()
        }
    };
    let (finished_in_the_gap_tx, finished_in_the_gap_rx) = mpsc::channel();
    test_seam::set(
        &state,
        Box::new(move || {
            let _ = finished_in_the_gap_tx.send(talked());
        }),
    );
    let SaveSnapshot {
        game,
        in_progress: stored,
        ..
    } = snapshot_for_save(&state).expect("a snapshot");
    test_seam::clear();

    let recorded = |g: &ofm_core::game::Game| {
        g.interactions
            .records
            .iter()
            .any(|r| r.match_effect == Some(MatchEffect::SecondHalf))
    };
    let ordered = |m: &Option<db::interactive_match_repo::StoredMatch>| {
        m.as_ref().is_some_and(|m| {
            let (_, decoded) = saved::decode(&m.payload).expect("a checkpoint");
            decoded
                .command_log()
                .iter()
                .any(|e| e.envelope.command.name() == "set_mindset")
        })
    };
    assert!(
        !finished_in_the_gap_rx.recv().expect("the seam ran"),
        "the talk got in between the career read and the match read"
    );
    assert_eq!(
        recorded(&game),
        ordered(&stored),
        "the snapshot holds the talk in one half only"
    );
    assert!(!recorded(&game), "this snapshot is from before the talk");

    // The talk then completes (joined, not polled) and the next snapshot holds it in both.
    handle_rx
        .recv()
        .expect("the talk thread")
        .join()
        .expect("the talk finished");
    let SaveSnapshot {
        game: after,
        in_progress: stored_after,
        ..
    } = snapshot_for_save(&state).expect("a snapshot");
    assert!(recorded(&after) && ordered(&stored_after));
}

/// Given a classic match and a managed (spatial) match each finished through the one finalisation,
/// When the recorded team lines are read back,
/// Then the classic match's lines say the classic engine measured them (tackles counted, passes the
///   chain log) and the managed match's say the managed engine did (no tackle event, every pass).
#[test]
fn each_engine_stamps_the_lines_of_the_match_it_played() {
    use crate::application::live_match::finish_live_match;
    use domain::stats::{MatchCoverage, PassFamily};

    let classic = fresh();
    finish_live_match(&classic).expect("a classic finish");
    let lines = classic
        .get_stats_state(|stats| stats.team_matches.clone())
        .expect("stats");
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert_eq!(line.coverage, MatchCoverage::CLASSIC);
        assert!(line.counts_tackles());
        assert_eq!(line.coverage.pass_family(), PassFamily::Chain);
    }

    let managed = fresh();
    start_interactive_match_internal(&managed).expect("interactive");
    for _ in 0..200 {
        let out = advance_interactive_match_internal(
            &managed,
            AdvanceRequest {
                target: AdvanceTarget::ToEnd,
                stop_at_key_events: false,
            },
            0,
            false,
        )
        .expect("advance");
        if out.stop == StopReason::Finished {
            break;
        }
    }
    crate::application::interactive_match::finish_interactive_match_internal(&managed)
        .expect("a managed finish");
    let lines = managed
        .get_stats_state(|stats| stats.team_matches.clone())
        .expect("stats");
    assert_eq!(lines.len(), 2);
    for line in &lines {
        assert_eq!(line.coverage, MatchCoverage::SPATIAL);
        assert!(!line.counts_tackles());
        assert_eq!(line.coverage.pass_family(), PassFamily::Spatial);
    }
}

/// Given a managed match the file holds exactly, and then play that moves the clock on,
/// When the backend is asked whether the file holds the career,
/// Then it does not: match progress is an unsaved change the career revision never shows, and the
///   session is not cleared over it. Once the state is saved again the match is closable.
#[test]
fn play_after_a_save_is_an_unsaved_change_and_blocks_a_quiet_close() {
    let state = fresh();
    start_interactive_match_internal(&state).expect("interactive");
    state.note_current_state_saved();
    assert!(
        !state.has_unsaved_changes(),
        "the file holds the match as it is"
    );

    to_half_time(&state);

    assert!(
        state.has_unsaved_changes(),
        "the clock moved on after the save"
    );
    assert!(
        !state.clear_game_if_saved(),
        "the career is not cleared over the match"
    );
    assert!(
        state.with_interactive_match(|_| ()).is_some(),
        "the match is still there"
    );

    state.note_current_state_saved();
    assert!(state.clear_game_if_saved());
    assert!(state.with_interactive_match(|_| ()).is_none());
}

/// Given a managed match in progress,
/// When a save takes its snapshot (the checkpoint and the marker are made together),
/// Then the progress the marker records is exactly the progress of the checkpoint that was encoded:
///   restoring the stored match gives a match at the marker's progress. A marker that could be
///   later than its file would let a close go through with the difference lost.
#[test]
fn the_marker_records_the_progress_of_the_checkpoint_it_was_taken_with() {
    use crate::application::saving::snapshot_for_save;
    use ofm_core::interactive_match::saved;

    let state = fresh();
    start_interactive_match_internal(&state).expect("interactive");
    to_half_time(&state);

    let snapshot = snapshot_for_save(&state).expect("a snapshot");
    let stored = snapshot.in_progress.expect("a match is stored");
    let (_, restored) = saved::decode(&stored.payload).expect("the checkpoint restores");

    assert_eq!(
        snapshot.marker.match_progress,
        Some(restored.progress()),
        "the marker describes the file, not a later moment"
    );
}

/// Given a managed match being played (not paused) and a saved career,
/// When the player saves and closes,
/// Then the career closes (the match is paused first so it cannot outrun the save), and what the file
///   holds restores as that match, still at the clock the save recorded.
#[test]
fn save_and_close_during_a_running_match_closes_and_stores_the_match() {
    use crate::application::saving::{close_session, CloseOutcome, CloseRequest};
    use db::save_manager::SaveManager;

    let state = fresh();
    start_interactive_match_internal(&state).expect("interactive");
    let dir = std::env::temp_dir().join(format!("ofm-close-match-{}", crate::test_temp::unique()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let mut saves = SaveManager::init(&dir).expect("saves");
    let game = state.get_game(|g| g.clone()).expect("a game");
    let id = saves.create_save(&game, "Running match").expect("a save");
    state.set_save_id(id.clone());

    let outcome = close_session(&state, &mut saves, CloseRequest::Save);

    assert_eq!(outcome, Ok(CloseOutcome::Closed));
    assert!(state.get_game(|_| ()).is_none());
    let stored = saves
        .load_interactive_match(&id)
        .expect("readable")
        .expect("a match was stored")
        .expect("it decodes");
    assert!(ofm_core::interactive_match::saved::decode(&stored.payload).is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Given a career the file holds and a managed match then started for today's fixture,
/// When the backend is asked whether the file holds the career,
/// Then it does not: a match in progress is part of what a save stores, so closing now asks (the
///   conservative answer; nothing is ever closed over a match the file has not seen).
#[test]
fn starting_a_match_after_a_save_makes_the_state_unsaved() {
    let state = fresh();
    state.note_current_state_saved();
    assert!(!state.has_unsaved_changes());

    start_interactive_match_internal(&state).expect("interactive");

    assert!(state.has_unsaved_changes());
}
