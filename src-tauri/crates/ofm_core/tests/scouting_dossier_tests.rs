//! The scouting dossier: reports as estimates, the shortlist, assignments that can be cancelled and
//! handed on, and the screen projection. Nothing here reads a hidden value the club has not earned.

use chrono::{TimeZone, Utc};
use domain::manager::Manager;
use domain::player::{Player, PlayerAttributes, Position};
use domain::staff::{Staff, StaffAttributes, StaffRole};
use domain::team::Team;
use ofm_core::clock::GameClock;
use ofm_core::game::Game;
use ofm_core::scouting::{cancel_scouting, process_scouting, reassign_scouting, send_scout};
use ofm_core::scouting_dossier::{
    Confidence, Range, SHORTLIST_MAX, shortlist_add, shortlist_remove,
};
use ofm_core::scouting_view::{ReportStatus, dossier_view, targets_view};

fn attrs() -> PlayerAttributes {
    PlayerAttributes {
        pace: 70,
        stamina: 65,
        strength: 60,
        agility: 68,
        passing: 72,
        shooting: 66,
        tackling: 58,
        dribbling: 74,
        defending: 55,
        positioning: 62,
        vision: 70,
        decisions: 64,
        composure: 60,
        aggression: 50,
        teamwork: 66,
        leadership: 55,
        handling: 30,
        reflexes: 30,
        aerial: 58,
    }
}

fn player(id: &str, team: Option<&str>, ovr: u8, potential: u8) -> Player {
    let mut p = Player::new(
        id.to_string(),
        id.to_string(),
        format!("Player {id}"),
        "2005-03-15".to_string(),
        "BR".to_string(),
        Position::Midfielder,
        attrs(),
    );
    p.team_id = team.map(str::to_string);
    p.ovr = ovr;
    p.potential = potential;
    p
}

fn team(id: &str) -> Team {
    Team::new(
        id.to_string(),
        format!("{id} FC"),
        id[..3].to_string(),
        "England".to_string(),
        "London".to_string(),
        "Stadium".to_string(),
        40_000,
    )
}

fn scout(id: &str, ability: u8, potential: u8) -> Staff {
    let mut s = Staff::new(
        id.to_string(),
        "Scout".to_string(),
        format!("Nr{id}"),
        "1985-01-01".to_string(),
        StaffRole::Scout,
        StaffAttributes {
            coaching: 30,
            judging_ability: ability,
            judging_potential: potential,
            physiotherapy: 20,
        },
    );
    s.team_id = Some("team1".to_string());
    s
}

fn game_with(scouts: Vec<Staff>, targets: usize) -> Game {
    let mut manager = Manager::new(
        "mgr1".into(),
        "Test".into(),
        "Manager".into(),
        "1980-01-01".into(),
        "England".into(),
    );
    manager.hire("team1".to_string());
    let mut players = vec![player("own", Some("team1"), 60, 70)];
    for n in 0..targets {
        players.push(player(&format!("t{n}"), Some("team2"), 62, 78));
    }
    Game::new(
        GameClock::new(Utc.with_ymd_and_hms(2025, 6, 15, 12, 0, 0).unwrap()),
        manager,
        vec![team("team1"), team("team2")],
        players,
        scouts,
        vec![],
    )
}

fn finish(game: &mut Game) {
    for _ in 0..12 {
        process_scouting(game);
        game.clock.advance_days(1);
    }
}

fn truth(game: &Game, id: &str) -> (u8, u8) {
    let p = game.players.iter().find(|p| p.id == id).unwrap();
    (p.ovr, p.potential)
}

/// Given a scout sent to a player
/// When the job finishes
/// Then the dossier holds a report, written by the noisy model, whose range is centred on what the
///      scout read rather than on the truth, and the player is no longer unscouted.
#[test]
fn a_finished_job_writes_a_report_from_a_noisy_reading() {
    let mut off_centre = 0;
    let mut outside = 0;
    for n in 0..60 {
        let mut game = game_with(vec![scout("s1", 70, 70)], 1);
        // A different assignment day gives a different draw.
        game.clock.advance_days(n);
        send_scout(&mut game, "s1", "t0").unwrap();
        finish(&mut game);
        let report = game.scouting_dossier.report_on("t0").expect("a report");
        let (ovr, potential) = truth(&game, "t0");
        assert_eq!(
            game.scouting_dossier.model_of(report),
            ofm_core::scouting_observation::ObservationModel::Noisy
        );
        if report.ability.mid() != ovr {
            off_centre += 1;
        }
        if !report.ability.contains(ovr) || !report.potential.unwrap().contains(potential) {
            outside += 1;
        }
    }
    assert!(off_centre > 40, "the estimate was centred on the truth");
    // An estimate misses sometimes (about one range in five); a model that never missed would be
    // the one this replaced.
    assert!(outside > 0, "no report in sixty ever missed the truth");
}

