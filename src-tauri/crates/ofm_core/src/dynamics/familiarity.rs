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
///
/// A loan turned into a purchase is not an arrival: he was already there, and the club's
/// appearances and any welcome he has had carry on. The conversion is read as the continuation of
/// the loan it follows, so the arrival is the day the loan began, unless he left the club in
/// between (and so really did arrive again).
pub fn arrival_at(player: &Player, club_id: &str) -> Option<NaiveDate> {
    let arrived_here = |m: &&domain::player::PlayerMovementEntry| {
        m.to_team_id.as_deref() == Some(club_id)
            && matches!(
                m.kind,
                PlayerMovementKind::PermanentTransfer
                    | PlayerMovementKind::LoanStart
                    | PlayerMovementKind::LoanToBuy
                    | PlayerMovementKind::FreeAgentSigning
            )
    };
    let history = &player.movement_history;
    let last = history.iter().rposition(|m| arrived_here(&m))?;
    let mut arrival = &history[last];
    if arrival.kind == PlayerMovementKind::LoanToBuy
        && let Some(start) = history[..last].iter().rposition(|m| {
            m.kind == PlayerMovementKind::LoanStart && m.to_team_id.as_deref() == Some(club_id)
        })
    {
        let left_between = history[start + 1..last]
            .iter()
            .any(|m| m.from_team_id.as_deref() == Some(club_id));
        if !left_between {
            arrival = &history[start];
        }
    }
    NaiveDate::parse_from_str(&arrival.date, "%Y-%m-%d").ok()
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

#[cfg(test)]
mod tests {
    use super::*;
    use domain::player::PlayerMovementEntry;

    fn movement(date: &str, kind: PlayerMovementKind, from: &str, to: &str) -> PlayerMovementEntry {
        PlayerMovementEntry {
            date: date.to_string(),
            kind,
            from_team_id: Some(from.to_string()),
            from_team_name: None,
            to_team_id: Some(to.to_string()),
            to_team_name: None,
            fee: None,
            loan_end_date: None,
            contract: None,
            release_reason: None,
        }
    }

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    fn history(entries: Vec<PlayerMovementEntry>) -> domain::contract_ledger::MovementLedger {
        domain::contract_ledger::MovementLedger::restore(entries, None, None, 0)
    }

    fn with_history(extra: Vec<PlayerMovementEntry>) -> Player {
        let mut player = crate::world::test_fixtures::player_at("p", "club", "2030-06-30");
        let mut entries = vec![movement(
            "2026-08-01",
            PlayerMovementKind::LoanStart,
            "parent",
            "club",
        )];
        entries.extend(extra);
        player.movement_history = history(entries);
        player
    }

    /// Given a player on loan at a club who is then signed outright by it,
    /// When his arrival is read,
    /// Then it is the day the loan began: the conversion is a continuation, not a new arrival.
    #[test]
    fn a_loan_made_permanent_is_not_a_new_arrival() {
        let player = with_history(vec![movement(
            "2027-01-10",
            PlayerMovementKind::LoanToBuy,
            "parent",
            "club",
        )]);
        assert_eq!(arrival_at(&player, "club"), Some(day("2026-08-01")));
    }

    /// Given the same player, who went back to his parent club and was then bought by the club,
    /// When his arrival is read,
    /// Then the purchase is an arrival: he did leave in between.
    #[test]
    fn leaving_between_the_loan_and_the_purchase_makes_the_purchase_a_new_arrival() {
        let player = with_history(vec![
            movement(
                "2026-12-01",
                PlayerMovementKind::LoanReturn,
                "club",
                "parent",
            ),
            movement(
                "2027-07-10",
                PlayerMovementKind::PermanentTransfer,
                "parent",
                "club",
            ),
        ]);
        assert_eq!(arrival_at(&player, "club"), Some(day("2027-07-10")));
    }

    /// Given a loan converted at the club and a welcome given before the conversion,
    /// When the welcome is looked up,
    /// Then it still stands: he cannot be welcomed again for a purchase.
    #[test]
    fn a_welcome_before_the_conversion_still_counts() {
        let mut player = with_history(vec![movement(
            "2027-01-10",
            PlayerMovementKind::LoanToBuy,
            "parent",
            "club",
        )]);
        let held = familiarity_mut(&mut player, "club");
        held.welcomed_on = Some("2026-08-20".to_string());
        assert!(welcomed_since_arrival(&player, "club"));
    }

    /// A genuine new arrival (an outright transfer in) is still one.
    #[test]
    fn a_transfer_in_is_still_an_arrival() {
        let mut player = with_history(Vec::new());
        player.movement_history = history(vec![movement(
            "2027-01-10",
            PlayerMovementKind::PermanentTransfer,
            "other",
            "club",
        )]);
        assert_eq!(arrival_at(&player, "club"), Some(day("2027-01-10")));
    }
}
