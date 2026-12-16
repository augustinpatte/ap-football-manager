//! What the manager can do about his dressing room beyond talking to it: welcome an arrival.

use domain::dynamics::{DynamicsEvent, DynamicsEventKind};
use domain::player::SquadRole;

use super::familiarity::{familiarity_mut, is_unsettled, tracked_since, welcomed_since_arrival};
use crate::game::Game;
use crate::player_events::capped_by_unresolved_issue;

/// The small lift a welcome gives, once per arrival; a serious grievance allows none.
pub const WELCOME_MORALE: u8 = 2;

/// Refusals, as translation keys.
pub const NOT_A_NEWCOMER: &str = "be.error.dynamics.notNewcomer";
pub const ALREADY_WELCOMED: &str = "be.error.dynamics.alreadyWelcomed";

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

#[cfg(test)]
mod tests;
