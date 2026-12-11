//! Scenario tests for the career memory. Every test drives the real finalisation
//! (`turn::post_match::apply_match_report`) or the real end of day (`observe_day`), never the
//! observers' internals, so what is proved is what the game does.

use std::collections::HashMap;

use chrono::{TimeZone, Utc};
use domain::career_memory::{MilestoneKind, SubjectKind};
use domain::edition_archive::CompletedEdition;
use domain::league::{Fixture, FixtureCompetition, FixtureStatus, League};
use domain::manager::Manager;
use domain::player::{CareerEntry, Injury, SquadRole};
use domain::team::Team;
use engine::{MatchReport, PlayerMatchStats, TeamStats};

use super::{observe_day, query_player_timeline};
use crate::clock::GameClock;
use crate::game::Game;
use crate::turn::apply_match_report;

pub(crate) const TODAY: &str = "2026-08-15";

pub(crate) fn team(id: &str) -> Team {
    let mut team = Team::new(
        id.into(),
        format!("{id} FC"),
        id.into(),
        "ENG".into(),
        "Town".into(),
        "Ground".into(),
        20_000,
    );
    team.finance = 10_000_000;
    team
}

pub(crate) fn fixture(id: &str, date: &str, competition: FixtureCompetition) -> Fixture {
    Fixture {
        id: id.into(),
        competition_id: "league".into(),
        matchday: 1,
        date: date.into(),
        home_team_id: "mine".into(),
        away_team_id: "rival".into(),
        competition,
        status: FixtureStatus::Scheduled,
        ..Default::default()
    }
}

