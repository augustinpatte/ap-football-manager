//! Scenario tests: what may name an old line's competition, and what may not.

use domain::edition_archive::CompletedEdition;
use domain::league::{Fixture, FixtureCompetition, League};

use super::{CompetitionIndex, LineKey};
use crate::game::Game;

fn fixture(id: &str, home: &str, away: &str) -> Fixture {
    Fixture {
        id: id.into(),
        home_team_id: home.into(),
        away_team_id: away.into(),
        competition: FixtureCompetition::League,
        ..Fixture::default()
    }
}

fn league(id: &str, season: u32, fixtures: Vec<Fixture>) -> League {
    League {
        id: id.into(),
        season,
        fixtures,
        ..League::default()
    }
}

fn edition(id: &str, season: u32, fixtures: Vec<Fixture>) -> CompletedEdition {
    let mut game = crate::test_support::empty_game();
    game.competitions = vec![league(id, season, fixtures)];
    CompletedEdition {
        competition_id: id.into(),
        season,
        completed_on: String::new(),
        champion_id: String::new(),
        participant_ids: Vec::new(),
        standings: Vec::new(),
        groups: Vec::new(),
        knockout_rounds: Vec::new(),
        fixtures: game.competitions.remove(0).fixtures,
        movements: None,
        league_phase: None,
    }
}

fn game() -> Game {
    let mut game = crate::test_support::empty_game();
    game.competitions = vec![league("en1", 2027, vec![fixture("now", "a", "b")])];
    game.edition_archive = vec![edition("fr1", 2026, vec![fixture("then", "c", "d")])];
    game
}

fn key<'a>(season: u32, fixture_id: &'a str, home: &'a str, away: &'a str) -> LineKey<'a> {
    LineKey {
        recorded: "",
        season,
        fixture_id,
        home,
        away,
    }
}

/// Given a line without a competition, whose fixture a live competition of its season holds, and one
///   whose fixture an archived edition of its season holds
/// Then each is named by that record.
#[test]
fn a_live_fixture_and_an_archived_one_name_their_competition() {
    let game = game();
    let now = CompetitionIndex::of_season(&game, 2027);
    assert_eq!(now.resolve(key(2027, "now", "a", "b")), Some("en1"));
    let then = CompetitionIndex::of_season(&game, 2026);
    assert_eq!(then.resolve(key(2026, "then", "c", "d")), Some("fr1"));
}

/// Given a fixture no record holds, one whose clubs differ from the record, and one of another season
/// Then the line stays unidentified; a recorded competition is always taken as written.
#[test]
fn nothing_is_guessed() {
    let game = game();
    let now = CompetitionIndex::of_season(&game, 2027);
    assert_eq!(now.resolve(key(2027, "gone", "a", "b")), None);
    assert_eq!(now.resolve(key(2027, "now", "b", "a")), None);
    assert_eq!(now.resolve(key(2026, "then", "c", "d")), None);
    let recorded = LineKey {
        recorded: "es1",
        ..key(2027, "now", "a", "b")
    };
    assert_eq!(now.resolve(recorded), Some("es1"));
}

/// Given two records claiming the same fixture for different competitions
/// Then neither is believed.
#[test]
fn records_that_disagree_name_nothing() {
    let mut game = game();
    game.competitions
        .push(league("cup", 2027, vec![fixture("now", "a", "b")]));
    let index = CompetitionIndex::of_season(&game, 2027);
    assert_eq!(index.resolve(key(2027, "now", "a", "b")), None);
}
