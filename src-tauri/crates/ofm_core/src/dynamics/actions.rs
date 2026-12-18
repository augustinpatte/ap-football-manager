//! What the manager can do about his dressing room beyond talking to it: welcome an arrival, and
//! answer an influential player's serious concern.

use chrono::NaiveDate;
use domain::dynamics::{
    ConcernExpectation, ConcernLock, ConcernReply, ConcernResponse, DynamicsEvent,
    DynamicsEventKind,
};
use domain::player::{Player, PlayerIssueCategory, SERIOUS_GRIEVANCE_SEVERITY, SquadRole};

use super::influence::{Tier, hierarchy};

use super::familiarity::{familiarity_mut, is_unsettled, tracked_since, welcomed_since_arrival};
use crate::game::Game;
use crate::player_events::capped_by_unresolved_issue;

/// The small lift a welcome gives, once per arrival; a serious grievance allows none.
pub const WELCOME_MORALE: u8 = 2;

/// Refusals, as translation keys.
pub const NOT_A_NEWCOMER: &str = "be.error.dynamics.notNewcomer";
pub const ALREADY_WELCOMED: &str = "be.error.dynamics.alreadyWelcomed";
pub const NO_SERIOUS_CONCERN: &str = "be.error.dynamics.noSeriousConcern";
pub const NOT_INFLUENTIAL: &str = "be.error.dynamics.notInfluential";
pub const ANSWERED_LATELY: &str = "be.error.dynamics.concernAnsweredLately";
pub const RESPONSE_NOT_AVAILABLE: &str = "be.error.dynamics.responseNotAvailable";
/// The grievance was answered and still stands: there is nothing more to say until it changes.
pub const ALREADY_ANSWERED: &str = "be.error.dynamics.concernAlreadyAnswered";
/// The screen's picture (career, club, grievance) is not the game's any more.
pub const CONCERN_CHANGED: &str = "be.error.dynamics.concernChanged";

/// Days the answer to a grievance is still "lately": the first stretch of a lock, which says so.
/// After it the same grievance is "already answered", not answerable again. Read from the lock on
/// the grievance (`DynamicsState::concern_locks`), not from the display history of replies, which
/// holds twenty, nor from a player's talk cooldown, which other code treats as "talked today".
pub const ANSWER_COOLDOWN_DAYS: i64 = 14;
/// What a reply can move his trust in the manager: a hearing, a reminder of what was promised, a
/// brush-off. Never his morale (a serious grievance allows none) and never the grievance itself.
const LISTEN_TRUST: i16 = 2;
const EXPLAIN_TRUST: i16 = 1;
const DISCUSS_TRUST: i16 = 3;
const DECLINE_TRUST: i16 = -2;

/// Welcomes a recently arrived senior of the manager's club: his arrival then weighs half as much
/// on the side's cohesion, and his morale lifts a little. Once per arrival.
pub fn welcome(game: &mut Game, player_id: &str) -> Result<(), &'static str> {
    let club = game.manager.team_id.clone().ok_or(NOT_A_NEWCOMER)?;
    let today = game.clock.current_date.date_naive();
    let since = tracked_since(game);
    let player = game
        .players
        .iter_mut()
        .find(|p| p.id == player_id)
        .filter(|p| {
            p.team_id.as_deref() == Some(club.as_str())
                && p.squad_role == SquadRole::Senior
                && is_unsettled(p, &club, today, since)
        })
        .ok_or(NOT_A_NEWCOMER)?;
    if welcomed_since_arrival(player, &club) {
        return Err(ALREADY_WELCOMED);
    }
    let date = today.format("%Y-%m-%d").to_string();
    familiarity_mut(player, &club).welcomed_on = Some(date.clone());
    let lift = capped_by_unresolved_issue(WELCOME_MORALE as i8, player).max(0) as u8;
    player.morale = player.morale.saturating_add(lift).min(100);
    let name = player.match_name.clone();
    game.dynamics.follow(&club);
    game.dynamics.record(DynamicsEvent {
        date,
        kind: DynamicsEventKind::Welcomed,
        player_id: Some(player_id.to_string()),
        player_name: Some(name),
        band: None,
    });
    Ok(())
}