/// Given a sharp scout and a poor one on the same players
/// When both report
/// Then the sharp scout's ranges are narrower and his confidence higher, and the poor one cannot
///      judge potential at all when he is below the floor.
#[test]
fn scout_quality_sets_the_width_and_the_confidence() {
    let report_of = |ability: u8, potential: u8| {
        let mut game = game_with(vec![scout("s1", ability, potential)], 1);
        send_scout(&mut game, "s1", "t0").unwrap();
        finish(&mut game);
        game.scouting_dossier.report_on("t0").unwrap().clone()
    };
    let sharp = report_of(90, 90);
    let poor = report_of(35, 20);
    assert!(sharp.ability.width() < poor.ability.width());
    assert_eq!(sharp.confidence(), Confidence::High);
    assert_eq!(poor.confidence(), Confidence::Low);
    assert!(sharp.potential.is_some());
    assert!(poor.potential.is_none());
}

/// Given a player scouted twice in the same season by the same scout, and once by another
/// When the reports land
/// Then the count rises, the readings behind them are kept, the second scout narrows the range more
///      than the first scout's second report, nothing is intersected into a point, and a report from
///      a later season replaces the old one.
#[test]
fn reports_combine_in_a_season_and_a_later_season_replaces_them() {
    let mut game = game_with(vec![scout("s1", 50, 50), scout("s2", 50, 50)], 1);
    game.season_context.season_start = Some("2025-01-01".to_string());
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    let first = game.scouting_dossier.report_on("t0").unwrap().clone();
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    let again = game.scouting_dossier.report_on("t0").unwrap().clone();
    send_scout(&mut game, "s2", "t0").unwrap();
    finish(&mut game);
    let other = game.scouting_dossier.report_on("t0").unwrap().clone();
    assert_eq!((first.reports, again.reports, other.reports), (1, 2, 3));
    assert!(again.ability.width() <= first.ability.width());
    assert!(other.ability.width() < again.ability.width());
    assert!(other.ability.width() >= 2, "a report is never a point");
    assert_eq!(game.scouting_dossier.reports.len(), 1);
    assert_eq!(game.scouting_dossier.observations[0].observations.len(), 3);

    let mut game = game_with(vec![scout("s1", 50, 50)], 1);
    game.season_context.season_start = Some("2025-06-01".to_string());
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    game.season_context.season_start = Some("2026-06-01".to_string());
    game.clock.advance_days(400);
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    assert_eq!(game.scouting_dossier.report_on("t0").unwrap().reports, 1);
    assert_eq!(game.scouting_dossier.observations[0].observations.len(), 1);
}

/// Given a report from before the noisy model, whose range held the truth
/// When a save is loaded and a new report is made on the same player the same season
/// Then the legacy report is never re-drawn on load, is recognised as legacy, and the new reading
///      starts a set of its own while the count of reports goes on.
#[test]
fn a_legacy_report_stays_legacy_until_a_new_reading_replaces_it() {
    let mut game = game_with(vec![scout("s1", 60, 60)], 1);
    game.season_context.season_start = Some("2025-01-01".to_string());
    game.scouting_dossier
        .reports
        .push(ofm_core::scouting_dossier::ScoutReport {
            player_id: "t0".into(),
            scout_id: "old".into(),
            scout_name: "Old Scout".into(),
            scouted_on: "2025-02-01".into(),
            judging_ability: 60,
            judging_potential: 60,
            reports: 1,
            ability: Range { low: 66, high: 74 },
            potential: Some(Range { low: 70, high: 84 }),
            age: 20,
            strengths: vec![],
            weaknesses: vec![],
        });
    let before = serde_json::to_string(&game.scouting_dossier).unwrap();
    let reloaded: ofm_core::scouting_dossier::ScoutingDossier =
        serde_json::from_str(&before).unwrap();
    assert_eq!(
        serde_json::to_string(&reloaded).unwrap(),
        before,
        "loading must not re-draw it"
    );
    let legacy = game.scouting_dossier.reports[0].clone();
    assert_eq!(
        game.scouting_dossier.model_of(&legacy),
        ofm_core::scouting_observation::ObservationModel::Legacy
    );
    game.clock.advance_days(10);
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    let report = game.scouting_dossier.report_on("t0").unwrap();
    assert_eq!(report.reports, 2);
    assert_eq!(game.scouting_dossier.observations[0].observations.len(), 1);
}