/// "mine" (the manager's club: m0..m13 seniors, "kid" in the academy) against "rival".
pub(crate) fn career() -> Game {
    let clock = GameClock::new(Utc.with_ymd_and_hms(2026, 8, 15, 12, 0, 0).unwrap());
    let mut manager = Manager::new(
        "boss".into(),
        "The".into(),
        "Boss".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("mine".into());
    let mut players = Vec::new();
    for (club, prefix) in [("mine", "m"), ("rival", "r")] {
        for n in 0..14 {
            players.push(crate::world::test_fixtures::player_at(
                &format!("{prefix}{n}"),
                club,
                "2029-06-30",
            ));
        }
    }
    let mut kid = crate::world::test_fixtures::player_at("kid", "mine", "2029-06-30");
    kid.squad_role = SquadRole::Youth;
    players.push(kid);
    let mut game = Game::new(
        clock,
        manager,
        vec![team("mine"), team("rival")],
        players,
        vec![],
        vec![],
    );
    game.seed = 7;
    game.league = Some(League {
        id: "league".into(),
        name: "League".into(),
        season: 2026,
        fixtures: vec![fixture("fx1", TODAY, FixtureCompetition::League)],
        ..Default::default()
    });
    game
}

pub(crate) fn stats(minutes: u8, goals: u8, rating: f32) -> PlayerMatchStats {
    PlayerMatchStats {
        minutes_played: minutes,
        goals,
        rating,
        ..Default::default()
    }
}

pub(crate) fn report(home: u8, away: u8, lines: &[(&str, PlayerMatchStats)]) -> MatchReport {
    MatchReport {
        home_goals: home,
        away_goals: away,
        home_stats: TeamStats::default(),
        away_stats: TeamStats::default(),
        events: vec![],
        goals: vec![],
        player_stats: lines
            .iter()
            .map(|(id, s)| ((*id).to_string(), s.clone()))
            .collect::<HashMap<_, _>>(),
        home_possession: 50.0,
        total_minutes: 90,
        home_penalties: None,
        away_penalties: None,
        extra_time_played: false,
    }
}

/// The memory's first look, taken on an ordinary day with the squad as it is.
fn begin_tracking(game: &mut Game) {
    observe_day(game, TODAY);
}

/// Plays the next scheduled fixture of the league with `lines`, as the real finalisation does.
pub(crate) fn play(game: &mut Game, fixture_id: &str, report: &MatchReport) {
    let index = game
        .league
        .as_ref()
        .unwrap()
        .fixtures
        .iter()
        .position(|f| f.id == fixture_id)
        .expect("a fixture");
    apply_match_report(game, index, "mine", "rival", report);
}

pub(crate) fn add_fixture(game: &mut Game, id: &str, date: &str, competition: FixtureCompetition) {
    game.league
        .as_mut()
        .unwrap()
        .fixtures
        .push(fixture(id, date, competition));
}

fn kinds(game: &Game, player: &str) -> Vec<MilestoneKind> {
    game.career_memory
        .about(SubjectKind::Player, player)
        .into_iter()
        .map(|m| m.kind)
        .collect()
}

fn count(game: &Game, player: &str, kind: MilestoneKind) -> usize {
    kinds(game, player)
        .into_iter()
        .filter(|k| *k == kind)
        .count()
}

/// Given a followed player with no recorded appearances for the club, and an unused substitute
/// When the club plays a competitive match in which he scores
/// Then his debut and first goal are remembered, dated by the fixture, and the substitute who did
/// not play has neither.
#[test]
fn a_debut_and_a_first_goal_are_remembered_and_an_unused_substitute_has_neither() {
    let mut game = career();
    begin_tracking(&mut game);
    play(
        &mut game,
        "fx1",
        &report(1, 0, &[("m3", stats(90, 1, 7.4)), ("m4", stats(0, 0, 6.0))]),
    );
    assert_eq!(
        kinds(&game, "m3"),
        vec![MilestoneKind::FirstAppearance, MilestoneKind::FirstGoal]
    );
    let first_goal = game
        .career_memory
        .find("player:m3:firstGoal:mine")
        .expect("first goal");
    assert_eq!(
        (first_goal.date.as_str(), first_goal.fixture_id.as_str()),
        (TODAY, "fx1")
    );
    assert!(
        kinds(&game, "m4").is_empty(),
        "an unused substitute has no debut"
    );
}

/// Given a career whose memory has not looked yet, because the first thing to happen is a match
/// When a followed player with nothing recorded for the club makes his debut in it and scores
/// Then the debut and the first goal are still remembered, and he is on one appearance and one
/// goal (the first look must not count the match that triggered it twice).
#[test]
fn a_match_that_starts_the_memory_is_counted_once() {
    let mut game = career();
    assert!(!game.career_memory.is_tracking());
    play(
        &mut game,
        "fx1",
        &report(1, 0, &[("m3", stats(90, 1, 7.4))]),
    );
    assert_eq!(
        kinds(&game, "m3"),
        vec![MilestoneKind::FirstAppearance, MilestoneKind::FirstGoal]
    );
    let tally = game
        .career_memory
        .tallies
        .get(&super::tally_key("m3", "mine"))
        .expect("a tally");
    assert_eq!((tally.appearances, tally.goals), (1, 1));
}

/// Given a manager who takes charge of another club that already has players in its academy
/// When the next day ends
/// Then the academy's existing players are followed quietly (no "arrived at the academy" for
/// anyone who was already there), and a youngster who joins the academy afterwards is still
/// remembered as an arrival.
#[test]
fn a_new_club_s_existing_academy_is_not_announced_as_arriving() {
    let mut game = career();
    let mut resident = crate::world::test_fixtures::player_at("rkid", "rival", "2029-06-30");
    resident.squad_role = SquadRole::Youth;
    game.players.push(resident);
    begin_tracking(&mut game);
    game.manager.hire("rival".into());
    observe_day(&mut game, "2026-08-16");
    assert_eq!(count(&game, "rkid", MilestoneKind::AcademyArrival), 0);
    let mut newcomer = crate::world::test_fixtures::player_at("rnew", "rival", "2029-06-30");
    newcomer.squad_role = SquadRole::Youth;
    game.players.push(newcomer);
    observe_day(&mut game, "2026-08-17");
    assert_eq!(count(&game, "rnew", MilestoneKind::AcademyArrival), 1);
}

/// Given a friendly
/// When a followed player scores in it
/// Then no competitive debut or goal is recorded; his first competitive match is still his debut.
#[test]
fn a_friendly_is_not_a_competitive_debut() {
    let mut game = career();
    add_fixture(&mut game, "fr", "2026-08-10", FixtureCompetition::Friendly);
    game.clock.current_date = Utc.with_ymd_and_hms(2026, 8, 10, 12, 0, 0).unwrap();
    observe_day(&mut game, "2026-08-10");
    play(&mut game, "fr", &report(2, 0, &[("m3", stats(90, 2, 8.0))]));
    assert!(kinds(&game, "m3").is_empty());
    game.clock.current_date = Utc.with_ymd_and_hms(2026, 8, 15, 12, 0, 0).unwrap();
    play(
        &mut game,
        "fx1",
        &report(0, 0, &[("m3", stats(90, 0, 6.5))]),
    );
    assert_eq!(kinds(&game, "m3"), vec![MilestoneKind::FirstAppearance]);
}

/// Given a veteran with earlier recorded seasons at the club and a generated season
/// When he plays his first match after the memory began
/// Then it is not called his debut (a recorded past exists); and a player whose only past is
/// generated, which is not a record, does have one.
#[test]
fn a_recorded_past_prevents_a_debut_and_a_generated_one_does_not() {
    let mut game = career();
    let season = |team: &str, apps: u32, synthetic: bool| CareerEntry {
        season: 2024,
        team_id: team.into(),
        team_name: team.into(),
        appearances: apps,
        goals: 0,
        assists: 0,
        synthetic,
    };
    for p in &mut game.players {
        if p.id == "m1" {
            p.career.push(season("mine", 30, false));
        }
        if p.id == "m2" {
            p.career.push(season("mine", 30, true));
        }
    }
    // Both arrive after the memory began, so the baseline does not look at them.
    observe_day(&mut game, "2026-08-01");
    game.career_memory.tracked_players.remove("m1");
    game.career_memory.tracked_players.remove("m2");
    game.career_memory.tallies.remove("m1|mine");
    game.career_memory.tallies.remove("m2|mine");
    observe_day(&mut game, TODAY);
    play(
        &mut game,
        "fx1",
        &report(
            0,
            0,
            &[("m1", stats(90, 0, 6.5)), ("m2", stats(90, 0, 6.5))],
        ),
    );
    assert!(
        kinds(&game, "m1").is_empty(),
        "he had a recorded past at the club"
    );
    assert_eq!(kinds(&game, "m2"), vec![MilestoneKind::FirstAppearance]);
}

/// Given a player two goals short of a landmark observed from his recorded totals
/// When he scores a hat-trick
/// Then the landmark is crossed once, at that match, with the hat-trick.
#[test]
fn a_landmark_is_remembered_at_the_match_that_crossed_it_and_not_again() {
    let mut game = career();
    for p in &mut game.players {
        if p.id == "m5" {
            p.career.push(CareerEntry {
                season: 2025,
                team_id: "mine".into(),
                team_name: "mine".into(),
                appearances: 40,
                goals: 8,
                assists: 0,
                synthetic: false,
            });
        }
    }
    begin_tracking(&mut game);
    play(
        &mut game,
        "fx1",
        &report(3, 0, &[("m5", stats(90, 3, 9.2))]),
    );
    let k = kinds(&game, "m5");
    assert!(k.contains(&MilestoneKind::HatTrick) && k.contains(&MilestoneKind::ExceptionalRating));
    assert_eq!(
        count(&game, "m5", MilestoneKind::GoalLandmark),
        1,
        "the tenth goal"
    );
    assert!(!k.contains(&MilestoneKind::FirstAppearance));
    add_fixture(&mut game, "fx2", "2026-08-22", FixtureCompetition::League);
    game.clock.current_date = Utc.with_ymd_and_hms(2026, 8, 22, 12, 0, 0).unwrap();
    play(
        &mut game,
        "fx2",
        &report(1, 0, &[("m5", stats(90, 1, 7.0))]),
    );
    assert_eq!(count(&game, "m5", MilestoneKind::GoalLandmark), 1);
    assert_eq!(count(&game, "m5", MilestoneKind::HatTrick), 1);
}

/// Given a fixture that is finalised twice (a retry, a stale command)
/// Then the second is refused before it reaches the memory: one debut, one tenure match.
#[test]
fn a_fixture_finalised_twice_is_remembered_once() {
    let mut game = career();
    begin_tracking(&mut game);
    let r = report(1, 0, &[("m3", stats(90, 1, 7.4))]);
    play(&mut game, "fx1", &r);
    play(&mut game, "fx1", &r);
    assert_eq!(count(&game, "m3", MilestoneKind::FirstAppearance), 1);
    assert_eq!(game.career_memory.tenures["mine"].matches, 1);
}

/// Given a player on loan from the manager's club
/// When he plays for the borrower
/// Then the milestone is the borrower's, not the owner's.
#[test]
fn a_loan_spell_belongs_to_the_playing_club() {
    let mut game = career();
    for p in &mut game.players {
        if p.id == "m6" {
            p.team_id = Some("rival".into());
            p.active_loan = Some(domain::player::ActiveLoan {
                parent_team_id: "mine".into(),
                loan_team_id: "rival".into(),
                loan_team_name: None,
                start_date: "2026-07-01".into(),
                end_date: "2027-06-30".into(),
                wage_contribution_pct: 50,
                buy_option_fee: None,
                loan_start_minutes: 0,
                loan_start_appearances: 0,
                development_reported_minutes: 0,
                development_reported_appearances: 0,
                terms_source: domain::player::LoanTermsSource::Agreed,
                return_place_held: true,
            });
        }
    }
    begin_tracking(&mut game);
    play(
        &mut game,
        "fx1",
        &report(0, 1, &[("m6", stats(90, 1, 7.5))]),
    );
    let debut = game
        .career_memory
        .about(SubjectKind::Player, "m6")
        .into_iter()
        .find(|m| m.kind == MilestoneKind::FirstAppearance)
        .expect("a debut for the borrower");
    assert_eq!(debut.club_id, "rival");
}

/// Given a major injury seen on a day, and a bench appearance of the injured player with no minutes
/// When he plays his first minutes
/// Then the injury is one milestone however many days it runs, and the return is dated by that
/// match, not by the injury's length.
#[test]
fn a_major_injury_is_remembered_once_and_the_return_is_the_first_match_played() {
    let mut game = career();
    begin_tracking(&mut game);
    game.players
        .iter_mut()
        .find(|p| p.id == "m7")
        .unwrap()
        .injury = Some(Injury {
        name: "Knee".into(),
        days_remaining: 60,
    });
    observe_day(&mut game, "2026-08-16");
    observe_day(&mut game, "2026-08-17");
    game.players
        .iter_mut()
        .find(|p| p.id == "m7")
        .unwrap()
        .injury = Some(Injury {
        name: "Knee".into(),
        days_remaining: 58,
    });
    observe_day(&mut game, "2026-08-18");
    assert_eq!(count(&game, "m7", MilestoneKind::MajorInjury), 1);
    // Fit again, named on the bench, and then plays.
    game.players
        .iter_mut()
        .find(|p| p.id == "m7")
        .unwrap()
        .injury = None;
    play(&mut game, "fx1", &report(0, 0, &[("m7", stats(0, 0, 6.0))]));
    assert_eq!(count(&game, "m7", MilestoneKind::ReturnFromInjury), 0);
    add_fixture(&mut game, "fx2", "2026-10-20", FixtureCompetition::League);
    game.clock.current_date = Utc.with_ymd_and_hms(2026, 10, 20, 12, 0, 0).unwrap();
    play(
        &mut game,
        "fx2",
        &report(0, 0, &[("m7", stats(30, 0, 6.5))]),
    );
    let back = game
        .career_memory
        .about(SubjectKind::Player, "m7")
        .into_iter()
        .find(|m| m.kind == MilestoneKind::ReturnFromInjury)
        .expect("a return");
    assert_eq!(
        (back.date.as_str(), back.fixture_id.as_str()),
        ("2026-10-20", "fx2")
    );
    assert_eq!(count(&game, "m7", MilestoneKind::MajorInjury), 1);
}

/// Given a player already injured when the memory began, and a minor injury
/// Then neither is claimed as an observed major injury.
#[test]
fn an_injury_already_under_way_and_a_minor_one_are_not_milestones() {
    let mut game = career();
    game.players
        .iter_mut()
        .find(|p| p.id == "m8")
        .unwrap()
        .injury = Some(Injury {
        name: "Hamstring".into(),
        days_remaining: 90,
    });
    begin_tracking(&mut game);
    game.players
        .iter_mut()
        .find(|p| p.id == "m9")
        .unwrap()
        .injury = Some(Injury {
        name: "Knock".into(),
        days_remaining: 5,
    });
    observe_day(&mut game, "2026-08-16");
    assert_eq!(count(&game, "m8", MilestoneKind::MajorInjury), 0);
    assert_eq!(count(&game, "m9", MilestoneKind::MajorInjury), 0);
    game.players
        .iter_mut()
        .find(|p| p.id == "m8")
        .unwrap()
        .injury = None;
    play(
        &mut game,
        "fx1",
        &report(0, 0, &[("m8", stats(90, 0, 6.5))]),
    );
    assert_eq!(count(&game, "m8", MilestoneKind::ReturnFromInjury), 0);
}

/// Given a youth player in the academy when the memory began, a newcomer to it afterwards, and a
/// promotion to the senior squad
/// Then the newcomer's arrival and the promotion are remembered, and the player already there is
/// not announced as arriving.
#[test]
fn an_academy_arrival_and_a_promotion_are_seen_and_the_baseline_is_not_an_arrival() {
    let mut game = career();
    begin_tracking(&mut game);
    assert_eq!(count(&game, "kid", MilestoneKind::AcademyArrival), 0);
    let mut newcomer = crate::world::test_fixtures::player_at("new-kid", "mine", "2029-06-30");
    newcomer.squad_role = SquadRole::Youth;
    game.players.push(newcomer);
    observe_day(&mut game, "2026-08-16");
    assert_eq!(count(&game, "new-kid", MilestoneKind::AcademyArrival), 1);
    game.players
        .iter_mut()
        .find(|p| p.id == "kid")
        .unwrap()
        .squad_role = SquadRole::Senior;
    observe_day(&mut game, "2026-08-17");
    observe_day(&mut game, "2026-08-18");
    assert_eq!(count(&game, "kid", MilestoneKind::FirstTeamPromotion), 1);
    assert_eq!(count(&game, "kid", MilestoneKind::AcademyArrival), 0);
}

fn archive_edition(game: &mut Game, competition: &str, season: u32, champion: &str, on: &str) {
    game.edition_archive.push(CompletedEdition {
        competition_id: competition.into(),
        season,
        completed_on: on.into(),
        champion_id: champion.into(),
        participant_ids: vec!["mine".into(), "rival".into()],
        standings: vec![],
        groups: vec![],
        knockout_rounds: vec![],
        fixtures: vec![],
        movements: None,
        league_phase: None,
    });
}

/// Given an edition won by the manager's club after the memory began
/// Then the club's title is remembered, a player who played for the winner has the trophy, one who
/// was only a named substitute has not, and a player sold afterwards who played before leaving has.
#[test]
fn a_title_gives_a_trophy_to_those_who_played_for_the_winner() {
    let mut game = career();
    begin_tracking(&mut game);
    play(
        &mut game,
        "fx1",
        &report(
            1,
            0,
            &[
                ("m1", stats(90, 0, 6.5)),
                ("m2", stats(0, 0, 6.0)),
                ("m3", stats(70, 1, 7.0)),
            ],
        ),
    );
    // m3 is sold to the rival after playing for the champion.
    game.players
        .iter_mut()
        .find(|p| p.id == "m3")
        .unwrap()
        .team_id = Some("rival".into());
    archive_edition(&mut game, "league", 2026, "mine", "2027-05-20");
    observe_day(&mut game, "2027-05-21");
    assert!(
        game.career_memory
            .find("club:mine:title:league:2026")
            .is_some()
    );
    assert_eq!(count(&game, "m1", MilestoneKind::TrophyWon), 1);
    assert_eq!(count(&game, "m3", MilestoneKind::TrophyWon), 1);
    assert_eq!(count(&game, "m2", MilestoneKind::TrophyWon), 0);
    observe_day(&mut game, "2027-05-22");
    assert_eq!(count(&game, "m1", MilestoneKind::TrophyWon), 1);
}

/// Given an edition completed before the memory began, and a rival's title
/// Then neither is remembered as the manager's club's, and a competition with no archived edition
/// has no trophy.
#[test]
fn history_before_tracking_and_a_rivals_title_are_not_the_clubs() {
    let mut game = career();
    archive_edition(&mut game, "league", 2025, "mine", "2026-05-20");
    begin_tracking(&mut game);
    archive_edition(&mut game, "league", 2026, "rival", "2027-05-20");
    observe_day(&mut game, "2027-05-21");
    assert!(
        game.career_memory
            .milestones
            .iter()
            .all(|m| !matches!(m.kind, MilestoneKind::ClubTitle | MilestoneKind::TrophyWon))
    );
}

/// Given the manager's first competitive matches, the first a draw
/// Then his first match and first win are remembered once, and a club change is recorded when he
/// takes charge of another.
#[test]
fn the_managers_first_match_first_win_and_club_change_are_remembered() {
    let mut game = career();
    begin_tracking(&mut game);
    play(&mut game, "fx1", &report(1, 1, &[]));
    assert!(
        game.career_memory
            .find("manager:boss:firstMatch:mine")
            .is_some()
    );
    assert!(
        game.career_memory
            .find("manager:boss:firstWin:mine")
            .is_none()
    );
    add_fixture(&mut game, "fx2", "2026-08-22", FixtureCompetition::League);
    game.clock.current_date = Utc.with_ymd_and_hms(2026, 8, 22, 12, 0, 0).unwrap();
    play(&mut game, "fx2", &report(2, 1, &[]));
    assert!(
        game.career_memory
            .find("manager:boss:firstWin:mine")
            .is_some()
    );
    assert_eq!(game.career_memory.tenures["mine"].matches, 2);
    game.manager.hire("rival".into());
    observe_day(&mut game, "2026-09-01");
    observe_day(&mut game, "2026-09-02");
    observe_day(&mut game, "2026-09-03");
    assert!(
        game.career_memory
            .find("manager:boss:joined:rival:2026-09-01")
            .is_some()
    );
    let changes = game
        .career_memory
        .milestones
        .iter()
        .filter(|m| m.kind == MilestoneKind::ClubChange)
        .count();
    assert_eq!(changes, 1, "a club change is one milestone, not one a day");
}

/// Given a followed player who retires
/// Then his retirement is remembered, and his timeline (retired) still holds his milestones.
#[test]
fn a_retired_player_keeps_his_timeline() {
    let mut game = career();
    begin_tracking(&mut game);
    play(
        &mut game,
        "fx1",
        &report(1, 0, &[("m3", stats(90, 1, 7.4))]),
    );
    game.players
        .iter_mut()
        .find(|p| p.id == "m3")
        .unwrap()
        .retired = true;
    crate::retirees::archive_retired_players(&mut game, "2027-06-30", 2026);
    let timeline = query_player_timeline(&game, "m3").expect("a retired player has a timeline");
    assert!(timeline.retired && timeline.followed);
    let kinds: Vec<&str> = timeline.entries.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["firstAppearance", "firstGoal", "retirement"]);
}

