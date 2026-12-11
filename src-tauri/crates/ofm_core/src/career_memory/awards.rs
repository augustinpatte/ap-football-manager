use domain::career_memory::{DatePrecision, MilestoneKind, SubjectKind};

use super::{Occasion, milestone, with_memory};
use crate::game::Game;
use crate::season_awards::SeasonAwards;

/// The individual awards of a finished division's season. Only the winner of each is remembered,
/// and only if the memory follows him: the table of everyone else's is the awards screen's.
/// Most appearances is a count, not an honour, and is left out.
pub fn observe_awards(
    game: &mut Game,
    awards: &SeasonAwards,
    season: u32,
    competition_id: &str,
    date: &str,
) {
    let winners = [
        ("goldenBoot", awards.golden_boot.first()),
        ("assistKing", awards.assist_king.first()),
        ("playerOfYear", awards.player_of_year.first()),
        ("cleanSheetKing", awards.clean_sheet_king.first()),
        ("youngPlayer", awards.young_player.first()),
    ];
    with_memory(game, |_, memory| {
        for (award, winner) in winners {
            let Some(winner) = winner else { continue };
            if !memory.tracked_players.contains(&winner.player_id) {
                continue;
            }
            memory.record(milestone(
                SubjectKind::Player,
                &winner.player_id,
                MilestoneKind::AwardWon,
                format!(
                    "player:{}:award:{award}:{competition_id}:{season}",
                    winner.player_id
                ),
                &Occasion {
                    season,
                    date,
                    precision: DatePrecision::Day,
                    club_id: &winner.team_id,
                    competition_id,
                    fixture_id: "",
                    value: winner.value.round().max(0.0) as u32,
                    detail: award,
                },
            ));
        }
    });
}
