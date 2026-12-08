//! The proof that a freshly built edition is a playable competition, read from its fixtures alone.
//!
//! The draw verifies its own graph, but a graph is not a calendar: the matches still have to be
//! dealt onto matchdays and dates, and a mistake anywhere between the search and the fixture list
//! would put an invalid competition in a career. This check does not trust any of that. It reads the
//! edition the way a player's calendar does (the fixtures, the recorded pots and associations) and
//! re-derives every rule: the field, the number of matches, who plays whom, the association rules,
//! home and away, one match per club per matchday.
//!
//! An edition that fails is never kept: [`super::regenerate_for_season`] refuses it with its fault
//! recorded, so the career holds an honest "not drawn" rather than a calendar that breaks a rule.

use domain::league::{FixtureStatus, League};
use domain::league_phase::{HomeAwayRule, LeaguePhaseRules};
use std::collections::{BTreeMap, BTreeSet};

/// The first rule a scheduled edition breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditionFault {
    /// The edition has no league-phase state or rules to check against.
    NotALeaguePhase,
    /// The field is not `field_size` distinct clubs, or differs from the competition's participants.
    Field {
        found: usize,
        expected: usize,
    },
    /// A recorded pot is not the shape the rules ask for, or does not hold the field.
    Pots,
    /// A club has no association on record.
    MissingAssociation {
        club: String,
    },
    FixtureCount {
        found: usize,
        expected: usize,
    },
    DuplicateFixtureId {
        id: String,
    },
    UnknownClub {
        club: String,
    },
    SelfMatch {
        club: String,
    },
    /// Two clubs meet twice (home and away would be a second pairing, which the format never has).
    RepeatedPairing {
        home: String,
        away: String,
    },
    WrongMatchCount {
        club: String,
        found: usize,
    },
    WrongOpponentsInPot {
        club: String,
        pot: usize,
        found: usize,
    },
    SameAssociation {
        home: String,
        away: String,
    },
    TooManyFromAssociation {
        club: String,
        association: String,
        found: usize,
    },
    HomeAwayImbalance {
        club: String,
        group: usize,
        home: usize,
        away: usize,
    },
    /// A club plays twice on one matchday, or the matchdays are not `matches_per_club` many.
    MatchdayClash {
        club: String,
        matchday: u32,
    },
    /// A fixture is not scheduled, or its date is not a date.
    BadFixture {
        id: String,
    },
}

fn group_of(rule: HomeAwayRule, pot: usize) -> usize {
    match rule {
        HomeAwayRule::PerPot => pot,
        HomeAwayRule::PairedPots => pot / 2,
    }
}

/// `Ok` when the edition's fixtures satisfy every rule of `rules` for the recorded pots and
/// associations, `Err` naming the first rule they break.
pub fn verify_scheduled(league: &League) -> Result<(), EditionFault> {
    let rules = super::rules_of(league).ok_or(EditionFault::NotALeaguePhase)?;
    let state = league
        .league_phase
        .as_ref()
        .ok_or(EditionFault::NotALeaguePhase)?;
    let field = check_field(league, rules, &state.pots, &state.associations)?;
    check_fixture_list(league, rules, &field)?;
    check_clubs(league, rules, &field, &state.associations)
}

/// The recorded pot of every club of the field.
struct Field {
    pot_of: BTreeMap<String, usize>,
}

fn check_field(
    league: &League,
    rules: &LeaguePhaseRules,
    pots: &[Vec<String>],
    associations: &BTreeMap<String, String>,
) -> Result<Field, EditionFault> {
    let expected = rules.field_size();
    if pots.len() != usize::from(rules.pot_count)
        || pots.iter().any(|pot| pot.len() != rules.pot_size())
    {
        return Err(EditionFault::Pots);
    }
    let mut pot_of = BTreeMap::new();
    for (pot, clubs) in pots.iter().enumerate() {
        for club in clubs {
            if pot_of.insert(club.clone(), pot).is_some() {
                return Err(EditionFault::Field {
                    found: pot_of.len(),
                    expected,
                });
            }
            if associations.get(club).is_none_or(|a| a.is_empty()) {
                return Err(EditionFault::MissingAssociation { club: club.clone() });
            }
        }
    }
    let participants: BTreeSet<&String> = league.participant_ids.iter().collect();
    if pot_of.len() != expected
        || participants.len() != expected
        || !pot_of.keys().all(|club| participants.contains(club))
    {
        return Err(EditionFault::Field {
            found: participants.len(),
            expected,
        });
    }
    Ok(Field { pot_of })
}

