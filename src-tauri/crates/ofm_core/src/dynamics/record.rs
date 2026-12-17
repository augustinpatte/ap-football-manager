//! What a finished match adds to the dressing room: an appearance for the club to everyone who
//! played, and a start together to each pair of the manager's eleven. Competitive matches only;
//! friendlies are no evidence of who works together when it counts.

use std::collections::BTreeSet;

use engine::EventType;

use super::familiarity::record_appearance;
use crate::game::Game;

/// Records the match of `home` and `away` (their players' positions in `game.players`).
pub(crate) fn record_match(
    game: &mut Game,
    fixture_id: &str,
    home: (&str, &[usize]),
    away: (&str, &[usize]),
    report: &engine::MatchReport,
) {
    if !is_competitive(game, fixture_id) {
        return;
    }
    let came_on: BTreeSet<&str> = report
        .events
        .iter()
        .filter(|e| e.event_type == EventType::Substitution)
        .filter_map(|e| e.player_id.as_deref())
        .collect();
    let manager_club = game.manager.team_id.clone();
    for (club_id, positions) in [home, away] {
        let mut starters = Vec::new();
        for &position in positions {
            let player = &mut game.players[position];
            let played = report
                .player_stats
                .get(&player.id)
                .is_some_and(|s| s.minutes_played > 0);
            if !played {
                continue;
            }
            record_appearance(player, club_id);
            if !came_on.contains(player.id.as_str()) {
                starters.push(player.id.clone());
            }
        }
        if manager_club.as_deref() == Some(club_id) {
            game.dynamics.follow(club_id);
            let on = game.clock.current_date.format("%Y-%m-%d").to_string();
            game.dynamics.record_eleven_on(&starters, &on);
        }
    }
}

fn is_competitive(game: &Game, fixture_id: &str) -> bool {
    game.league
        .iter()
        .chain(&game.competitions)
        .flat_map(|c| &c.fixtures)
        .find(|f| f.id == fixture_id)
        .is_some_and(|f| f.is_competitive())
}

#[cfg(test)]
mod tests;