/// Given a followed player who left the club, came back and then retired
/// Then his archived timeline still lists the moves from the movement ledger the archive kept, the
///   return is named as one, and the answer says the ledger was known.
#[test]
fn a_retired_players_recorded_moves_stay_on_his_timeline() {
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let mut game = career();
    begin_tracking(&mut game);
    let player = game.players.iter_mut().find(|p| p.id == "m3").unwrap();
    for (date, from, to) in [
        ("2026-09-01", "mine", "rival"),
        ("2027-01-10", "rival", "mine"),
    ] {
        player
            .record_movement(PlayerMovementEntry {
                from_team_id: Some(from.into()),
                to_team_id: Some(to.into()),
                ..PlayerMovementEntry::new(date, PlayerMovementKind::PermanentTransfer)
            })
            .expect("recorded");
    }
    player.retired = true;
    crate::retirees::archive_retired_players(&mut game, "2027-06-30", 2026);

    let timeline = query_player_timeline(&game, "m3").expect("a timeline");
    assert!(timeline.retired && timeline.movements_known);
    let moves: Vec<&str> = timeline
        .entries
        .iter()
        .filter(|e| e.source == crate::career_memory::TimelineSource::Archive)
        .map(|e| e.kind.as_str())
        .collect();
    assert_eq!(moves, ["transfer", "returnToClub"]);
}

