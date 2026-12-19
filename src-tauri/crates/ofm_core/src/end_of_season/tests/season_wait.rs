//! What the season's end waits for: the club's own unfinished continental tie, and nothing else; and
//! the season a manager with no club of their own is rolled over on.

use super::super::*;
use super::{add_division, at, calendar_game};
use crate::league_phase::profiles;
use crate::league_phase::tests::{drawn, play};
use domain::league::{CompetitionScope, CompetitionType, MatchResult};
use domain::league_phase::KnockoutStage;

/// A continental edition drawn from `club-NN`, played to the first semifinal.
fn edition_at_the_semifinals() -> League {
    let mut league = drawn(profiles::champions_league_2026(), 40);
    league.id = "europe-cl".into();
    while league
        .league_phase
        .as_ref()
        .unwrap()
        .ties_of(KnockoutStage::SemiFinals)
        .next()
        .is_none()
    {
        let index = league
            .fixtures
            .iter()
            .position(|fixture| fixture.status == FixtureStatus::Scheduled)
            .expect("the edition reaches its semifinals");
        play(&mut league, index, None);
    }
    league
}

fn semifinal_clubs(league: &League) -> Vec<(String, String)> {
    league
        .league_phase
        .as_ref()
        .unwrap()
        .ties_of(KnockoutStage::SemiFinals)
        .map(|tie| (tie.seeded_team_id.clone(), tie.unseeded_team_id.clone()))
        .collect()
}

/// Plays both legs of the semifinal `club` is in, so that `club` wins (`true`) or loses it.
fn play_semifinal_of(league: &mut League, club: &str, club_wins: bool) {
    let tie = league
        .league_phase
        .as_ref()
        .unwrap()
        .ties_of(KnockoutStage::SemiFinals)
        .find(|tie| tie.seeded_team_id == club || tie.unseeded_team_id == club)
        .cloned()
        .unwrap();
    for id in &tie.fixture_ids {
        let index = league.fixtures.iter().position(|f| &f.id == id).unwrap();
        let club_is_home = league.fixtures[index].home_team_id == club;
        let (home, away) = match (club_is_home, club_wins) {
            (true, true) | (false, false) => (2, 0),
            _ => (0, 2),
        };
        play(league, index, Some((home, away)));
    }
}

fn first_unplayed_date(league: &League) -> String {
    league
        .fixtures
        .iter()
        .filter(|fixture| fixture.status == FixtureStatus::Scheduled)
        .map(|fixture| fixture.date.clone())
        .min()
        .expect("something is left to play")
}

/// The manager's club and its finished domestic league, in a game whose clock is the day before the
/// continental edition's next unplayed match.
fn game_with(european: League, club: &str) -> Game {
    let day_before = {
        let first = first_unplayed_date(&european);
        let date = chrono::NaiveDate::parse_from_str(&first, "%Y-%m-%d").unwrap();
        date - chrono::Duration::days(1)
    };
    let now = at(
        chrono::Datelike::year(&day_before),
        chrono::Datelike::month(&day_before),
        chrono::Datelike::day(&day_before),
    );
    let mut game = calendar_game(now);
    let teams: Vec<String> = (0..8).map(|i| format!("club-{i:02}")).collect();
    assert!(
        teams.iter().any(|id| id == club),
        "the club must be in the domestic league"
    );
    let mut division = crate::schedule::generate_league("eng-d1", 2026, &teams, at(2026, 8, 8));
    division.region_id = Some("europe".into());
    division.country_id = Some("ENG".into());
    division.scope = CompetitionScope::Domestic;
    for fixture in &mut division.fixtures {
        fixture.competition_id = "eng-d1".into();
        fixture.status = FixtureStatus::Completed;
        fixture.result = Some(MatchResult {
            home_goals: 1,
            ..Default::default()
        });
    }
    game.competitions.push(division);
    game.competitions.push(european);
    game.manager.hire(club.to_string());
    game.sync_legacy_league();
    game
}

fn european_mut(game: &mut Game) -> &mut League {
    game.competitions
        .iter_mut()
        .find(|c| c.id == "europe-cl")
        .unwrap()
}

