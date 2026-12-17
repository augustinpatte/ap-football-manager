//! Career continuity: which clubs a manager can take, and whether the season ends for a manager
//! whose club has no division of its own.
//!
//! The world here is the smallest one that has the shape of the defect found in the imported
//! FM24 world: two countries with a domestic ladder each, a club of a third country that exists
//! only in a continental cup, and a World Cup qualifying table whose fixtures never count for
//! standings and so never "start".

use chrono::{TimeZone, Utc};
use domain::league::{
    CompetitionScope, CompetitionType, Fixture, FixtureCompetition, FixtureStatus, League,
    StandingEntry,
};
use domain::manager::Manager;
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::club_playability::{ClubPlayability, NOT_PLAYABLE_ERROR_KEY, club_playability};
use ofm_core::end_of_season::{advance_to_next_season, is_season_complete, process_end_of_season};
use ofm_core::game::Game;
use ofm_core::job_offers::{
    JobApplicationResult, apply_for_job, get_available_jobs, hire_manager, switch_manager_team,
};

const LEAGUELESS: &str = "nl-ajax";

fn club(id: &str, nation: &str, reputation: u32) -> Team {
    let mut team = Team::new(
        id.to_string(),
        id.to_string(),
        id[..3].to_string(),
        nation.to_string(),
        "City".to_string(),
        "Ground".to_string(),
        30_000,
    );
    team.football_nation = nation.to_string();
    team.reputation = reputation;
    team
}

fn ladder(id: &str, country: &str, clubs: &[&str]) -> League {
    let total = clubs.len() as u32;
    let standings = clubs
        .iter()
        .enumerate()
        .map(|(rank, club)| {
            let won = total - rank as u32;
            StandingEntry {
                team_id: club.to_string(),
                played: total,
                won,
                drawn: 0,
                lost: total - won,
                goals_for: won * 2,
                goals_against: 1,
                points: won * 3,
            }
        })
        .collect();
    League {
        id: id.to_string(),
        name: id.to_string(),
        season: 2026,
        kind: CompetitionType::League,
        scope: CompetitionScope::Domestic,
        country_id: Some(country.to_string()),
        participant_ids: clubs.iter().map(|c| c.to_string()).collect(),
        standings,
        fixtures: vec![Fixture {
            id: format!("{id}-f1"),
            matchday: 1,
            date: "2027-05-01".to_string(),
            home_team_id: clubs[0].to_string(),
            away_team_id: clubs[1].to_string(),
            competition: FixtureCompetition::League,
            status: FixtureStatus::Completed,
            ..Default::default()
        }],
        ..Default::default()
    }
}

/// A multi-season international table: its fixtures are international ones, which never count
/// for league standings, so by the standings test it has not started and never ends.
fn world_cup_qualifying() -> League {
    League {
        id: "world-cup-qualifying-2030".to_string(),
        name: "World Cup qualifying".to_string(),
        season: 2030,
        kind: CompetitionType::InternationalNation,
        scope: CompetitionScope::International,
        participant_ids: vec!["nt-a".to_string(), "nt-b".to_string()],
        fixtures: vec![Fixture {
            id: "wcq-1".to_string(),
            matchday: 1,
            date: "2028-09-09".to_string(),
            home_team_id: "nt-a".to_string(),
            away_team_id: "nt-b".to_string(),
            competition: FixtureCompetition::InternationalNation,
            status: FixtureStatus::Scheduled,
            ..Default::default()
        }],
        ..Default::default()
    }
}

fn continental_cup() -> League {
    League {
        id: "eu-cup".to_string(),
        name: "Continental cup".to_string(),
        season: 2026,
        kind: CompetitionType::ContinentalClub,
        scope: CompetitionScope::Continental,
        participant_ids: vec![LEAGUELESS.to_string(), "en-a1".to_string()],
        rules: domain::league::CompetitionRules {
            format: domain::league::CompetitionFormat::LeaguePhaseAndKnockout,
            ..Default::default()
        },
        ..Default::default()
    }
}

