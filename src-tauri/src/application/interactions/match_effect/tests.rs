//! The words reach the pitch: through the real command path, on real match sessions.

use std::collections::BTreeMap;

use domain::interactions::{InteractionKind, MatchEffect, ReactionBand};
use ofm_core::interactive_match::{AdvanceRequest, AdvanceTarget, StopReason};
use ofm_core::state::StateManager;

use crate::application::interactions::{commit, offer, Offer, Outcome, Request};
use crate::application::interactive_match::{
    advance_interactive_match_internal, start_interactive_match_internal,
};
use crate::application::live_match::start_live_match_with_identity;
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
                ReactionBand::Positive => 50,
                ReactionBand::Neutral => 0,
                ReactionBand::Negative => -50,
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
