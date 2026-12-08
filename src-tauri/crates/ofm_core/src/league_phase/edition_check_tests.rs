//! The edition check, proved on valid editions and on editions corrupted in exactly one way.
//!
//! A check that has never been shown to refuse anything proves nothing, so each rule it enforces has
//! a negative control: a valid edition altered in the single way that breaks that rule, which the
//! check must name.

use super::edition_check::{EditionFault, verify_scheduled};
use super::profiles;
use super::tests::drawn;
use domain::league::League;

fn valid(rules: domain::league_phase::LeaguePhaseRules) -> League {
    drawn(rules, 5)
}

fn associations(league: &League) -> &std::collections::BTreeMap<String, String> {
    &league.league_phase.as_ref().unwrap().associations
}

/// Given an edition drawn and scheduled by the builder, under each of the three shipped formats
/// When its fixtures are checked
/// Then every rule holds: the check accepts what the builder makes.
#[test]
fn every_shipped_format_builds_an_edition_the_check_accepts() {
    for rules in [
        profiles::champions_league_2026(),
        profiles::europa_league_2026(),
        profiles::conference_league_2026(),
    ] {
        assert_eq!(verify_scheduled(&valid(rules)), Ok(()));
    }
}

/// Given a valid edition with one fixture removed
/// When it is checked
/// Then the missing fixture is named: the count is the format's, not "whatever was scheduled".
#[test]
fn a_missing_fixture_is_detected() {
    let mut league = valid(profiles::champions_league_2026());
    league.fixtures.pop();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::FixtureCount {
            found: 143,
            expected: 144
        })
    ));
}

/// Given a valid edition where one fixture is a club against itself, another against a club that is
///       not in the field
/// When each is checked
/// Then each invalid opponent is named.
#[test]
fn an_invalid_opponent_is_detected() {
    let mut league = valid(profiles::champions_league_2026());
    league.fixtures[0].away_team_id = league.fixtures[0].home_team_id.clone();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::SelfMatch { .. })
    ));
    let mut league = valid(profiles::champions_league_2026());
    league.fixtures[0].away_team_id = "ghost".into();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::UnknownClub { .. })
    ));
}

/// Given a valid edition in which a fixture is re-pointed at a club of the home side's own
///       association (a pairing that cannot be new, since those clubs never meet)
/// When it is checked
/// Then the same-association pairing is named.
#[test]
fn a_same_association_pairing_is_detected() {
    let mut league = valid(profiles::champions_league_2026());
    let home = league.fixtures[0].home_team_id.clone();
    let mate = associations(&league)
        .iter()
        .find(|(club, association)| **club != home && **association == associations(&league)[&home])
        .map(|(club, _)| club.clone())
        .expect("the test field has an association with two clubs");
    league.fixtures[0].away_team_id = mate;
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::SameAssociation { .. })
    ));
}

/// Given a valid edition with one fixture's home and away sides swapped
/// When it is checked
/// Then the home/away imbalance of the two clubs is named.
#[test]
fn a_home_away_imbalance_is_detected() {
    let mut league = valid(profiles::champions_league_2026());
    let fixture = &mut league.fixtures[0];
    std::mem::swap(&mut fixture.home_team_id, &mut fixture.away_team_id);
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::HomeAwayImbalance { .. })
    ));
}

/// Given a valid edition in which one fixture is moved onto a matchday its home club already plays
/// When it is checked
/// Then the clash is named: no club plays twice on a matchday.
#[test]
fn a_club_playing_twice_on_a_matchday_is_detected() {
    let mut league = valid(profiles::champions_league_2026());
    let club = league.fixtures[0].home_team_id.clone();
    let first = league.fixtures[0].matchday;
    let other = league
        .fixtures
        .iter()
        .position(|f| f.matchday != first && (f.home_team_id == club || f.away_team_id == club))
        .unwrap();
    league.fixtures[other].matchday = first;
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::MatchdayClash { .. })
    ));
}

/// Given a valid edition where two fixtures share an id, one where a date is unreadable, and one
///       whose field has lost a club
/// When each is checked
/// Then each is named.
#[test]
fn a_duplicate_id_a_bad_date_and_a_wrong_field_are_detected() {
    let mut league = valid(profiles::champions_league_2026());
    league.fixtures[1].id = league.fixtures[0].id.clone();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::DuplicateFixtureId { .. })
    ));
    let mut league = valid(profiles::champions_league_2026());
    league.fixtures[0].date = "soon".into();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::BadFixture { .. })
    ));
    let mut league = valid(profiles::champions_league_2026());
    league.participant_ids[0] = "someone-else".into();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::Field { .. })
    ));
}

/// Given a valid edition whose record of the pots has two clubs in each other's pots
/// When it is checked
/// Then the opponents per pot no longer match what each club was given.
#[test]
fn pots_that_do_not_match_the_fixtures_are_detected() {
    let mut league = valid(profiles::champions_league_2026());
    let state = league.league_phase.as_mut().unwrap();
    let (a, b) = (state.pots[0][0].clone(), state.pots[3][0].clone());
    state.pots[0][0] = b;
    state.pots[3][0] = a;
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::WrongOpponentsInPot { .. }) | Err(EditionFault::HomeAwayImbalance { .. })
    ));
}