/// Given a retired record that kept no movement ledger at all
/// Then the timeline says the moves are unknown, which is not the same as "he never moved".
#[test]
fn a_retired_record_without_a_ledger_says_moves_are_unknown() {
    let mut game = career();
    begin_tracking(&mut game);
    game.players
        .iter_mut()
        .find(|p| p.id == "m4")
        .unwrap()
        .retired = true;
    crate::retirees::archive_retired_players(&mut game, "2027-06-30", 2026);
    for record in &mut game.retired_players {
        record.movements.clear();
    }
    let timeline = query_player_timeline(&game, "m4").expect("a timeline");
    assert!(timeline.retired && !timeline.movements_known);
    assert!(timeline.entries.iter().all(|e| e.kind != "transfer"));
}

/// Given two moves registered on the same day (out and straight back)
/// Then each is its own entry with its own key, in ledger order, so nothing is merged or shown twice.
#[test]
fn two_moves_on_one_date_are_two_entries_with_distinct_keys() {
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let mut game = career();
    begin_tracking(&mut game);
    let player = game.players.iter_mut().find(|p| p.id == "m5").unwrap();
    for (from, to) in [("mine", "rival"), ("rival", "mine")] {
        player
            .record_movement(PlayerMovementEntry {
                from_team_id: Some(from.into()),
                to_team_id: Some(to.into()),
                ..PlayerMovementEntry::new("2026-09-01", PlayerMovementKind::PermanentTransfer)
            })
            .expect("recorded");
    }
    let timeline = query_player_timeline(&game, "m5").unwrap();
    let keys: Vec<&str> = timeline.entries.iter().map(|e| e.key.as_str()).collect();
    assert_eq!(keys.len(), 2);
    assert_ne!(keys[0], keys[1]);
    let kinds: Vec<&str> = timeline.entries.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["transfer", "returnToClub"]);
}