/// England and Spain have ladders; the Dutch club is in no domestic league. The manager is
/// employed at `employer`, or unemployed when it is `None`.
fn world(employer: Option<&str>) -> Game {
    let mut teams = vec![
        club("en-a1", "ENG", 700),
        club("en-a2", "ENG", 650),
        club("en-a3", "ENG", 400),
        club("es-b1", "ES", 690),
        club("es-b2", "ES", 300),
        club(LEAGUELESS, "NL", 640),
    ];
    let mut manager = Manager::new(
        "mgr-user".to_string(),
        "Test".to_string(),
        "Manager".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    manager.reputation = 500;
    if let Some(id) = employer {
        manager.hire(id.to_string());
        if let Some(team) = teams.iter_mut().find(|team| team.id == id) {
            team.manager_id = Some(manager.id.clone());
        }
    }
    let clock = GameClock::new(Utc.with_ymd_and_hms(2027, 6, 1, 12, 0, 0).unwrap());
    let mut game = Game::new(clock, manager, teams, vec![], vec![], vec![]);
    game.competitions = vec![
        ladder("en-d1", "ENG", &["en-a1", "en-a2", "en-a3"]),
        ladder("es-d1", "ES", &["es-b1", "es-b2"]),
        continental_cup(),
        world_cup_qualifying(),
    ];
    game.competitions[3].fixtures[0].status = FixtureStatus::Completed;
    game.sync_legacy_league();
    game
}

/// Given a world with two ladders and a club listed only in a continental cup,
/// When playability is asked of each,
/// Then ladder clubs are playable, naming their league, and the cup-only club is not.
#[test]
fn only_a_club_in_a_domestic_league_table_is_playable() {
    let game = world(Some("en-a1"));
    assert_eq!(
        club_playability(&game, "en-a3"),
        ClubPlayability::Playable {
            league_id: "en-d1".to_string()
        }
    );
    assert_eq!(
        club_playability(&game, "es-b2"),
        ClubPlayability::Playable {
            league_id: "es-d1".to_string()
        }
    );
    assert_eq!(
        club_playability(&game, LEAGUELESS),
        ClubPlayability::NoDomesticLeague
    );
}

/// Given a manager at the club with no league and every domestic ladder played out, with a
///       World Cup qualifying table in the world that never starts,
/// When the season is asked to be complete,
/// Then it is: the international table is no season of its own.
#[test]
fn an_international_table_that_never_starts_does_not_hold_a_leagueless_season_back() {
    let game = world(Some(LEAGUELESS));
    assert!(is_season_complete(&game));
}

/// Given the same world, and the manager unemployed,
/// When the season is asked to be complete,
/// Then it is, on the same terms.
#[test]
fn an_unemployed_managers_season_ends_with_the_ladders() {
    let game = world(None);
    assert!(is_season_complete(&game));
}

/// Given a third country whose division was never given fixtures (a ladder the generator left
///       empty), beside two ladders that have played out,
/// When a leagueless manager's season is asked to be complete,
/// Then it is: a table with nothing to play cannot hold the world back, as it cannot hold back
///      an employed manager's season.
#[test]
fn a_ladder_that_was_never_given_fixtures_does_not_hold_a_leagueless_season_back() {
    for employer in [Some(LEAGUELESS), None] {
        let mut game = world(employer);
        let mut unplayed = ladder("fr-d1", "FR", &["fr-a1", "fr-a2"]);
        unplayed.fixtures.clear();
        for entry in &mut unplayed.standings {
            *entry = StandingEntry {
                team_id: entry.team_id.clone(),
                played: 0,
                won: 0,
                drawn: 0,
                lost: 0,
                goals_for: 0,
                goals_against: 0,
                points: 0,
            };
        }
        game.competitions.push(unplayed);
        assert!(
            is_season_complete(&game),
            "an empty ladder held the season back (employer {employer:?})"
        );
    }
}

/// Given a ladder that has fixtures to play and has not yet played a match (a pre-season table),
/// When a leagueless manager's season is asked to be complete,
/// Then it is not: it has a season ahead of it, and only a table with nothing to play is skipped.
#[test]
fn a_ladder_with_a_season_ahead_and_no_match_played_holds_a_leagueless_season_back() {
    let mut game = world(Some(LEAGUELESS));
    let mut upcoming = ladder("fr-d1", "FR", &["fr-a1", "fr-a2"]);
    for entry in &mut upcoming.standings {
        entry.played = 0;
        entry.won = 0;
        entry.lost = 0;
        entry.points = 0;
        entry.goals_for = 0;
        entry.goals_against = 0;
    }
    upcoming.fixtures = vec![Fixture {
        id: "fr-d1-f1".to_string(),
        matchday: 1,
        date: "2027-08-10".to_string(),
        home_team_id: "fr-a1".to_string(),
        away_team_id: "fr-a2".to_string(),
        competition: FixtureCompetition::League,
        status: FixtureStatus::Scheduled,
        ..Default::default()
    }];
    game.competitions.push(upcoming);
    assert!(!is_season_complete(&game));
}

/// Given a domestic ladder still playing,
/// When a leagueless manager's season is asked to be complete,
/// Then it is not: the rollover is not unconditional.
#[test]
fn a_ladder_still_playing_holds_a_leagueless_season_back() {
    let mut game = world(Some(LEAGUELESS));
    game.competitions[1].fixtures.push(Fixture {
        id: "es-d1-f2".to_string(),
        matchday: 2,
        date: "2027-06-10".to_string(),
        home_team_id: "es-b1".to_string(),
        away_team_id: "es-b2".to_string(),
        competition: FixtureCompetition::League,
        status: FixtureStatus::Scheduled,
        ..Default::default()
    });
    assert!(!is_season_complete(&game));
    assert_eq!(
        advance_to_next_season(&mut game).unwrap_err(),
        "be.error.seasonNotComplete"
    );
}

/// Given a manager at the club with no league,
/// When the season is rolled over,
/// Then the summary carries no table, position, champion or award (none is the manager's), the
///      world's ladders were still settled, and each club was paid for the season once.
#[test]
fn a_leagueless_rollover_attributes_no_other_leagues_table_to_the_manager() {
    let mut game = world(Some(LEAGUELESS));
    let summary = process_end_of_season(&mut game);

    assert!(summary.without_user_division);
    assert_eq!(summary.user_position, 0);
    assert!(summary.league_name.is_empty());
    assert!(summary.champion_name.is_empty());
    assert!(summary.golden_boot_player.is_empty());
    assert!(summary.user_next_league_id.is_empty());
    assert_eq!(
        summary.season, 2026,
        "the rollover is on the ladder's season"
    );

    let prizes = |id: &str| -> usize {
        game.teams
            .iter()
            .find(|team| team.id == id)
            .map(|team| {
                team.financial_ledger
                    .iter()
                    .filter(|t| {
                        matches!(t.kind, domain::team::FinancialTransactionKind::PrizeMoney)
                    })
                    .count()
            })
            .unwrap_or(0)
    };
    assert_eq!(prizes("en-a1"), 1, "the English champion is paid once");
    assert_eq!(prizes("es-b1"), 1, "the Spanish champion is paid once");
    assert_eq!(prizes(LEAGUELESS), 0, "a club in no table is paid no prize");
    assert!(
        game.messages
            .iter()
            .all(|m| !m.id.starts_with("season_end_") && !m.id.starts_with("season_payout_")),
        "no verdict and no prize note for a season the manager did not play"
    );
    assert_eq!(
        game.competitions.iter().filter(|c| c.id == "en-d1").count(),
        1
    );
    assert_eq!(
        game.competitions
            .iter()
            .find(|c| c.id == "en-d1")
            .map(|c| c.season),
        Some(2027),
        "the ladder moved on to the next season"
    );
    assert_eq!(
        game.manager.team_id.as_deref(),
        Some(LEAGUELESS),
        "the manager is not relocated"
    );
}

/// Given a manager in a league,
/// When the season is rolled over,
/// Then the summary is the manager's own, as before.
#[test]
fn a_rollover_with_a_division_still_reports_the_managers_table() {
    let mut game = world(Some("en-a2"));
    let summary = process_end_of_season(&mut game);
    assert!(!summary.without_user_division);
    assert_eq!(summary.user_position, 2);
    assert_eq!(summary.league_name, "en-d1");
    assert_eq!(summary.champion_id, "en-a1");
}

/// Given a world with a club that has no league,
/// When jobs are listed for an unemployed manager,
/// Then that club is never offered, however close its reputation.
#[test]
fn a_club_with_no_league_is_never_advertised_as_a_job() {
    let game = world(None);
    let jobs = get_available_jobs(&game);
    assert!(!jobs.is_empty());
    assert!(jobs.iter().all(|job| job.team_id != LEAGUELESS), "{jobs:?}");
}

/// Given an unemployed manager,
/// When they apply to the club with no league,
/// Then the application is refused as not playable and nothing changes.
#[test]
fn an_application_to_a_leagueless_club_is_refused_without_a_write() {
    let mut game = world(None);
    let messages = game.messages.len();
    assert_eq!(
        apply_for_job(&mut game, LEAGUELESS),
        JobApplicationResult::NotPlayable
    );
    assert!(game.manager.team_id.is_none());
    assert!(
        game.teams
            .iter()
            .find(|t| t.id == LEAGUELESS)
            .unwrap()
            .manager_id
            .is_none()
    );
    assert_eq!(game.messages.len(), messages);
}

/// Given an employed manager,
/// When a direct appointment or a switch names the club with no league,
/// Then both fail with the translation key and the manager keeps their club and its record.
#[test]
fn a_direct_appointment_to_a_leagueless_club_fails_and_keeps_the_manager_where_they_are() {
    let mut game = world(Some("en-a3"));
    let history = game.manager.career_history.clone();

    let error = switch_manager_team(&mut game, LEAGUELESS, "2027-06-01").unwrap_err();
    assert_eq!(error, NOT_PLAYABLE_ERROR_KEY);
    assert_eq!(game.manager.team_id.as_deref(), Some("en-a3"));
    assert_eq!(
        game.teams
            .iter()
            .find(|t| t.id == "en-a3")
            .unwrap()
            .manager_id
            .as_deref(),
        Some("mgr-user")
    );
    assert_eq!(game.manager.career_history.len(), history.len());

    let mut unemployed = world(None);
    assert_eq!(
        hire_manager(&mut unemployed, LEAGUELESS, "2027-06-01").unwrap_err(),
        NOT_PLAYABLE_ERROR_KEY
    );
    assert!(unemployed.manager.team_id.is_none());
}

/// Given an unemployed manager,
/// When they are hired at a club that has a league,
/// Then the hire succeeds and the club's division enters the simulation scope.
#[test]
fn a_club_with_a_league_can_be_taken_and_its_division_joins_the_scope() {
    let mut game = world(None);
    game.active_competition_ids = vec!["en-d1".to_string()];
    hire_manager(&mut game, "es-b2", "2027-06-01").expect("a playable club");
    assert_eq!(game.manager.team_id.as_deref(), Some("es-b2"));
    assert!(game.active_competition_ids.contains(&"es-d1".to_string()));
}

/// Given a manager stranded at the club with no league (an old save),
/// When they look for work,
/// Then a playable club of lower reputation is offered and can be taken: leaving a job that
///      cannot be played is not a step down.
#[test]
fn a_stranded_manager_can_leave_for_any_playable_club() {
    let mut game = world(Some(LEAGUELESS));
    let jobs = get_available_jobs(&game);
    assert!(
        jobs.iter()
            .any(|job| job.team_id == "en-a3" && job.reputation < 640),
        "a weaker playable club is a way out: {jobs:?}"
    );

    game.manager.reputation = 300;
    let mut taken = false;
    for day in 1..=20u32 {
        game.clock = GameClock::new(Utc.with_ymd_and_hms(2027, 6, day, 12, 0, 0).unwrap());
        if apply_for_job(&mut game, "es-b2") == JobApplicationResult::Hired {
            taken = true;
            break;
        }
    }
    assert!(
        taken,
        "the application is not blocked as 'not a better club'"
    );
    assert_eq!(game.manager.team_id.as_deref(), Some("es-b2"));
    assert!(
        game.teams
            .iter()
            .find(|t| t.id == LEAGUELESS)
            .unwrap()
            .manager_id
            .is_none(),
        "the club left behind is vacant"
    );
    assert!(
        game.manager
            .career_history
            .iter()
            .any(|entry| entry.team_id == LEAGUELESS && entry.end_date.is_some()),
        "the stay is closed in the record, not erased"
    );
}

/// Given a manager employed at a playable club,
/// When they ask for jobs,
/// Then the step-up rule still applies: a weaker playable club is not offered.
#[test]
fn an_employed_manager_at_a_playable_club_still_only_sees_step_ups() {
    let game = world(Some("en-a2"));
    let jobs = get_available_jobs(&game);
    assert!(jobs.iter().all(|job| job.reputation > 650), "{jobs:?}");
}
