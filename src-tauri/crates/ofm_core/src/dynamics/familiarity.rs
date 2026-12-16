//! How well a player knows the club he is at: his recorded matches for it, and whether he has only
//! just arrived. Both come from facts the game holds; a player whose record says nothing is neither
//! new nor settled.

use chrono::{Duration, NaiveDate};
use domain::dynamics::ClubFamiliarity;
use domain::player::{Player, PlayerMovementKind};

use crate::game::Game;

/// Days after a recorded arrival during which a player who has not yet played much is unsettled.
pub const UNSETTLED_DAYS: i64 = 150;
/// Appearances for the club from which an arrival is no longer unsettled.
pub const UNSETTLED_BELOW: u16 = 8;
/// Appearances for the club from which a player is settled in it.
pub const SETTLED_FROM: u16 = 20;

/// Matches he is recorded as having played for `club_id` since the game began keeping them.
pub fn appearances_for(player: &Player, club_id: &str) -> u16 {
    player
        .morale_core
        .familiarity
        .as_ref()
        .filter(|f| f.club_id == club_id)
        .map_or(0, |f| f.appearances)
}

/// The day he last arrived at `club_id`, where his history records one.
pub fn arrival_at(player: &Player, club_id: &str) -> Option<NaiveDate> {
    player
        .movement_history
        .iter()
        .rev()
        .find(|m| {
            m.to_team_id.as_deref() == Some(club_id)
                && matches!(
                    m.kind,
                    PlayerMovementKind::PermanentTransfer
                        | PlayerMovementKind::LoanStart
                        | PlayerMovementKind::LoanToBuy
                        | PlayerMovementKind::FreeAgentSigning
                )
        })
        .and_then(|m| NaiveDate::parse_from_str(&m.date, "%Y-%m-%d").ok())
}

/// The day the game began counting appearances in this career.
pub fn tracked_since(game: &Game) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&game.dynamics.tracking_since, "%Y-%m-%d").ok()
}

/// A recent arrival who has not yet played much for the club. An arrival before the game began
/// counting (`since`) is not one: what he has played since was never counted, so a save from
/// before it reads as neutral.
pub fn is_unsettled(
    player: &Player,
    club_id: &str,
    on: NaiveDate,
    since: Option<NaiveDate>,
) -> bool {
    appearances_for(player, club_id) < UNSETTLED_BELOW
        && arrival_at(player, club_id).is_some_and(|arrived| {
            since.is_some_and(|since| arrived >= since)
                && on - arrived <= Duration::days(UNSETTLED_DAYS)
        })
}

/// Whether the manager has welcomed him since this arrival.
pub fn welcomed_since_arrival(player: &Player, club_id: &str) -> bool {
    let welcomed = player
        .morale_core
        .familiarity
        .as_ref()
        .filter(|f| f.club_id == club_id)
        .and_then(|f| f.welcomed_on.as_deref())
        .and_then(|date| NaiveDate::parse_from_str(date, "%Y-%m-%d").ok());
    match (welcomed, arrival_at(player, club_id)) {
        (Some(welcomed), Some(arrived)) => welcomed >= arrived,
        _ => false,
    }
}

/// His familiarity with `club_id`, started afresh if what he holds is of another club.
pub fn familiarity_mut<'a>(player: &'a mut Player, club_id: &str) -> &'a mut ClubFamiliarity {
    let held = player
        .morale_core
        .familiarity
        .get_or_insert_with(ClubFamiliarity::default);
    if held.club_id != club_id {
        *held = ClubFamiliarity {
            club_id: club_id.to_string(),
            ..ClubFamiliarity::default()
        };
    }
    held
}

/// One more match played for `club_id`.
pub fn record_appearance(player: &mut Player, club_id: &str) {
    let held = familiarity_mut(player, club_id);
    held.appearances = held.appearances.saturating_add(1);
}