// ---------------------------------------------------------------------------
// Attribution: whose goals and appearances a club's tally holds
// ---------------------------------------------------------------------------

fn loan_of(parent: &str, to: &str, start_appearances: u32) -> domain::player::ActiveLoan {
    domain::player::ActiveLoan {
        parent_team_id: parent.into(),
        loan_team_id: to.into(),
        loan_team_name: None,
        start_date: "2026-07-01".into(),
        end_date: "2027-06-30".into(),
        wage_contribution_pct: 50,
        buy_option_fee: None,
        loan_start_minutes: 0,
        loan_start_appearances: start_appearances,
        development_reported_minutes: 0,
        development_reported_appearances: 0,
        terms_source: domain::player::LoanTermsSource::Agreed,
        return_place_held: true,
    }
}

/// Given a player who joined this season from another club with twelve goals and twenty
///   appearances in his season counters, and one who has been at the club all season with five and nine
/// When the memory takes its first look
/// Then the newcomer's tally at this club is empty (those matches were another club's, and the
///   counters cannot be split), the long-serving player's is what his counters say, and the
///   newcomer's first goal for the club is still recorded when he scores it.
#[test]
fn season_counters_carried_across_a_transfer_are_not_the_new_clubs() {
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let mut game = career();
    game.season_context.season_start = Some("2026-08-01".into());
    let newcomer = game.players.iter_mut().find(|p| p.id == "m7").unwrap();
    newcomer.stats.goals = 12;
    newcomer.stats.appearances = 20;
    newcomer
        .record_movement(PlayerMovementEntry {
            from_team_id: Some("rival".into()),
            to_team_id: Some("mine".into()),
            ..PlayerMovementEntry::new("2026-08-10", PlayerMovementKind::PermanentTransfer)
        })
        .expect("recorded");
    let regular = game.players.iter_mut().find(|p| p.id == "m8").unwrap();
    regular.stats.goals = 5;
    regular.stats.appearances = 9;

    begin_tracking(&mut game);
    let tally = |game: &Game, id: &str| game.career_memory.tallies[&format!("{id}|mine")].clone();
    assert_eq!(
        (tally(&game, "m7").appearances, tally(&game, "m7").goals),
        (0, 0)
    );
    assert_eq!(
        (tally(&game, "m8").appearances, tally(&game, "m8").goals),
        (9, 5)
    );

    play(
        &mut game,
        "fx1",
        &report(1, 0, &[("m7", stats(90, 1, 7.0))]),
    );
    assert_eq!(count(&game, "m7", MilestoneKind::FirstGoal), 1);
    assert_eq!(count(&game, "m7", MilestoneKind::FirstAppearance), 1);
}

