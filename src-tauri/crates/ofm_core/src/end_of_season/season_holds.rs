//! What still holds a season back once the player's own league tables are finished: the rest of
//! their pyramid, a national cup final, a continental tie of their club, and the leagues that play
//! the same calendar year.

use super::berths;
use super::{
    CONCURRENT_START_WINDOW_DAYS, first_league_round, has_a_fixture_still_to_come,
    has_a_reachable_remaining_tie, is_cup_edition_finished, is_league_season_ended,
    season_has_started,
};
use crate::game::Game;
use domain::league::{CompetitionFormat, CompetitionScope, CompetitionType, League};

/// Whether something outside the player's own finished tables must still be played before the
/// season can turn over. `user_leagues` are those tables, all complete.
pub(super) fn something_still_holds_the_season(
    game: &Game,
    user_leagues: &[&League],
    user_id: &str,
) -> bool {
    // The rest of the user's own pyramid has to be finished too, or the
    // rollover fires while a division below is still playing and the
    // ladder skips the whole country. Brazil is the shipped case: its
    // first division starts in January and its second in March, so at
    // the first division's last matchday the second still had eight
    // rounds to go. Promotion happened every *other* season, and the
    // second division skipped a calendar year each time.
    //
    // Waiting costs nothing on the calendar — the first division's next
    // season still starts on its own date in January. Only tiers that
    // have actually kicked off can block, so a division whose fixtures
    // were never generated cannot strand a career.
    let user_countries: std::collections::BTreeSet<&str> = user_leagues
        .iter()
        .filter_map(|league| league.country_id.as_deref())
        .collect();
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    // The season the player's own tables are settling. A cup already renewed for the next
    // edition (its opener near enough for the daily cup hook) belongs to that next season,
    // not this one: its unplayed next bracket must not hold this rollover back for ever.
    let settling_season = user_leagues
        .iter()
        .map(|league| league.season)
        .max()
        .unwrap_or(0);
    // A national cup of the user's country has to be won before the season turns over:
    // a final left to the next season would be renewed over, unplayed.
    if a_user_national_cup_is_still_to_win(game, &user_countries, settling_season, &today) {
        return true;
    }
    // A continental tie the club is still alive in belongs to this season too.
    if crate::league_phase::has_a_tie_left_to_play(
        &game.competitions,
        user_id,
        settling_season,
        &today,
    ) {
        return true;
    }
    let countrymen_still_playing = game.competitions.iter().any(|competition| {
        berths::is_ladder_tier(competition)
            && competition
                .country_id
                .as_deref()
                .is_some_and(|country| user_countries.contains(country))
            && season_has_started(competition)
            && !is_league_season_ended(competition)
            && has_a_fixture_still_to_come(competition, &today)
    });
    // Nor can the rollover fire while another country's league that runs the same calendar
    // year is still playing. With real calendars a 34-round league finishes in April and a
    // 46-round one in late June: rolling over at the first left the second mid-season, which
    // is then skipped by the regeneration, finishes alone, and sits idle until the
    // *following* rollover, whose renewed season starts a month after it. In the FM24 world
    // that was a full calendar year with no Premier League, and every later season played
    // from May to January. "The same year" is read from the fixtures, not from a declared
    // start month that a package may leave at its default: the leagues' first rounds fall
    // within two months of the user's. A league on the other side of the year (Brazil,
    // starting in January) is not concurrent and still rolls over on its own calendar.
    let user_first_rounds: Vec<chrono::NaiveDate> = user_leagues
        .iter()
        .filter_map(|league| first_league_round(league))
        .collect();
    let concurrent_league_still_playing = game.competitions.iter().any(|competition| {
        berths::is_ladder_tier(competition)
            && competition
                .country_id
                .as_deref()
                .is_some_and(|country| !user_countries.contains(country))
            && first_league_round(competition).is_some_and(|first| {
                user_first_rounds.iter().any(|user_first| {
                    (first - *user_first).num_days().abs() <= CONCURRENT_START_WINDOW_DAYS
                })
            })
            && season_has_started(competition)
            && !is_league_season_ended(competition)
            && has_a_fixture_still_to_come(competition, &today)
    });
    countrymen_still_playing || concurrent_league_still_playing
}

/// Whether a national cup of the player's own country still has this season's final to win.
///
/// Only cups with authored rules wait: a generated cup keeps the old behaviour and never holds the
/// rollover back. For the cups that do wait, only a tie dated on or after today can still be
/// played, so a stranded one cannot block the rollover for ever, and a cup already renewed for the
/// next edition belongs to the season after the one being settled and never blocks it.
fn a_user_national_cup_is_still_to_win(
    game: &Game,
    user_countries: &std::collections::BTreeSet<&str>,
    settling_season: u32,
    today: &str,
) -> bool {
    game.competitions.iter().any(|competition| {
        competition.kind == CompetitionType::Cup
            && competition.scope == CompetitionScope::Domestic
            && competition.rules.format == CompetitionFormat::Knockout
            && competition.rules.cup.is_authored()
            && competition
                .country_id
                .as_deref()
                .is_some_and(|country| user_countries.contains(country))
            && competition.season <= settling_season
            && !competition.fixtures.is_empty()
            && !is_cup_edition_finished(competition)
            && has_a_reachable_remaining_tie(competition, today)
    })
}
