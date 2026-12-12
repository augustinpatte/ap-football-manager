//! Fixtures the game still holds: those of the competitions in play and of archived editions.

use domain::league::Fixture;

use crate::game::Game;

/// Every fixture held, live competitions first.
pub(crate) fn held(game: &Game) -> impl Iterator<Item = &Fixture> {
    game.competitions_in_play()
        .iter()
        .flat_map(|c| c.fixtures.iter())
        .chain(game.edition_archive.iter().flat_map(|e| e.fixtures.iter()))
}

/// Minutes from which a goal counts as late.
pub(crate) const LATE_MINUTE: u8 = 75;

/// Goals `club` scored and conceded from [`LATE_MINUTE`] on, from a fixture's stored report.
/// `None` when the fixture has none.
pub(crate) fn late_goals(fixture: &Fixture, club: &str) -> Option<(u32, u32)> {
    let report = fixture.result.as_ref()?.report.as_ref()?;
    let ours = if fixture.home_team_id == club {
        "Home"
    } else {
        "Away"
    };
    let mut late = (0, 0);
    for event in report
        .events
        .iter()
        .filter(|e| is_goal(&e.event_type) && e.minute >= LATE_MINUTE)
    {
        if event.side == ours {
            late.0 += 1;
        } else {
            late.1 += 1;
        }
    }
    Some(late)
}

pub(crate) fn is_goal(event_type: &str) -> bool {
    matches!(event_type, "Goal" | "PenaltyGoal")
}
