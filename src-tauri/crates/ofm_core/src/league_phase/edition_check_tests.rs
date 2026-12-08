//! The edition check, proved on valid editions and on editions corrupted in exactly one way.
//!
//! A check that has never been shown to refuse anything proves nothing, so each corruption below
//! alters a valid edition in a single way and the check must name that exact fault.
//!
//! Not every fault has a corruption of its own: `WrongMatchCount` and `TooManyFromAssociation` are
//! reached only after the matchday, pairing and opponents-per-pot rules have passed, and an edition
//! with a full, matchday-complete fixture list that satisfies those cannot break them. They are
//! defence in depth, and are not claimed here.

use super::edition_check::{EditionFault, verify_scheduled};
use super::profiles;
use super::tests::drawn;
use domain::league::{FixtureStatus, League};

fn valid(rules: domain::league_phase::LeaguePhaseRules) -> League {
    drawn(rules, 5)
}

fn champions_league() -> League {
    valid(profiles::champions_league_2026())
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

/// Given a competition that has no league-phase rules
/// When it is checked
/// Then it is named as not a league phase.
#[test]
fn a_competition_without_league_phase_rules_is_detected() {
    let mut league = champions_league();
    league.rules.league_phase = None;
    assert_eq!(
        verify_scheduled(&league),
        Err(EditionFault::NotALeaguePhase)
    );
}

/// Given a valid edition with one fixture removed
/// When it is checked
/// Then the missing fixture is named: the count is the format's, not "whatever was scheduled".
#[test]
fn a_missing_fixture_is_detected() {
    let mut league = champions_league();
    league.fixtures.pop();
    assert_eq!(
        verify_scheduled(&league),
        Err(EditionFault::FixtureCount {
            found: 143,
            expected: 144
        })
    );
}

/// Given a valid edition in which a fixture is a club against itself
/// When it is checked
/// Then the self-match is named.
#[test]
fn a_club_playing_itself_is_detected() {
    let mut league = champions_league();
    league.fixtures[0].away_team_id = league.fixtures[0].home_team_id.clone();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::SelfMatch { .. })
    ));
}

/// Given a valid edition in which a fixture is against a club that is not in the field
/// When it is checked
/// Then the unknown club is named.
#[test]
fn an_opponent_outside_the_field_is_detected() {
    let mut league = champions_league();
    league.fixtures[0].away_team_id = "ghost".into();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::UnknownClub { .. })
    ));
}

/// Given a valid edition in which one fixture repeats another's pairing with the sides reversed
/// When it is checked
/// Then the repeated pairing is named.
#[test]
fn a_repeated_pairing_is_detected() {
    let mut league = champions_league();
    let (home, away) = (
        league.fixtures[0].home_team_id.clone(),
        league.fixtures[0].away_team_id.clone(),
    );
    league.fixtures[1].home_team_id = away;
    league.fixtures[1].away_team_id = home;
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::RepeatedPairing { .. })
    ));
}

/// Given a valid edition in which a fixture is re-pointed at a club of the home side's own
///       association (a pairing that cannot be new, since those clubs never meet)
/// When it is checked
/// Then the same-association pairing is named.
#[test]
fn a_same_association_pairing_is_detected() {
    let mut league = champions_league();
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
    let mut league = champions_league();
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
    let mut league = champions_league();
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

/// Given a valid edition in which two fixtures share an id
/// When it is checked
/// Then the duplicate id is named.
#[test]
fn a_duplicate_fixture_id_is_detected() {
    let mut league = champions_league();
    league.fixtures[1].id = league.fixtures[0].id.clone();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::DuplicateFixtureId { .. })
    ));
}

/// Given valid editions in which, in turn, a date is unreadable, a fixture is already completed,
///       and a matchday number is outside the format's
/// When each is checked
/// Then each is named as a bad fixture.
#[test]
fn an_unreadable_date_a_played_fixture_and_a_stray_matchday_are_each_a_bad_fixture() {
    let corruptions: [fn(&mut League); 3] = [
        |l| l.fixtures[0].date = "soon".into(),
        |l| l.fixtures[0].status = FixtureStatus::Completed,
        |l| l.fixtures[0].matchday = 99,
    ];
    for corrupt in corruptions {
        let mut league = champions_league();
        corrupt(&mut league);
        assert!(matches!(
            verify_scheduled(&league),
            Err(EditionFault::BadFixture { .. })
        ));
    }
}

/// Given a valid edition whose competition lists a club that is not in its recorded pots
/// When it is checked
/// Then the field mismatch is named.
#[test]
fn a_field_that_differs_from_the_pots_is_detected() {
    let mut league = champions_league();
    league.participant_ids[0] = "someone-else".into();
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::Field { .. })
    ));
}

/// Given a valid edition whose recorded pot has lost a club
/// When it is checked
/// Then the malformed pots are named.
#[test]
fn a_pot_of_the_wrong_size_is_detected() {
    let mut league = champions_league();
    league.league_phase.as_mut().unwrap().pots[0].pop();
    assert_eq!(verify_scheduled(&league), Err(EditionFault::Pots));
}

/// Given a valid edition whose record has lost one club's association
/// When it is checked
/// Then the missing association is named, never guessed.
#[test]
fn a_club_without_an_association_is_detected() {
    let mut league = champions_league();
    let club = league.participant_ids[0].clone();
    league
        .league_phase
        .as_mut()
        .unwrap()
        .associations
        .remove(&club);
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::MissingAssociation { .. })
    ));
}

/// Given a valid edition whose record of the pots has two clubs in each other's pots
/// When it is checked
/// Then each club's opponents per pot no longer match what it was given.
#[test]
fn pots_that_do_not_match_the_fixtures_are_detected() {
    let mut league = champions_league();
    let state = league.league_phase.as_mut().unwrap();
    let (a, b) = (state.pots[0][0].clone(), state.pots[3][0].clone());
    state.pots[0][0] = b;
    state.pots[3][0] = a;
    assert!(matches!(
        verify_scheduled(&league),
        Err(EditionFault::WrongOpponentsInPot { .. })
    ));
}
