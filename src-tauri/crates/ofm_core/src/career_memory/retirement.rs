use domain::career_memory::{DatePrecision, MilestoneKind, SubjectKind};
use domain::player::Player;

use super::{Occasion, milestone, with_memory};
use crate::game::Game;

/// A followed player has stopped playing: it is recorded as his, dated by the archive's own date.
/// The game's retired-player record still holds the career; this is the line on his timeline.
pub fn observe_retirement(game: &mut Game, player: &Player, retired_on: &str, season: u32) {
    with_memory(game, |_, memory| {
        if !memory.tracked_players.contains(&player.id) {
            return;
        }
        let club = player.team_id.clone().unwrap_or_default();
        memory.record(milestone(
            SubjectKind::Player,
            &player.id,
            MilestoneKind::Retirement,
            format!("player:{}:retired", player.id),
            &Occasion {
                season,
                date: retired_on,
                precision: DatePrecision::Day,
                club_id: &club,
                competition_id: "",
                fixture_id: "",
                value: 0,
                detail: "",
            },
        ));
        memory.open_injuries.remove(&player.id);
    });
}