/// Given a player of ours on loan at the rival, whose season counters hold 30 appearances of which
///   22 were before the loan
/// When the memory takes its first look
/// Then the rival's tally for him is the eight since the loan began; the goals, which were not
///   snapshotted at the loan's start, are not claimed.
#[test]
fn a_loanees_counters_before_the_loan_are_not_the_borrowers() {
    let mut game = career();
    let loanee = game.players.iter_mut().find(|p| p.id == "m9").unwrap();
    loanee.team_id = Some("rival".into());
    loanee.active_loan = Some(loan_of("mine", "rival", 22));
    loanee.stats.appearances = 30;
    loanee.stats.goals = 11;

    begin_tracking(&mut game);

    let tally = &game.career_memory.tallies["m9|rival"];
    assert_eq!((tally.appearances, tally.goals), (8, 0));
}

/// Given one finished match delivered twice to the memory by two paths
/// Then it counts once: the tally, the edition count and the milestones are those of one match.
#[test]
fn a_match_delivered_twice_is_remembered_once() {
    let mut game = career();
    begin_tracking(&mut game);
    let scorer = report(3, 0, &[("m4", stats(90, 3, 9.3))]);
    play(&mut game, "fx1", &scorer);
    let before = game.career_memory.clone();
    crate::career_memory::observe_match(&mut game, "fx1", &scorer);
    crate::career_memory::observe_match(&mut game, "fx1", &scorer);
    assert_eq!(game.career_memory, before);
    assert_eq!(game.career_memory.tallies["m4|mine"].goals, 3);
}

/// Given two competitions that reuse a fixture id, and a hat-trick in each
/// Then both are remembered: a match is told apart by competition and season, not by its id alone.
#[test]
fn a_fixture_id_reused_by_another_competition_is_another_match() {
    let mut game = career();
    begin_tracking(&mut game);
    let hat_trick = report(3, 0, &[("m4", stats(90, 3, 7.0))]);
    play(&mut game, "fx1", &hat_trick);
    // The cup's own fixture, with the same id, is finalised through the same stage.
    let mut cup = game.league.take().unwrap();
    cup.id = "cup".into();
    cup.fixtures = vec![fixture("fx1", "2026-09-02", FixtureCompetition::Cup)];
    cup.fixtures[0].competition_id = "cup".into();
    game.league = Some(cup);
    crate::career_memory::observe_match(&mut game, "fx1", &hat_trick);

    assert_eq!(count(&game, "m4", MilestoneKind::HatTrick), 2);
    assert_eq!(game.career_memory.tallies["m4|mine"].goals, 6);
}

/// Given a player who retired and then came back (he is in the retired archive and on the books)
/// Then his timeline is that of an active player: not retired, with his moves read from the ledger
///   he is playing under now.
#[test]
fn a_player_who_came_back_from_retirement_is_not_shown_as_retired() {
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let mut game = career();
    begin_tracking(&mut game);
    let player = game.players.iter_mut().find(|p| p.id == "m3").unwrap();
    player
        .record_movement(PlayerMovementEntry {
            from_team_id: Some("mine".into()),
            to_team_id: Some("rival".into()),
            ..PlayerMovementEntry::new("2026-09-01", PlayerMovementKind::PermanentTransfer)
        })
        .expect("recorded");
    let twin = player.clone();
    game.retired_players
        .push(domain::retired_player::RetiredPlayer::from_player(
            &twin,
            "2026-06-30",
            2025,
        ));

    let timeline = query_player_timeline(&game, "m3").unwrap();
    assert!(!timeline.retired);
    assert!(timeline.movements_known);
    assert!(timeline.entries.iter().any(|e| e.kind == "transfer"));
}