/// Given the same scout reading the same player on two different days
/// Then the two readings are different numbers (each report brings its own noise) and both are kept.
#[test]
fn two_reports_of_one_scout_are_two_readings() {
    let mut game = game_with(vec![scout("s1", 30, 30)], 1);
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    let set = &game.scouting_dossier.observations[0].observations;
    assert_eq!(set.len(), 2);
    assert_ne!(set[0].ability, set[1].ability);
}

/// Given the same career state twice
/// When the same scout is sent to the same player
/// Then the two dossiers are identical (the report is part of the assignment, not of the clock).
#[test]
fn the_same_assignment_writes_the_same_report() {
    let run = || {
        let mut game = game_with(vec![scout("s1", 60, 60)], 1);
        send_scout(&mut game, "s1", "t0").unwrap();
        finish(&mut game);
        serde_json::to_string(&game.scouting_dossier).unwrap()
    };
    assert_eq!(run(), run());
}

/// Given a player outside the manager's division
/// When a scout is sent
/// Then the job takes two days longer than the scout's own time, so scouting costs game time.
#[test]
fn a_distant_player_takes_longer_to_scout() {
    let mut game = game_with(vec![scout("s1", 90, 90)], 1);
    send_scout(&mut game, "s1", "t0").unwrap();
    assert_eq!(game.scouting_assignments[0].days_remaining, 2 + 2);
}

/// Given a player being scouted
/// When the manager cancels the job, or hands it to a second scout
/// Then the job disappears (no report is written), or moves with its days intact; unknown jobs,
///      the same scout and a busy scout are refused.
#[test]
fn a_player_job_can_be_cancelled_and_reassigned() {
    let mut game = game_with(vec![scout("s1", 70, 70), scout("s2", 70, 70)], 2);
    send_scout(&mut game, "s1", "t0").unwrap();
    let id = game.scouting_assignments[0].id.clone();
    assert_eq!(
        reassign_scouting(&mut game, &id, "s1").unwrap_err(),
        "be.error.scouting.scoutAlreadyAssignedToSearch"
    );
    reassign_scouting(&mut game, &id, "s2").unwrap();
    assert_eq!(game.scouting_assignments[0].scout_id, "s2");
    send_scout(&mut game, "s1", "t1").unwrap();
    assert!(
        reassign_scouting(&mut game, &id, "s1")
            .unwrap_err()
            .starts_with("be.error.scouting.scoutAssignmentFull")
    );
    cancel_scouting(&mut game, &id).unwrap();
    assert_eq!(
        cancel_scouting(&mut game, &id).unwrap_err(),
        "be.error.scouting.assignmentNotFound"
    );
    finish(&mut game);
    assert!(game.scouting_dossier.report_on("t0").is_none());
    assert!(game.scouting_dossier.report_on("t1").is_some());
}

/// Given a shortlist
/// When players are added and removed
/// Then own players, duplicates, unknown players and a full list are refused with keys, and
///      removing someone who is not listed is refused.
#[test]
fn the_shortlist_refuses_what_it_cannot_hold() {
    let mut game = game_with(vec![], SHORTLIST_MAX + 1);
    assert_eq!(
        shortlist_add(&mut game, "own").unwrap_err(),
        "be.error.scouting.shortlistOwnPlayer"
    );
    assert_eq!(
        shortlist_add(&mut game, "nobody").unwrap_err(),
        "be.error.playerNotFound"
    );
    shortlist_add(&mut game, "t0").unwrap();
    assert_eq!(
        shortlist_add(&mut game, "t0").unwrap_err(),
        "be.error.scouting.shortlistAlready"
    );
    for n in 1..SHORTLIST_MAX {
        shortlist_add(&mut game, &format!("t{n}")).unwrap();
    }
    assert_eq!(
        shortlist_add(&mut game, &format!("t{SHORTLIST_MAX}")).unwrap_err(),
        "be.error.scouting.shortlistFull"
    );
    shortlist_remove(&mut game, "t0").unwrap();
    assert_eq!(
        shortlist_remove(&mut game, "t0").unwrap_err(),
        "be.error.scouting.shortlistNotListed"
    );
}