/// Whether the player is a leader or influential in the manager's own room.
pub fn is_influential(game: &Game, club_id: &str, player_id: &str, on: NaiveDate) -> bool {
    hierarchy(game, club_id, on)
        .iter()
        .any(|s| s.player_id == player_id && matches!(s.tier, Tier::Leader | Tier::Influential))
}

/// The senior of the manager's club who may be answered now, or why not.
fn answerable<'a>(game: &'a Game, player_id: &str) -> Result<(&'a Player, &'a str), &'static str> {
    let club = game.manager.team_id.as_deref().ok_or(NO_SERIOUS_CONCERN)?;
    let today = game.clock.current_date.date_naive();
    let player = super::seniors(game, club)
        .find(|p| p.id == player_id)
        .ok_or(NO_SERIOUS_CONCERN)?;
    let serious = player
        .morale_core
        .unresolved_issue
        .as_ref()
        .is_some_and(|issue| issue.severity >= SERIOUS_GRIEVANCE_SEVERITY);
    if !serious {
        return Err(NO_SERIOUS_CONCERN);
    }
    if !is_influential(game, club, player_id, today) {
        return Err(NOT_INFLUENTIAL);
    }
    // A grievance answered and still standing is locked: for the cooldown "lately", then for good
    // ("already answered"), because words cannot settle a wage or a place and a hearing moves trust
    // once per grievance, not once a fortnight. A different kind of grievance is a new situation.
    let lock = (game.dynamics.club_id == club)
        .then(|| {
            player
                .morale_core
                .unresolved_issue
                .as_ref()
                .and_then(|issue| game.dynamics.lock_on(player_id, &issue.category))
        })
        .flatten();
    let within_cooldown = |on: &str| {
        NaiveDate::parse_from_str(on, "%Y-%m-%d")
            .is_ok_and(|day| day + chrono::Duration::days(ANSWER_COOLDOWN_DAYS) > today)
    };
    if let Some(lock) = lock {
        return Err(if within_cooldown(&lock.answered_on) {
            ANSWERED_LATELY
        } else {
            ALREADY_ANSWERED
        });
    }
    // A save from before locks existed holds the answer only in the record. It still counts for
    // its own fortnight (what it counted for when it was given); an answer the lock regime made
    // and released is not read this way, because it is dated after locks began.
    let since = game.dynamics.locks_since.as_str();
    let answered_before_locks = game.dynamics.club_id == club
        && game.dynamics.concern_replies.iter().any(|reply| {
            reply.player_id == player_id
                && reply.still_unresolved
                && (since.is_empty() || reply.date.as_str() < since)
                && within_cooldown(&reply.date)
        });
    if answered_before_locks {
        return Err(ANSWERED_LATELY);
    }
    Ok((player, club))
}

/// A commitment the club has already made him that the manager can honestly go over: a promise of
/// time he is waiting on, or renewal talks that are open.
fn has_fulfillable_commitment(player: &Player) -> bool {
    let core = &player.morale_core;
    let category = core.unresolved_issue.as_ref().map(|issue| &issue.category);
    core.pending_promise.is_some()
        || (category == Some(&PlayerIssueCategory::Contract) && core.renewal_state.is_some())
}

/// What the manager may say to this player now, validated here: nothing for a player who is not
/// influential, whose concern is not serious, or who has been answered lately.
pub fn concern_options(game: &Game, player_id: &str) -> Vec<ConcernResponse> {
    let Ok((player, _)) = answerable(game, player_id) else {
        return Vec::new();
    };
    let category = player
        .morale_core
        .unresolved_issue
        .as_ref()
        .map(|issue| &issue.category);
    let mut options = vec![ConcernResponse::Listen];
    if matches!(
        category,
        Some(PlayerIssueCategory::Morale | PlayerIssueCategory::PlayingTime)
    ) {
        options.push(ConcernResponse::Explain);
    }
    if has_fulfillable_commitment(player) {
        options.push(ConcernResponse::Discuss);
    }
    options.push(ConcernResponse::Decline);
    options
}