/// Given a player who arrived before the season began, with 9 appearances and 5 goals this season
/// Then those are the club's: an arrival before the season's start is all his season here.
#[test]
fn counters_of_a_player_who_arrived_before_the_season_are_the_clubs() {
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let mut game = career();
    game.season_context.season_start = Some("2026-08-01".into());
    let player = game.players.iter_mut().find(|p| p.id == "m8").unwrap();
    player.stats.goals = 5;
    player.stats.appearances = 9;
    player
        .record_movement(PlayerMovementEntry {
            from_team_id: Some("rival".into()),
            to_team_id: Some("mine".into()),
            ..PlayerMovementEntry::new("2026-07-10", PlayerMovementKind::PermanentTransfer)
        })
        .expect("recorded");
    begin_tracking(&mut game);
    let tally = &game.career_memory.tallies["m8|mine"];
    assert_eq!((tally.appearances, tally.goals), (9, 5));
}

/// Given a match between two other clubs in which nobody the memory follows played
/// Then it leaves no trace: the set of observed matches does not grow with the world's fixtures.
#[test]
fn a_match_nobody_followed_played_in_is_not_remembered() {
    let mut game = career();
    begin_tracking(&mut game);
    let mut other = game.league.take().unwrap();
    other.fixtures = vec![fixture("far", "2026-09-02", FixtureCompetition::League)];
    other.fixtures[0].home_team_id = "away1".into();
    other.fixtures[0].away_team_id = "away2".into();
    game.league = Some(other);
    let before = game.career_memory.clone();
    crate::career_memory::observe_match(
        &mut game,
        "far",
        &report(1, 0, &[("r1", stats(90, 1, 7.0))]),
    );
    assert_eq!(game.career_memory, before);
}

/// Given a player the memory does not follow
/// Then his timeline says so and invents nothing; an unknown id has none.
#[test]
fn a_player_nobody_follows_has_no_invented_story() {
    let mut game = career();
    begin_tracking(&mut game);
    let timeline = query_player_timeline(&game, "r3").expect("a timeline");
    assert!(!timeline.followed && timeline.entries.is_empty());
    assert_eq!(timeline.tracking_since, TODAY);
    assert!(query_player_timeline(&game, "nobody").is_none());
}

/// Given the whole game state
/// When a day is observed
/// Then nothing but the memory changes: the observers neither read nor move a random stream.
#[test]
fn observing_changes_nothing_but_the_memory() {
    let mut game = career();
    begin_tracking(&mut game);
    let mut before = game.clone();
    before.career_memory = Default::default();
    game.players
        .iter_mut()
        .find(|p| p.id == "m7")
        .unwrap()
        .injury = Some(Injury {
        name: "Knee".into(),
        days_remaining: 60,
    });
    before
        .players
        .iter_mut()
        .find(|p| p.id == "m7")
        .unwrap()
        .injury = Some(Injury {
        name: "Knee".into(),
        days_remaining: 60,
    });
    observe_day(&mut game, "2026-08-16");
    let mut after = game.clone();
    after.career_memory = Default::default();
    assert_eq!(
        serde_json::to_string(&before).unwrap(),
        serde_json::to_string(&after).unwrap()
    );
}

/// Given the copy of the game that goes to the screens
/// Then it carries no memory, and the real game still has it.
#[test]
fn the_wire_copy_carries_no_memory() {
    let mut game = career();
    begin_tracking(&mut game);
    assert!(game.ui_clone().career_memory.milestones.is_empty());
    assert!(game.ui_clone().career_memory.tracked_players.is_empty());
    assert!(!game.career_memory.tracked_players.is_empty());
}

/// Given a followed player's transfer to another club and back
/// Then the timeline reads the moves from his ledger, and the return is named as one.
#[test]
fn moves_come_from_the_movement_ledger_and_a_return_is_named() {
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let mut game = career();
    begin_tracking(&mut game);
    let player = game.players.iter_mut().find(|p| p.id == "m10").unwrap();
    for (date, from, to) in [
        ("2026-09-01", "mine", "rival"),
        ("2027-01-10", "rival", "mine"),
    ] {
        player
            .record_movement(PlayerMovementEntry {
                from_team_id: Some(from.into()),
                to_team_id: Some(to.into()),
                ..PlayerMovementEntry::new(date, PlayerMovementKind::PermanentTransfer)
            })
            .expect("recorded");
    }
    let timeline = query_player_timeline(&game, "m10").unwrap();
    let kinds: Vec<&str> = timeline.entries.iter().map(|e| e.kind.as_str()).collect();
    assert_eq!(kinds, ["transfer", "returnToClub"]);
}

/// Given a division's awards, won by a followed player and by one nobody follows
/// When the awards are observed twice (a retry of the season's end)
/// Then the followed winner has the award once, dated by the last match, and the other has none.
#[test]
fn an_individual_award_is_remembered_for_a_followed_winner_once() {
    use crate::season_awards::{AwardEntry, SeasonAwards};
    let mut game = career();
    begin_tracking(&mut game);
    let entry = |id: &str, value: f64| AwardEntry {
        player_id: id.into(),
        player_name: id.into(),
        team_id: "mine".into(),
        team_name: "mine FC".into(),
        value,
    };
    let awards = SeasonAwards {
        golden_boot: vec![entry("m3", 21.0)],
        player_of_year: vec![entry("r3", 7.9)],
        most_appearances: vec![entry("m4", 40.0)],
        ..SeasonAwards::default()
    };
    super::observe_awards(&mut game, &awards, 2026, "league", "2027-05-20");
    super::observe_awards(&mut game, &awards, 2026, "league", "2027-05-20");
    assert_eq!(count(&game, "m3", MilestoneKind::AwardWon), 1);
    let award = game
        .career_memory
        .find("player:m3:award:goldenBoot:league:2026")
        .expect("the golden boot");
    assert_eq!((award.date.as_str(), award.value), ("2027-05-20", 21));
    assert_eq!(count(&game, "r3", MilestoneKind::AwardWon), 0);
    assert_eq!(
        count(&game, "m4", MilestoneKind::AwardWon),
        0,
        "an appearance count is not an honour"
    );
}