/// Given a shortlisted player who then signs for the manager's club, and another who retires
/// When a day is processed
/// Then both leave the shortlist and the one still pursuable stays.
#[test]
fn the_shortlist_drops_players_who_can_no_longer_be_pursued() {
    let mut game = game_with(vec![], 3);
    for id in ["t0", "t1", "t2"] {
        shortlist_add(&mut game, id).unwrap();
    }
    game.players
        .iter_mut()
        .find(|p| p.id == "t0")
        .unwrap()
        .team_id = Some("team1".into());
    game.players
        .iter_mut()
        .find(|p| p.id == "t1")
        .unwrap()
        .retired = true;
    process_scouting(&mut game);
    let left: Vec<&str> = game
        .scouting_dossier
        .shortlist
        .iter()
        .map(|e| e.player_id.as_str())
        .collect();
    assert_eq!(left, vec!["t2"]);

    // A player who has gone from the world leaves; a free agent (no club) stays pursuable.
    game.players.push(player("free", None, 55, 60));
    shortlist_add(&mut game, "free").unwrap();
    game.players.retain(|p| p.id != "t2");
    process_scouting(&mut game);
    let left: Vec<&str> = game
        .scouting_dossier
        .shortlist
        .iter()
        .map(|e| e.player_id.as_str())
        .collect();
    assert_eq!(left, vec!["free"]);
}

/// Given one scouted and one unscouted target
/// When the screen projection is built
/// Then the unscouted one has no estimate and says so as a risk, the scouted one has ranges and a
///      status, and neither carries the hidden potential as a field of its own.
#[test]
fn the_view_separates_what_is_known_from_what_is_not() {
    let mut game = game_with(vec![scout("s1", 80, 80)], 2);
    game.season_context.season_start = Some("2025-06-01".to_string());
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    shortlist_add(&mut game, "t1").unwrap();
    let views = targets_view(&game, &["t0".into(), "t1".into(), "ghost".into()]);
    assert_eq!(views.len(), 2);
    let scouted = &views[0];
    let unscouted = &views[1];
    assert_eq!(scouted.status, ReportStatus::Current);
    assert!(scouted.report.as_ref().unwrap().potential.is_some());
    assert_eq!(unscouted.status, ReportStatus::Unscouted);
    assert!(unscouted.report.is_none());
    assert!(unscouted.risks.contains(&"unscouted".to_string()));
    assert!(unscouted.shortlisted);
    // The true potential (78) is not a value the unscouted view can show, under any field name.
    let json = serde_json::to_value(unscouted).unwrap().to_string();
    assert!(
        !json.contains(":78,") && !json.contains(":78}") && !json.contains("[78"),
        "{json}"
    );
    assert!(!json.contains("\"potential\""));

    let dossier = dossier_view(&game);
    assert_eq!(dossier.reports.len(), 1);
    assert_eq!(dossier.shortlist.len(), 1);
}

/// Given a scouted and an unscouted target at a club outside the manager's division
/// When the screen projection is built
/// Then the unscouted one reads as a public standing with no `ovr` field and no squad verdict
///      (the club cannot judge a fit it cannot measure), and the scouted one reads as the
///      report's own range
#[test]
fn an_unscouted_target_shows_no_rating_and_no_squad_verdict() {
    let mut game = game_with(vec![scout("s1", 80, 80)], 2);
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    let views = targets_view(&game, &["t0".into(), "t1".into()]);
    let (scouted, unscouted) = (&views[0], &views[1]);

    let report = scouted.report.as_ref().unwrap();
    assert_eq!(
        scouted.rating.bounds(),
        (report.ability.low, report.ability.high)
    );
    assert!(matches!(
        unscouted.rating,
        ofm_core::rating_view::RatingView::Standing { .. }
    ));
    assert!(unscouted.squad_impact.is_none());
    let json = serde_json::to_value(unscouted).unwrap();
    assert!(json.get("ovr").is_none(), "{json}");
    assert!(json["rating"].get("ovr").is_none(), "{json}");
}

/// Given an unscouted target whose true rating is far above the club's best
/// When the squad verdict is asked, before and after the true rating changes
/// Then it is the same: an unscouted player's verdict cannot be used to measure him
#[test]
fn the_squad_verdict_of_an_unscouted_target_does_not_follow_his_true_rating() {
    let mut game = game_with(vec![], 1);
    let before = targets_view(&game, &["t0".into()])[0].squad_impact;
    game.players.iter_mut().find(|p| p.id == "t0").unwrap().ovr = 95;
    let after = targets_view(&game, &["t0".into()])[0].squad_impact;

    assert_eq!(before, after);
    assert!(after.is_none());
}

