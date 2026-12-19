//! Whether a club still has matches to play in a league-phase competition: what a season's end has
//! to wait for, and nothing more.

use domain::league::{FixtureStatus, League};
use domain::league_phase::{CompetitionStage, KnockoutStage, KnockoutTie};

/// Whether `club` is still in the edition: it plays league-phase matches yet, or it has not lost
/// its latest tie (a tie it won counts until the final, whose next round may not be drawn yet).
/// False for a club that is not in the edition, was knocked out, or has played its final.
pub fn club_is_still_in(league: &League, club: &str) -> bool {
    let Some(state) = league.league_phase.as_ref() else {
        return false;
    };
    if !state.seeding.iter().any(|id| id == club) {
        return false;
    }
    match state.stage {
        CompetitionStage::Created | CompetitionStage::Completed => false,
        CompetitionStage::LeaguePhaseScheduled | CompetitionStage::LeaguePhaseInProgress => true,
        CompetitionStage::LeaguePhaseCompleted => state
            .outcome
            .as_ref()
            .is_none_or(|outcome| !outcome.eliminated.iter().any(|id| id == club)),
        CompetitionStage::KnockoutPlayoffs
        | CompetitionStage::RoundOf16
        | CompetitionStage::QuarterFinals
        | CompetitionStage::SemiFinals
        | CompetitionStage::Final => {
            let latest: Option<&KnockoutTie> = state
                .ties
                .iter()
                .filter(|tie| tie.seeded_team_id == club || tie.unseeded_team_id == club)
                .max_by_key(|tie| tie.stage.index());
            match latest {
                // A direct qualifier waits for the round of 16 to be drawn.
                None => state
                    .outcome
                    .as_ref()
                    .is_some_and(|outcome| outcome.direct.iter().any(|id| id == club)),
                Some(tie) => match tie.resolution.as_ref() {
                    None => true,
                    Some(resolution) => {
                        resolution.winner_id == club && tie.stage != KnockoutStage::Final
                    }
                },
            }
        }
    }
}

/// Whether `competition` has a match the day loop can still reach: scheduled, competitive, dated
/// today or later. A fixture the clock has passed is never played, so it cannot hold anything back.
fn has_a_reachable_match(competition: &League, today: &str) -> bool {
    competition.fixtures.iter().any(|fixture| {
        fixture.is_competitive()
            && fixture.status == FixtureStatus::Scheduled
            && fixture.date.as_str() >= today
    })
}

/// Whether `club` has a reachable competitive obligation left in any of `competitions`: the club is still
/// in a drawn edition of a season no later than `settling_season`, and the edition still has a
/// match ahead (the club's own, or the other tie whose result draws the next round it is waiting
/// for). Never true for a club that is out, an edition not drawn, a next edition, or fixtures the
/// clock has left behind.
pub fn has_a_tie_left_to_play(
    competitions: &[League],
    club: &str,
    settling_season: u32,
    today: &str,
) -> bool {
    competitions.iter().any(|competition| {
        competition.league_phase.is_some()
            && competition.season <= settling_season
            && club_is_still_in(competition, club)
            && has_a_reachable_match(competition, today)
    })
}
