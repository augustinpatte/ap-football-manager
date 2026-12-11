//! The club's monthly reading of its own players' development (see `domain::development_history`).
//!
//! Called at the end of every day by `turn::process_day_common`, after the day's football, so it
//! reads the state the day produced and changes nothing in it: no random draw, no player field.
//! A player is read on the day the club first keeps readings, on the day he arrives (or comes back
//! from outside the club), and on the first of each month after. The club's own players are the
//! ones whose contract it holds, so a player on loan to another club is still read and a player on
//! loan *to* this club is not: his development is not the club's to keep.

use domain::development_history::{DevelopmentSample, SampleKind, attribute_values, group_means};
use domain::player::{Player, SquadRole};
use serde::Serialize;

use crate::academy_assessment::AcademyLens;
use crate::game::Game;

/// A youngster's ceiling band is kept up to this age; older players' ceilings are not a story.
const ASSESSED_UNTIL_AGE: i32 = 21;

fn sample_of(
    player: &Player,
    club: &str,
    today: &str,
    kind: SampleKind,
    lens: Option<&AcademyLens<'_>>,
    age: i32,
) -> DevelopmentSample {
    let attributes = attribute_values(&player.attributes);
    let (technical, mental, physical) = group_means(&attributes);
    DevelopmentSample {
        date: today.to_string(),
        kind,
        club_id: player.team_id.clone().unwrap_or_else(|| club.to_string()),
        on_loan: player.active_loan.is_some(),
        youth: player.squad_role == SquadRole::Youth,
        ovr: player.ovr,
        technical,
        mental,
        physical,
        attributes: attributes.to_vec(),
        season_minutes: player.stats.minutes_played,
        season_appearances: player.stats.appearances,
        season_injured_days: player.stats.injured_days,
        market_value: player.market_value,
        assessed_ceiling: lens
            .filter(|_| age <= ASSESSED_UNTIL_AGE)
            .and_then(|lens| lens.ceiling_range_of(player))
            .map(|range| (range.low, range.high)),
    }
}

/// Whether the player joined the club after the last reading held of him: a new stint of ownership,
/// whose first day is read like any arrival. A player sold and signed again has readings from his
/// first stint, and without this his second would begin at the next month's first, with nothing
/// to say the weeks between were not the club's. A renewal, a loan and its return are not arrivals
/// (`joined_current_club_on` ignores them).
fn arrived_since_last_reading(player: &Player, held: &[DevelopmentSample]) -> bool {
    match (player.joined_current_club_on(), held.last()) {
        (Some(joined), Some(last)) => joined > last.date.as_str(),
        _ => false,
    }
}

/// Reads the club's own players when a reading is due. Nothing else changes.
pub fn observe_day(game: &mut Game, today: &str) {
    let Some(club) = game.manager.team_id.clone() else {
        return;
    };
    let Ok(date) = chrono::NaiveDate::parse_from_str(today, "%Y-%m-%d") else {
        return;
    };
    let first_look = !game.development.is_tracking();
    let first_of_month = today.ends_with("-01");
    let readings: Vec<(String, DevelopmentSample)> = {
        let lens = AcademyLens::of(game);
        game.players
            .iter()
            .filter(|p| p.contract_club_id() == Some(club.as_str()))
            .filter_map(|player| {
                let held = game.development.of(&player.id);
                let kind = if first_look {
                    SampleKind::Baseline
                } else if held.is_empty() || arrived_since_last_reading(player, held) {
                    SampleKind::Arrival
                } else if first_of_month {
                    SampleKind::Monthly
                } else {
                    return None;
                };
                let age = domain::age::age_on_or_unknown(date, &player.date_of_birth);
                Some((
                    player.id.clone(),
                    sample_of(player, &club, today, kind, lens.as_ref(), age),
                ))
            })
            .collect()
    };
    let owned: std::collections::HashSet<String> = game
        .players
        .iter()
        .filter(|p| p.contract_club_id() == Some(club.as_str()))
        .map(|p| p.id.clone())
        .collect();
    let history = &mut game.development;
    if first_look {
        history.tracking_since = today.to_string();
    }
    for (id, sample) in readings {
        history.record(&id, sample);
    }
    history.trim(|id| owned.contains(id));
}

/// What the profile asks for: the readings of one player, owned now or not.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerDevelopment {
    pub player_id: String,
    /// The day the club began to keep readings; empty if it has not.
    pub tracking_since: String,
    /// Whether the club holds his contract today (he may have been sold, or have retired).
    pub owned_now: bool,
    pub retired: bool,
    pub samples: Vec<DevelopmentSample>,
}

pub fn query_player_development(game: &Game, player_id: &str) -> Option<PlayerDevelopment> {
    let active = game.players.iter().find(|p| p.id == player_id);
    let retired = game.retired_players.iter().any(|p| p.id == player_id);
    if active.is_none() && !retired {
        return None;
    }
    let club = game.manager.team_id.as_deref();
    Some(PlayerDevelopment {
        player_id: player_id.to_string(),
        tracking_since: game.development.tracking_since.clone(),
        owned_now: active.is_some_and(|p| club.is_some() && p.contract_club_id() == club),
        retired,
        samples: game.development.of(player_id).to_vec(),
    })
}

#[cfg(test)]
mod tests;