fn told(game: &Game) -> Vec<String> {
    game.messages
        .iter()
        .filter(|m| m.id.starts_with("milestone_"))
        .map(|m| m.id.clone())
        .collect()
}

/// Given a graduate's promotion and a veteran's debut on the same day
/// When the day ends
/// Then the manager is told of the graduate only (a veteran signing's debut is not news), once, and
/// the veteran's debut is still on his timeline.
#[test]
fn a_graduate_is_announced_and_a_veterans_debut_is_only_recorded() {
    let mut game = career();
    begin_tracking(&mut game);
    game.players
        .iter_mut()
        .find(|p| p.id == "kid")
        .unwrap()
        .squad_role = SquadRole::Senior;
    play(
        &mut game,
        "fx1",
        &report(0, 0, &[("m3", stats(90, 0, 6.5))]),
    );
    observe_day(&mut game, TODAY);
    observe_day(&mut game, TODAY);
    assert_eq!(told(&game), vec!["milestone_player:kid:promoted:mine"]);
    assert_eq!(count(&game, "m3", MilestoneKind::FirstAppearance), 1);
    let message = game
        .messages
        .iter()
        .find(|m| m.id.starts_with("milestone_"))
        .unwrap();
    assert_eq!(message.context.player_id.as_deref(), Some("kid"));
    assert_eq!(
        message.subject_key.as_deref(),
        Some("be.msg.milestone.firstTeamPromotion.subject")
    );
}

/// Given more notable milestones in a week than the rate allows
/// Then one is told a day, the most significant first, never more than four in a fortnight, and
/// every one is still recorded.
#[test]
fn announcements_are_rate_limited_by_significance_and_everything_is_recorded() {
    use crate::season_awards::{AwardEntry, SeasonAwards};
    let mut game = career();
    begin_tracking(&mut game);
    let entry = |id: &str| AwardEntry {
        player_id: id.into(),
        player_name: id.into(),
        team_id: "mine".into(),
        team_name: "mine FC".into(),
        value: 10.0,
    };
    // Six honours and a hat-trick, all on the same day.
    play(
        &mut game,
        "fx1",
        &report(3, 0, &[("m3", stats(90, 3, 7.0))]),
    );
    for (n, id) in ["m1", "m2", "m4", "m5", "m6"].iter().enumerate() {
        let awards = SeasonAwards {
            golden_boot: vec![entry(id)],
            ..SeasonAwards::default()
        };
        super::observe_awards(&mut game, &awards, 2026, &format!("league{n}"), TODAY);
    }
    observe_day(&mut game, TODAY);
    assert_eq!(told(&game).len(), 1, "one a day");
    assert!(
        told(&game)[0].contains(":award:"),
        "an honour before a hat-trick: {:?}",
        told(&game)
    );
    for day in 16..=19 {
        game.clock.current_date = Utc.with_ymd_and_hms(2026, 8, day, 12, 0, 0).unwrap();
        observe_day(&mut game, &format!("2026-08-{day}"));
    }
    // Four in the fortnight, then nothing more, though the milestones were all recorded.
    assert_eq!(told(&game).len(), 4);
    assert_eq!(
        game.career_memory
            .milestones
            .iter()
            .filter(|m| m.kind == MilestoneKind::AwardWon)
            .count(),
        5
    );
}

/// Given a milestone that is already a few days old when delivery looks
/// Then it is kept and not announced: it is history, not news.
#[test]
fn a_stale_milestone_is_kept_and_not_announced() {
    let mut game = career();
    begin_tracking(&mut game);
    game.players
        .iter_mut()
        .find(|p| p.id == "kid")
        .unwrap()
        .squad_role = SquadRole::Senior;
    observe_day(&mut game, "2026-08-16");
    assert!(
        game.career_memory
            .find("player:kid:promoted:mine")
            .is_some()
    );
    // The inbox was cleared and a week passes before delivery would run again.
    game.messages.retain(|m| !m.id.starts_with("milestone_"));
    for m in &mut game.career_memory.milestones {
        m.announced = false;
    }
    super::announce(&mut game, "2026-08-30");
    assert!(told(&game).is_empty());
    assert!(game.career_memory.milestones.iter().all(|m| m.announced));
}

/// Given a milestone that was told and whose message the manager then deleted
/// When delivery looks again, even with the milestone marked as not yet told
/// Then it is not told a second time: the sent-ledger remembers, not the mailbox.
#[test]
fn a_deleted_announcement_is_not_sent_again() {
    let mut game = career();
    begin_tracking(&mut game);
    game.players
        .iter_mut()
        .find(|p| p.id == "kid")
        .unwrap()
        .squad_role = SquadRole::Senior;
    observe_day(&mut game, "2026-08-16");
    assert_eq!(told(&game).len(), 1);
    game.messages.retain(|m| !m.id.starts_with("milestone_"));
    for m in &mut game.career_memory.milestones {
        m.announced = false;
    }
    super::announce(&mut game, "2026-08-17");
    assert!(told(&game).is_empty());
}