fn check_fixture_list(
    league: &League,
    rules: &LeaguePhaseRules,
    field: &Field,
) -> Result<(), EditionFault> {
    let expected = rules.league_fixture_count();
    if league.fixtures.len() != expected {
        return Err(EditionFault::FixtureCount {
            found: league.fixtures.len(),
            expected,
        });
    }
    let mut ids = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    for fixture in &league.fixtures {
        if !ids.insert(fixture.id.as_str()) {
            return Err(EditionFault::DuplicateFixtureId {
                id: fixture.id.clone(),
            });
        }
        if fixture.status != FixtureStatus::Scheduled
            || chrono::NaiveDate::parse_from_str(&fixture.date, "%Y-%m-%d").is_err()
            || !(1..=rules.matches_per_club() as u32).contains(&fixture.matchday)
        {
            return Err(EditionFault::BadFixture {
                id: fixture.id.clone(),
            });
        }
        for club in [&fixture.home_team_id, &fixture.away_team_id] {
            if !field.pot_of.contains_key(club) {
                return Err(EditionFault::UnknownClub { club: club.clone() });
            }
        }
        if fixture.home_team_id == fixture.away_team_id {
            return Err(EditionFault::SelfMatch {
                club: fixture.home_team_id.clone(),
            });
        }
        let pair = if fixture.home_team_id < fixture.away_team_id {
            (&fixture.home_team_id, &fixture.away_team_id)
        } else {
            (&fixture.away_team_id, &fixture.home_team_id)
        };
        if !pairs.insert(pair) {
            return Err(EditionFault::RepeatedPairing {
                home: fixture.home_team_id.clone(),
                away: fixture.away_team_id.clone(),
            });
        }
    }
    Ok(())
}

fn check_clubs(
    league: &League,
    rules: &LeaguePhaseRules,
    field: &Field,
    associations: &BTreeMap<String, String>,
) -> Result<(), EditionFault> {
    let pots = usize::from(rules.pot_count);
    let groups = pots.div_ceil(match rules.home_away {
        HomeAwayRule::PerPot => 1,
        HomeAwayRule::PairedPots => 2,
    });
    // Per club: opponents by pot, by association, home and away by group, matches by matchday.
    let mut per_pot: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut per_association: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    let mut home_away: BTreeMap<&str, Vec<(usize, usize)>> = BTreeMap::new();
    let mut matchdays: BTreeSet<(&str, u32)> = BTreeSet::new();
    let mut total: BTreeMap<&str, usize> = BTreeMap::new();
    for fixture in &league.fixtures {
        for (club, other, is_home) in [
            (&fixture.home_team_id, &fixture.away_team_id, true),
            (&fixture.away_team_id, &fixture.home_team_id, false),
        ] {
            let their_pot = field.pot_of[other];
            let their_association = associations[other].as_str();
            if associations[club] == associations[other] && !rules.allow_same_association {
                return Err(EditionFault::SameAssociation {
                    home: fixture.home_team_id.clone(),
                    away: fixture.away_team_id.clone(),
                });
            }
            per_pot.entry(club).or_insert_with(|| vec![0; pots])[their_pot] += 1;
            *per_association
                .entry(club)
                .or_default()
                .entry(their_association)
                .or_default() += 1;
            let slot = &mut home_away
                .entry(club)
                .or_insert_with(|| vec![(0, 0); groups])[group_of(rules.home_away, their_pot)];
            if is_home {
                slot.0 += 1;
            } else {
                slot.1 += 1;
            }
            if !matchdays.insert((club.as_str(), fixture.matchday)) {
                return Err(EditionFault::MatchdayClash {
                    club: club.clone(),
                    matchday: fixture.matchday,
                });
            }
            *total.entry(club).or_default() += 1;
        }
    }
    let expected_matches = rules.matches_per_club();
    for club in field.pot_of.keys() {
        let found = total.get(club.as_str()).copied().unwrap_or(0);
        if found != expected_matches {
            return Err(EditionFault::WrongMatchCount {
                club: club.clone(),
                found,
            });
        }
        for (pot, count) in per_pot[club.as_str()].iter().enumerate() {
            if *count != usize::from(rules.opponents_per_pot) {
                return Err(EditionFault::WrongOpponentsInPot {
                    club: club.clone(),
                    pot,
                    found: *count,
                });
            }
        }
        for (association, count) in &per_association[club.as_str()] {
            if *count > usize::from(rules.max_opponents_per_association)
                && associations[club].as_str() != *association
            {
                return Err(EditionFault::TooManyFromAssociation {
                    club: club.clone(),
                    association: (*association).to_string(),
                    found: *count,
                });
            }
        }
        for (group, (home, away)) in home_away[club.as_str()].iter().enumerate() {
            if home != away {
                return Err(EditionFault::HomeAwayImbalance {
                    club: club.clone(),
                    group,
                    home: *home,
                    away: *away,
                });
            }
        }
    }
    Ok(())
}
