//! What the manager can do about his dressing room beyond talking to it: welcome an arrival, and
//! answer an influential player's serious concern.

use chrono::NaiveDate;
use domain::dynamics::{ConcernReply, ConcernResponse, DynamicsEvent, DynamicsEventKind};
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

/// Days before the same player can be answered again; a talk's own cooldown is the same field.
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
fn answerable<'a>(game: &'a Game, player_id: &str) -> Result<(&'a Player, String), &'static str> {
    let club = game.manager.team_id.clone().ok_or(NO_SERIOUS_CONCERN)?;
    let today = game.clock.current_date.date_naive();
    let player = game
        .players
        .iter()
        .find(|p| {
            p.id == player_id
                && p.team_id.as_deref() == Some(club.as_str())
                && p.squad_role == SquadRole::Senior
                && !p.retired
        })
        .ok_or(NO_SERIOUS_CONCERN)?;
    let serious = player
        .morale_core
        .unresolved_issue
        .as_ref()
        .is_some_and(|issue| issue.severity >= SERIOUS_GRIEVANCE_SEVERITY);
    if !serious {
        return Err(NO_SERIOUS_CONCERN);
    }
    if !is_influential(game, &club, player_id, today) {
        return Err(NOT_INFLUENTIAL);
    }
    let on_cooldown = player
        .morale_core
        .talk_cooldown_until
        .as_deref()
        .and_then(|day| NaiveDate::parse_from_str(day, "%Y-%m-%d").ok())
        .is_some_and(|until| until > today);
    if on_cooldown {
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
    let until = (today + chrono::Duration::days(ANSWER_COOLDOWN_DAYS))
        .format("%Y-%m-%d")
        .to_string();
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
    player.morale_core.talk_cooldown_until = Some(until);
    let reply = ConcernReply {
        date: date.clone(),
        player_id: player_id.to_string(),
        player_name: player.match_name.clone(),
        response,
        trust_before: before,
        trust_after: after,
        still_unresolved: player.morale_core.unresolved_issue.is_some(),
    };
    game.dynamics.follow(&club);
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

#[cfg(test)]
mod tests;