/// Answers an influential player's serious concern, once in a while. The answer moves his trust a
/// little and is written down; it settles nothing: his grievance, his wage and his place stay as
/// they were, no new promise is made and no morale is lifted.
pub fn respond_to_concern(
    game: &mut Game,
    player_id: &str,
    response: ConcernResponse,
) -> Result<ConcernReply, &'static str> {
    if !concern_options(game, player_id).contains(&response) {
        // Name the reason where there is one, rather than a bare "not available".
        return Err(answerable(game, player_id)
            .err()
            .unwrap_or(RESPONSE_NOT_AVAILABLE));
    }
    let today = game.clock.current_date.date_naive();
    let date = today.format("%Y-%m-%d").to_string();
    let club = game.manager.team_id.clone().ok_or(NO_SERIOUS_CONCERN)?;
    let player = game
        .players
        .iter_mut()
        .find(|p| p.id == player_id)
        .ok_or(NO_SERIOUS_CONCERN)?;
    let morale_issue = matches!(
        player
            .morale_core
            .unresolved_issue
            .as_ref()
            .map(|issue| &issue.category),
        Some(PlayerIssueCategory::Morale)
    );
    let change = match response {
        ConcernResponse::Listen => LISTEN_TRUST,
        ConcernResponse::Explain if morale_issue => EXPLAIN_TRUST,
        ConcernResponse::Explain => 0,
        ConcernResponse::Discuss => DISCUSS_TRUST,
        ConcernResponse::Decline => DECLINE_TRUST,
    };
    let before = player.morale_core.manager_trust;
    let after = (i16::from(before) + change).clamp(0, 100) as u8;
    player.morale_core.manager_trust = after;
    let reply = ConcernReply {
        date: date.clone(),
        player_id: player_id.to_string(),
        player_name: player.match_name.clone(),
        response,
        trust_before: before,
        trust_after: after,
        still_unresolved: player.morale_core.unresolved_issue.is_some(),
    };
    let category = player
        .morale_core
        .unresolved_issue
        .as_ref()
        .map(|issue| issue.category.clone());
    game.dynamics.follow(&club);
    // From the first answer of this build on, answers have locks: the one recorded below must never
    // read as one given before locks existed.
    if game.dynamics.locks_since.is_empty() {
        game.dynamics.locks_since = date.clone();
    }
    if let Some(category) = category {
        game.dynamics.lock_concern(ConcernLock {
            player_id: player_id.to_string(),
            category,
            answered_on: date.clone(),
        });
    }
    game.dynamics.record_reply(reply.clone());
    game.dynamics.record(DynamicsEvent {
        date,
        kind: DynamicsEventKind::ConcernAnswered,
        player_id: Some(player_id.to_string()),
        player_name: Some(reply.player_name.clone()),
        band: None,
    });
    Ok(reply)
}

/// [`respond_to_concern`] for an answer chosen on a screen: refused, writing nothing, unless the
/// game still holds what the screen showed (this career, this club, this kind of grievance).
pub fn respond_to_expected_concern(
    game: &mut Game,
    player_id: &str,
    response: ConcernResponse,
    expected: &ConcernExpectation,
) -> Result<ConcernReply, &'static str> {
    let kind = game
        .players
        .iter()
        .find(|p| p.id == player_id)
        .and_then(|p| p.morale_core.unresolved_issue.as_ref())
        .map(|issue| &issue.category);
    let as_shown = game.career_token == expected.career_token
        && game.manager.team_id.as_deref() == Some(expected.club_id.as_str())
        && kind == Some(&expected.category);
    if !as_shown {
        return Err(CONCERN_CHANGED);
    }
    respond_to_concern(game, player_id, response)
}

#[cfg(test)]
mod tests;