/// Given a report written before this season started
/// When the view is built
/// Then it is stale and carries the risk.
#[test]
fn a_report_from_an_earlier_season_is_stale() {
    let mut game = game_with(vec![scout("s1", 80, 80)], 1);
    send_scout(&mut game, "s1", "t0").unwrap();
    finish(&mut game);
    game.season_context.season_start = Some("2030-01-01".to_string());
    let view = &targets_view(&game, &["t0".into()])[0];
    assert_eq!(view.status, ReportStatus::Stale);
    assert!(view.risks.contains(&"staleReport".to_string()));
}

/// Given a player who is a free agent and one at a club
/// When their views are built
/// Then only the club's player has a fee to afford.
#[test]
fn only_a_player_with_a_club_has_a_fee() {
    let mut game = game_with(vec![], 1);
    game.players.push(player("free", None, 55, 60));
    let views = targets_view(&game, &["t0".into(), "free".into()]);
    assert!(views[0].fee_affordable.is_some());
    assert!(views[1].fee_affordable.is_none());
    assert!(views[1].is_free_agent);
}

/// Scouts every target once with `scout_id`, one after another.
fn scout_one(game: &mut Game, scout_id: &str, player_id: &str) {
    send_scout(game, scout_id, player_id).unwrap();
    finish(game);
}

fn scout_everyone(game: &mut Game, scout_id: &str, targets: usize) {
    for n in 0..targets {
        send_scout(game, scout_id, &format!("t{n}")).unwrap();
        finish(game);
    }
}

/// Given eighty identical players (rated 62, ceiling 78) and one ordinary scout
/// When he scouts each
/// Then some are underrated and some overrated by a margin that matters (a pleasant surprise and a
///      disappointment waiting to be found out), the screens show many different ranges for what
///      is the same player, and a second scout's look makes the group's reading better on
///      average without making every one right.
#[test]
fn estimates_produce_surprises_and_a_second_look_helps_on_average() {
    let targets = 80;
    let mut game = game_with(vec![scout("s1", 55, 55), scout("s2", 55, 55)], targets);
    // Each player is read by the first scout and then, straight after, by the second: a second look
    // at the same player, not one a year later (a job takes 12 days, so two rounds of 80 would be
    // years apart, far outside the window in which readings are combined as fresh).
    let mut first: Vec<(i32, i32)> = Vec::new();
    let mut first_ranges = std::collections::BTreeSet::new();
    for n in 0..targets {
        let id = format!("t{n}");
        scout_one(&mut game, "s1", &id);
        let r = game.scouting_dossier.report_on(&id).unwrap();
        first.push((
            i32::from(r.ability.mid()),
            i32::from(r.potential.unwrap().mid()),
        ));
        first_ranges.insert((r.ability.low, r.ability.high));
        scout_one(&mut game, "s2", &id);
    }
    let underrated = first.iter().filter(|(a, _)| *a <= 62 - 3).count();
    let overrated = first.iter().filter(|(a, _)| *a >= 62 + 3).count();
    assert!(
        underrated >= 3 && overrated >= 3,
        "{underrated} under, {overrated} over"
    );
    let ceilings_off = first.iter().filter(|(_, p)| (p - 78).abs() >= 5).count();
    assert!(
        ceilings_off >= 5,
        "ceilings are read with error too: {ceilings_off}"
    );

    // The same player, read differently by the club: the screens' ratings are not one range.
    assert!(
        first_ranges.len() >= 8,
        "{} distinct ranges for one player",
        first_ranges.len()
    );

    let mean_error = |read: &dyn Fn(usize) -> i32| -> f64 {
        (0..targets)
            .map(|n| f64::from((read(n) - 62).abs()))
            .sum::<f64>()
            / targets as f64
    };
    let before = mean_error(&|n| first[n].0);
    let after = mean_error(&|n| {
        i32::from(
            game.scouting_dossier
                .report_on(&format!("t{n}"))
                .unwrap()
                .ability
                .mid(),
        )
    });
    assert!(
        after < before,
        "a second scout did not help on average: {before} -> {after}"
    );
    let still_wrong = (0..targets)
        .filter(|n| {
            let r = game.scouting_dossier.report_on(&format!("t{n}")).unwrap();
            !r.ability.contains(62)
        })
        .count();
    assert!(
        still_wrong > 0,
        "no one is ever still wrong after two scouts"
    );
    assert!(game.scouting_dossier.reports.iter().all(|r| r.reports == 2));
}