/// Given the last domestic match is played and the club is in a continental semifinal still ahead,
/// When the season is asked about, Then it is not complete; after the club's final it is.
#[test]
fn a_continental_semifinal_ahead_holds_the_season_and_the_final_releases_it() {
    let european = edition_at_the_semifinals();
    let club = semifinal_clubs(&european)[0].0.clone();
    // The domestic league needs the club: use a club that is in `club-00..07`; pick that semifinalist's
    // place by renaming nothing — the edition's clubs are fixed, so find a semifinalist in range.
    let in_range = |id: &String| id.as_str() < "club-08";
    let Some(club) = semifinal_clubs(&european)
        .into_iter()
        .flat_map(|(a, b)| [a, b])
        .find(in_range)
        .or(Some(club).filter(in_range))
    else {
        panic!("no semifinalist among club-00..07 for this draw; widen the domestic league");
    };
    let mut game = game_with(european, &club);
    // Control: the same world without the continental edition is over, so the wait is the edition's.
    let mut without = game.clone();
    without.competitions.retain(|c| c.id != "europe-cl");
    without.sync_legacy_league();
    assert!(
        is_season_complete(&without),
        "control: the domestic season is over"
    );
    assert!(!is_season_complete(&game), "a semifinal is ahead");

    // The club wins its semifinal: the other one is still to play, and the final is undrawn.
    play_semifinal_of(european_mut(&mut game), &club, true);
    game.sync_legacy_league();
    let day = first_unplayed_date(european_mut(&mut game));
    game.clock.current_date = at(2026, 1, 1)
        + (chrono::NaiveDate::parse_from_str(&day, "%Y-%m-%d").unwrap()
            - chrono::NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    assert!(
        !is_season_complete(&game),
        "the club is through and waits for a final that is not drawn"
    );

    // Everything else is played out: the final is the club's, and then it is over.
    let european = european_mut(&mut game);
    while european.league_phase.as_ref().unwrap().stage
        != domain::league_phase::CompetitionStage::Completed
    {
        let index = european
            .fixtures
            .iter()
            .position(|fixture| fixture.status == FixtureStatus::Scheduled)
            .unwrap();
        play(european, index, None);
    }
    game.clock.current_date = at(2027, 7, 1);
    game.sync_legacy_league();
    assert!(
        is_season_complete(&game),
        "the final is played: the rollover is available"
    );
}

/// Given the club lost its semifinal, another semifinal still to play, a next edition, and fixtures
/// the clock has left behind, When the season is asked about, Then none of them holds it back.
#[test]
fn only_the_clubs_own_reachable_current_edition_waits() {
    let european = edition_at_the_semifinals();
    let club = semifinal_clubs(&european)
        .into_iter()
        .flat_map(|(a, b)| [a, b])
        .find(|id| id.as_str() < "club-08")
        .expect("a semifinalist among club-00..07");

    // Eliminated: the other semifinal is still reachable, but it is not the club's.
    let mut eliminated = european.clone();
    play_semifinal_of(&mut eliminated, &club, false);
    let mut game = game_with(eliminated, &club);
    assert!(
        is_season_complete(&game),
        "a club that is out is not waited for"
    );

    // A next edition belongs to the next season.
    let mut game_next = game_with(european.clone(), &club);
    european_mut(&mut game_next).season += 1;
    assert!(
        is_season_complete(&game_next),
        "the next edition does not hold this season"
    );

    // Fixtures the clock has passed will never be played.
    let mut stale = game_with(european.clone(), &club);
    stale.clock.current_date = at(2031, 1, 1);
    stale.sync_legacy_league();
    assert!(
        is_season_complete(&stale),
        "stale fixtures cannot hold a season for ever"
    );

    // A club that is not in the edition at all.
    let mut absent = game_with(european, &club);
    european_mut(&mut absent)
        .league_phase
        .as_mut()
        .unwrap()
        .seeding
        .retain(|id| *id != club);
    assert!(is_season_complete(&absent));

    // The wait is a property of the state, not of the day: eliminated stays released.
    game.clock.current_date += chrono::Duration::days(1);
    assert!(is_season_complete(&game));
}

/// Given a manager dismissed from an English club, with a country (Argentina) that finished its
/// season later,
/// When the rollover reads the season it settles,
/// Then it reads the pacing club's division, with no table, position or award attributed to the
///      unemployed manager.
#[test]
fn an_unemployed_managers_rollover_is_read_from_the_pacing_club_and_attributes_nothing() {
    let mut game = calendar_game(at(2035, 11, 20));
    add_division(&mut game, "eng-d1", "europe", at(2034, 8, 1));
    add_division(&mut game, "ar-d1", "south-america", at(2035, 2, 1));
    game.competitions[0].country_id = Some("ENG".to_string());
    game.competitions[1].country_id = Some("ARG".to_string());
    for competition in &mut game.competitions {
        competition.kind = CompetitionType::League;
        for fixture in &mut competition.fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(MatchResult::default());
        }
    }
    game.manager.hire("eng-d1-0".to_string());
    game.manager
        .ensure_open_career_entry("eng-d1-0", "Eng 0", "2034-08-01");
    game.manager.fire("2035-02-01");
    game.sync_legacy_league();

    let england_ended = game.competitions[0]
        .fixtures
        .iter()
        .map(|f| f.date.clone())
        .max()
        .unwrap();
    let argentina_ended = game.competitions[1]
        .fixtures
        .iter()
        .map(|f| f.date.clone())
        .max()
        .unwrap();
    assert!(
        argentina_ended > england_ended,
        "Argentina finished later: it is what the old rule read"
    );

    let opening = rollover_opening(&game, "2035-11-20", "").expect("the world rolls over");
    assert_eq!(
        opening.division_id, "eng-d1",
        "the pacing club's country dates the season"
    );
    assert_eq!(opening.last_fixture_date, england_ended);
    assert!(!opening.user_has_division);
    assert!(opening.user_standing.is_none());
    assert_eq!(opening.user_position, 0);
    assert!(opening.summary.without_user_division);
}

/// The mirror of the case above: the manager's last club is in the country that finished LATER and
/// is listed second, so "the first ladder" and "the slowest ladder" are both the other country.
#[test]
fn the_rollover_follows_the_pacing_club_when_it_is_not_the_first_or_the_earliest() {
    let mut game = calendar_game(at(2035, 11, 20));
    add_division(&mut game, "eng-d1", "europe", at(2034, 8, 1));
    add_division(&mut game, "ar-d1", "south-america", at(2035, 2, 1));
    game.competitions[0].country_id = Some("ENG".to_string());
    game.competitions[1].country_id = Some("ARG".to_string());
    for competition in &mut game.competitions {
        for fixture in &mut competition.fixtures {
            fixture.status = FixtureStatus::Completed;
            fixture.result = Some(MatchResult::default());
        }
    }
    game.manager.hire("ar-d1-0".to_string());
    game.manager
        .ensure_open_career_entry("ar-d1-0", "Ar 0", "2035-02-01");
    game.manager.fire("2035-08-01");
    game.sync_legacy_league();

    let opening = rollover_opening(&game, "2035-11-20", "").expect("the world rolls over");
    assert_eq!(opening.division_id, "ar-d1");
    assert!(!opening.user_has_division && opening.user_standing.is_none());
}
