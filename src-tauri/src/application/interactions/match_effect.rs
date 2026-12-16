//! Carries words that have just been recorded onto the pitch: to the classic live session, or to
//! the managed 2D match as a journaled command. Called inside the game lock that recorded them
//! (lock order: game, then match). Play can still advance under the match's own lock in between,
//! which is why the record says the words reached the pitch only when a match says it took them.

use domain::interactions::{InteractionKind, MatchEffect};
use ofm_core::game::Game;
use ofm_core::state::StateManager;

use super::Outcome;

/// The engine command of the one half-time talk of a match; a repeat is answered, not re-applied.
const HALF_TIME_COMMAND: &str = "mindset:halfTime";

/// Applies what a fresh record means for the match in hand and writes on the record what it
/// reached. Pre-match words reach every way the match can be played, since each reads the record
/// when it starts, so the classic session already built is read again. Pre-match questions to the
/// press change morale, which that session must also read again.
pub(super) fn reach_the_pitch(state: &StateManager, game: &mut Game, outcome: &mut Outcome) {
    if outcome.skipped {
        return;
    }
    let effect = match outcome.kind {
        InteractionKind::PreMatchTalk => {
            state.with_live_match(|session| session.refresh_mindsets(game));
            // Every way the match can still be started reads the record.
            Some(MatchEffect::WholeMatch)
        }
        InteractionKind::PreMatchPress => {
            state.with_live_match(|session| session.refresh_mindsets(game));
            None
        }
        InteractionKind::HalfTimeTalk => half_time(state, game).then_some(MatchEffect::SecondHalf),
        InteractionKind::TeamMeeting
        | InteractionKind::PostMatchTalk
        | InteractionKind::PostMatchPress => None,
    };
    let Some(effect) = effect else {
        return;
    };
    outcome.match_effect = Some(effect);
    if let Some(record) = game
        .interactions
        .records
        .iter_mut()
        .rev()
        .find(|r| r.key == outcome.key)
    {
        record.match_effect = Some(effect);
    }
}

/// Whether the second half takes the words. A managed 2D match under way takes them as a command;
/// the classic session reads its sides again, which it does only while still at half time.
fn half_time(state: &StateManager, game: &Game) -> bool {
    let managed = state.with_interactive_match(|m| {
        m.second_half_mindsets(game)
            .is_some_and(|map| m.set_mindsets(HALF_TIME_COMMAND, &map).is_ok())
    });
    match managed {
        Some(applied) => applied,
        None => state
            .with_live_match(|session| session.refresh_mindsets(game))
            .unwrap_or(false),
    }
}

#[cfg(test)]
mod tests;