/// Given a player read by one scout and then, more than the freshness window later, by another
/// When the second report is written
/// Then the shown range is the second reading's alone: the old reading is kept as a reading but does
///      not narrow the range around a player who has had months to change.
#[test]
fn a_report_months_after_the_first_is_not_narrowed_by_it() {
    use ofm_core::scouting_observation::{FRESH_DAYS, ranges_of};
    let mut game = game_with(vec![scout("s1", 55, 55), scout("s2", 55, 55)], 1);
    scout_one(&mut game, "s1", "t0");
    game.clock.advance_days(FRESH_DAYS + 30);
    scout_one(&mut game, "s2", "t0");

    let readings = game
        .scouting_dossier
        .observations
        .iter()
        .find(|set| set.player_id == "t0")
        .unwrap()
        .observations
        .clone();
    assert_eq!(readings.len(), 2, "the old reading is kept");
    let latest_alone = ranges_of(&readings[1..]).unwrap();
    let shown = game.scouting_dossier.report_on("t0").unwrap();
    assert_eq!(shown.ability, latest_alone.ability);
    assert_eq!(
        shown.reports, 2,
        "the count of reports still says two looks were made"
    );
}

/// Given two scouts who agree on a player's ability and are far apart on his ceiling
/// When the manager's screen is built
/// Then the ceiling flag is raised and the ability flag is not, each from its own half of the
///      dossier's answer: a ceiling in dispute is never shown as agreed, and the ability is not
///      called disputed because of it.
#[test]
fn the_screen_carries_each_disagreement_flag_from_its_own_quantity() {
    let mut game = game_with(vec![scout("s1", 55, 55), scout("s2", 55, 55)], 1);
    scout_one(&mut game, "s1", "t0");
    scout_one(&mut game, "s2", "t0");
    {
        let set = &mut game.scouting_dossier.observations[0];
        for (reading, ceiling) in set.observations.iter_mut().zip([60.0_f32, 98.0]) {
            reading.ability = 62.0;
            reading.potential = Some(ceiling);
            reading.potential_sigma = Some(4.0);
        }
    }
    // The report still carries the ranges of the readings as they were: nothing is claimed about
    // ranges the readings no longer produce, and the screen says it was not assessed.
    assert_eq!(game.scouting_dossier.readings_disagree("t0"), None);
    let stale = targets_view(&game, &["t0".to_string()]);
    let stale = stale[0].report.as_ref().expect("a report");
    assert!(stale.disagreement_not_assessed);
    assert!(!stale.readings_disagree && !stale.potential_readings_disagree);

    let ranges = ofm_core::scouting_observation::ranges_of(
        &game.scouting_dossier.observations[0].observations,
    )
    .unwrap();
    game.scouting_dossier.reports[0].ability = ranges.ability;
    game.scouting_dossier.reports[0].potential = ranges.potential;
    assert_eq!(
        game.scouting_dossier.readings_disagree("t0"),
        Some((false, true))
    );

    let view = targets_view(&game, &["t0".to_string()]);
    let report = view[0].report.as_ref().expect("a report");
    assert!(!report.disagreement_not_assessed);
    assert!(!report.readings_disagree, "the ability was not disputed");
    assert!(report.potential_readings_disagree, "the ceiling was");
}

/// Given a scout's estimate that is wrong
/// Then it is wrong the same way every time the game is loaded or the day is replayed: a surprise is
///      found by playing the player, not by re-rolling the report.
#[test]
fn a_wrong_estimate_stays_wrong_until_someone_looks_again() {
    let build = || {
        let mut game = game_with(vec![scout("s1", 40, 40)], 6);
        scout_everyone(&mut game, "s1", 6);
        game
    };
    let (a, b) = (build(), build());
    assert_eq!(
        serde_json::to_string(&a.scouting_dossier).unwrap(),
        serde_json::to_string(&b.scouting_dossier).unwrap()
    );
    let reloaded: ofm_core::scouting_dossier::ScoutingDossier =
        serde_json::from_str(&serde_json::to_string(&a.scouting_dossier).unwrap()).unwrap();
    assert_eq!(reloaded, a.scouting_dossier);
}
