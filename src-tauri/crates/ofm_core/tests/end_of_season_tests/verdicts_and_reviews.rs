//! What the rollover tells the manager and keeps of the season: the board's verdicts, reputation,
//! retirees, the one rollover sequence and the season review.

use super::*;

// ---------------------------------------------------------------------------
// process_end_of_season — board message variations
// ---------------------------------------------------------------------------

#[test]
fn champion_gets_congratulatory_message() {
    let mut game = make_completed_season_game();
    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_end_1")
        .unwrap();
    assert_eq!(msg.body, "");
    assert_eq!(
        msg.body_key.as_deref(),
        Some("be.msg.seasonReview.body.champion")
    );
}

#[test]
fn mid_table_gets_appropriate_message() {
    let mut game = make_completed_season_game();
    // Make a 4-team league where team1 finishes 3rd (mid-table for total_teams=4)
    let team3 = make_team("team3", "Third FC");
    let team4 = make_team("team4", "Fourth FC");
    game.teams.push(team3);
    game.teams.push(team4);

    if let Some(league) = &mut game.league {
        league.standings = vec![
            make_standing("team2", 6, 0, 0, 12, 2),
            make_standing("team3", 4, 0, 2, 8, 5),
            make_standing("team1", 2, 0, 4, 4, 8), // user team 3rd of 4
            make_standing("team4", 0, 0, 6, 2, 12),
        ];
    }

    let summary = process_end_of_season(&mut game);
    // 3rd out of 4 → user_position=3, total_teams=4, 3 <= 4/2=2 is false, so it's "below mid"
    // Actually 3 <= 4/2=2 → false → goes to else branch (disappointing)
    assert_eq!(summary.user_position, 3);
}

#[test]
fn bottom_half_gets_concerned_message() {
    let mut game = make_completed_season_game();
    // Add enough teams so that finishing last (10th of 10) triggers the disappointed branch
    // (user_position > 4 AND user_position > total_teams / 2)
    for i in 3..=10 {
        let tid = format!("team{}", i);
        game.teams.push(make_team(&tid, &format!("Team{} FC", i)));
    }
    if let Some(league) = &mut game.league {
        let mut standings = Vec::new();
        for i in 2..=10 {
            standings.push(make_standing(&format!("team{}", i), 10, 2, 6, 20, 15));
        }
        // team1 (user) finishes dead last
        standings.push(make_standing("team1", 0, 0, 18, 2, 40));
        league.standings = standings;
    }

    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_end_1")
        .unwrap();
    assert_eq!(msg.body, "");
    assert_eq!(
        msg.body_key.as_deref(),
        Some("be.msg.seasonReview.body.lowerHalf")
    );
}

// ---------------------------------------------------------------------------
// process_end_of_season — no league edge case
// ---------------------------------------------------------------------------

#[test]
fn no_league_returns_default_summary() {
    let date = Utc.with_ymd_and_hms(2026, 5, 20, 12, 0, 0).unwrap();
    let clock = GameClock::new(date);
    let mut manager = Manager::new(
        "mgr1".to_string(),
        "Test".to_string(),
        "Manager".to_string(),
        "1980-01-01".to_string(),
        "England".to_string(),
    );
    manager.hire("team1".to_string());

    let mut game = Game::new(clock, manager, vec![], vec![], vec![], vec![]);
    // No league set
    let summary = process_end_of_season(&mut game);
    assert_eq!(summary.season, 0);
    assert!(summary.league_name.is_empty());
}

// ---------------------------------------------------------------------------
// process_end_of_season — satisfaction adjustment
// ---------------------------------------------------------------------------

#[test]
fn satisfaction_unchanged_when_the_board_set_no_objectives() {
    let mut game = make_completed_season_game();
    let initial_sat = game.manager.satisfaction;
    process_end_of_season(&mut game);
    // Nothing was asked, so nothing is judged.
    assert_eq!(game.manager.satisfaction, initial_sat);
}

/// The test above only ever proved that zero objectives change nothing, which
/// stays true however the evaluation is written — replacing the whole
/// calculation with a constant zero left it green. These two do the judging.
#[test]
fn meeting_the_board_objective_raises_satisfaction() {
    let mut game = make_completed_season_game();
    // Objectives are marked met as the season runs; the rollover only counts
    // them. team1 won its league, so this one came in.
    game.board_objectives.push(BoardObjective {
        id: "obj1".to_string(),
        objective_type: ObjectiveType::LeaguePosition,
        description: "Finish top 2".to_string(),
        target: 2,
        met: true,
    });
    let before = game.manager.satisfaction;

    process_end_of_season(&mut game);

    assert!(
        game.manager.satisfaction > before,
        "meeting the board's objective should please them: {before} -> {}",
        game.manager.satisfaction
    );
}

#[test]
fn missing_the_board_objective_lowers_satisfaction() {
    let mut game = make_completed_season_game();
    // team2 finished bottom, so the title the board asked for was not won.
    game.manager.hire("team2".to_string());
    game.board_objectives.push(BoardObjective {
        id: "obj1".to_string(),
        objective_type: ObjectiveType::LeaguePosition,
        description: "Win the league".to_string(),
        target: 1,
        met: false,
    });
    let before = game.manager.satisfaction;

    process_end_of_season(&mut game);

    assert!(
        game.manager.satisfaction < before,
        "team2 finished last and missed the objective: {before} -> {}",
        game.manager.satisfaction
    );
}

// ---------------------------------------------------------------------------
// process_end_of_season — team reputation updates
// ---------------------------------------------------------------------------

#[test]
fn low_reputation_champion_gains_reputation() {
    let mut game = make_completed_season_game();
    let team1 = game
        .teams
        .iter_mut()
        .find(|team| team.id == "team1")
        .unwrap();
    team1.reputation = 320;

    process_end_of_season(&mut game);

    let updated_team1 = game.teams.iter().find(|team| team.id == "team1").unwrap();
    assert!(
        updated_team1.reputation > 320,
        "Winning the league from a low starting reputation should raise the club's reputation"
    );
}

#[test]
fn high_reputation_bottom_side_loses_reputation() {
    let mut game = make_completed_season_game();

    for i in 3..=10 {
        let team_id = format!("team{}", i);
        game.teams
            .push(make_team(&team_id, &format!("Team{} FC", i)));
    }

    game.teams
        .iter_mut()
        .find(|team| team.id == "team1")
        .unwrap()
        .reputation = 860;

    if let Some(league) = &mut game.league {
        let mut standings = Vec::new();
        for i in 2..=10 {
            standings.push(make_standing(&format!("team{}", i), 10, 2, 6, 20, 15));
        }
        standings.push(make_standing("team1", 0, 0, 18, 2, 40));
        league.standings = standings;
    }

    process_end_of_season(&mut game);

    let updated_team1 = game.teams.iter().find(|team| team.id == "team1").unwrap();
    assert!(
        updated_team1.reputation < 860,
        "A high-reputation club collapsing to the bottom should lose reputation"
    );
}

// ---------------------------------------------------------------------------
// is_season_complete — season not started guard
// ---------------------------------------------------------------------------

#[test]
fn season_not_complete_when_no_matches_played() {
    // Full schedule exists but all fixtures are still Scheduled (preseason state).
    // is_season_complete must return false — we must not trigger end-of-season
    // processing before the campaign has even begun.
    let mut game = make_completed_season_game();
    if let Some(league) = &mut game.league {
        for fixture in &mut league.fixtures {
            fixture.status = FixtureStatus::Scheduled;
            fixture.result = None;
        }
        for standing in &mut league.standings {
            *standing = StandingEntry::new(standing.team_id.clone());
        }
    }
    assert!(
        !is_season_complete(&game),
        "Season with no matches played must not be considered complete"
    );
}

// ---------------------------------------------------------------------------
// process_end_of_season — message dates
// ---------------------------------------------------------------------------

#[test]
fn season_end_messages_dated_on_last_fixture_date() {
    // make_completed_season_game() sets the clock to 2026-05-20 but both league
    // fixtures are dated 2025-06-01 (see make_completed_fixture).
    // End-of-season messages must be dated on the last completed fixture date
    // (2025-06-01), not on the clock date (2026-05-20).
    let mut game = make_completed_season_game();
    process_end_of_season(&mut game);

    let board_msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_end_1")
        .expect("season_end_1 message must be present");
    assert_eq!(
        board_msg.date, "2025-06-01",
        "Board review must be dated on the last fixture date, not the clock date"
    );

    let payout_msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_payout_1")
        .expect("season_payout_1 message must be present");
    assert_eq!(
        payout_msg.date, "2025-06-01",
        "Prize money message must be dated on the last fixture date"
    );

    let schedule_msg = game
        .messages
        .iter()
        .find(|m| m.id == "new_season_2")
        .expect("new_season_2 message must be present");
    assert_eq!(
        schedule_msg.date, "2025-06-01",
        "New season schedule message must be dated on the last fixture date"
    );
}

// ---------------------------------------------------------------------------
// process_end_of_season — i18n on end-of-season messages
// ---------------------------------------------------------------------------

#[test]
fn season_end_board_message_has_i18n_keys() {
    let mut game = make_completed_season_game();
    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_end_1")
        .expect("season_end_1 message must be present");

    assert_eq!(
        msg.subject_key.as_deref(),
        Some("be.msg.seasonReview.subject"),
        "Board review subject must have i18n key"
    );
    assert!(
        msg.body_key.is_some(),
        "Board review body must have an i18n key"
    );
    assert!(
        msg.body_key
            .as_deref()
            .unwrap_or("")
            .starts_with("be.msg.seasonReview.body."),
        "Board review body key must be under be.msg.seasonReview.body, got: {:?}",
        msg.body_key
    );
    assert!(
        msg.i18n_params.contains_key("season"),
        "Board review i18n params must contain 'season'"
    );
    assert!(
        msg.i18n_params.contains_key("team"),
        "Board review i18n params must contain 'team'"
    );
    assert!(
        msg.i18n_params.contains_key("points"),
        "Board review i18n params must contain 'points'"
    );
}

#[test]
fn season_end_board_message_has_sender_i18n() {
    let mut game = make_completed_season_game();
    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_end_1")
        .expect("season_end_1 message must be present");

    assert_eq!(
        msg.sender_key.as_deref(),
        Some("be.sender.boardOfDirectors"),
        "Board review sender must have i18n key"
    );
    assert_eq!(
        msg.sender_role_key.as_deref(),
        Some("be.role.chairman"),
        "Board review sender role must have i18n key"
    );
    assert_eq!(msg.sender, "");
    assert_eq!(msg.sender_role, "");
}

#[test]
fn season_end_new_schedule_message_has_i18n_keys() {
    let mut game = make_completed_season_game();
    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "new_season_2")
        .expect("new_season_2 message must be present");

    assert_eq!(
        msg.subject_key.as_deref(),
        Some("be.msg.newSeasonSchedule.subject"),
        "New season schedule subject must have i18n key"
    );
    assert_eq!(
        msg.body_key.as_deref(),
        Some("be.msg.newSeasonSchedule.body"),
        "New season schedule body must have i18n key"
    );
    assert_eq!(
        msg.sender_key.as_deref(),
        Some("be.sender.leagueOffice"),
        "New season schedule sender must have i18n key"
    );
    assert_eq!(
        msg.sender_role_key.as_deref(),
        Some("be.role.competitionSecretary"),
        "New season schedule sender role must have i18n key"
    );
    assert!(
        msg.i18n_params.contains_key("season"),
        "New season schedule i18n params must contain 'season'"
    );
    assert_eq!(msg.body, "");
    assert_eq!(msg.sender, "");
    assert_eq!(msg.sender_role, "");
}

#[test]
fn season_end_payout_message_has_i18n_keys() {
    let mut game = make_completed_season_game();
    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_payout_1")
        .expect("season_payout_1 message must be present");

    assert_eq!(msg.subject, "");
    assert_eq!(msg.body, "");
    assert_eq!(msg.sender, "");
    assert_eq!(msg.sender_role, "");
    assert_eq!(
        msg.subject_key.as_deref(),
        Some("be.msg.seasonPayout.subject")
    );
    assert_eq!(msg.body_key.as_deref(), Some("be.msg.seasonPayout.body"));
    assert_eq!(
        msg.sender_key.as_deref(),
        Some("be.sender.boardOfDirectors")
    );
    assert_eq!(msg.sender_role_key.as_deref(), Some("be.role.chairman"));
    assert_eq!(msg.i18n_params.get("season"), Some(&"1".to_string()));
    assert_eq!(msg.i18n_params.get("position"), Some(&"1".to_string()));
}

#[test]
fn season_end_board_message_top_four_uses_correct_body_key() {
    let mut game = make_completed_season_game();
    // Make team1 finish 2nd (top-4 branch)
    if let Some(league) = &mut game.league {
        league.standings = vec![
            make_standing("team2", 2, 0, 0, 3, 1),
            make_standing("team1", 0, 0, 2, 1, 3),
        ];
    }
    process_end_of_season(&mut game);

    let msg = game
        .messages
        .iter()
        .find(|m| m.id == "season_end_1")
        .unwrap();
    assert_eq!(
        msg.body_key.as_deref(),
        Some("be.msg.seasonReview.body.topFour"),
        "2nd-place finish should use topFour body key"
    );
    assert!(
        msg.i18n_params.contains_key("position"),
        "topFour key must include position param"
    );
    assert!(
        msg.i18n_params.contains_key("suffix"),
        "topFour key must include suffix param"
    );
}

// ---------------------------------------------------------------------------
// Retiree conversion and pool replenishment
// ---------------------------------------------------------------------------

fn make_retired_player(id: &str) -> domain::player::Player {
    use domain::player::{CareerEntry, PlayerAttributes, Position};
    let attrs = PlayerAttributes {
        pace: 55,
        stamina: 55,
        strength: 55,
        agility: 55,
        passing: 70,
        shooting: 60,
        tackling: 65,
        dribbling: 60,
        defending: 65,
        positioning: 72,
        vision: 74,
        decisions: 70,
        composure: 65,
        aggression: 50,
        teamwork: 68,
        leadership: 60,
        handling: 20,
        reflexes: 20,
        aerial: 55,
    };
    let mut p = domain::player::Player::new(
        id.to_string(),
        format!("{} Ret", id),
        format!("Full {}", id),
        "1988-01-01".to_string(),
        "ENG".to_string(),
        Position::Midfielder,
        attrs,
    );
    p.team_id = None;
    p.retired = true;
    p.career.push(CareerEntry {
        season: 1,
        team_id: "team1".to_string(),
        team_name: "Test FC".to_string(),
        appearances: 30,
        goals: 5,
        assists: 8,
        synthetic: false,
    });
    p
}

#[test]
fn retired_player_creates_manager_candidate_with_deterministic_id() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("retiree1"));

    process_end_of_season(&mut game);

    let mgr_id = "mgr_retired_retiree1";
    assert!(
        game.managers.iter().any(|m| m.id == mgr_id),
        "unemployed manager with id '{}' should exist after season end",
        mgr_id
    );
}

#[test]
fn retired_player_creates_scout_candidate_with_deterministic_id() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("retiree2"));

    process_end_of_season(&mut game);

    let scout_id = "staff_retired_scout_retiree2";
    assert!(
        game.staff.iter().any(|s| s.id == scout_id
            && matches!(s.role, domain::staff::StaffRole::Scout)
            && s.team_id.is_none()),
        "unattached scout '{}' should exist after season end",
        scout_id
    );
}

#[test]
fn retiree_conversion_is_idempotent() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("idem1"));

    process_end_of_season(&mut game);
    // Build a fresh completed-season state and re-trigger (simulates second season)
    // Manually reset enough state so process_end_of_season can run again
    if let Some(league) = &mut game.league {
        // Mark new season fixtures as completed for the guard check
        for f in league.fixtures.iter_mut() {
            f.status = domain::league::FixtureStatus::Completed;
            f.result = Some(domain::league::MatchResult {
                home_goals: 1,
                away_goals: 0,
                home_scorers: vec![],
                away_scorers: vec![],
                report: None,
                home_penalties: None,
                away_penalties: None,
            });
        }
    }
    process_end_of_season(&mut game);

    let mgr_count = game
        .managers
        .iter()
        .filter(|m| m.id == "mgr_retired_idem1")
        .count();
    assert_eq!(
        mgr_count, 1,
        "duplicate manager must not be created on second call"
    );

    let scout_count = game
        .staff
        .iter()
        .filter(|s| s.id == "staff_retired_scout_idem1")
        .count();
    assert_eq!(
        scout_count, 1,
        "duplicate scout must not be created on second call"
    );
}

/// Given one player who retired this season and one archived seasons ago, both with careers,
/// When the season ends
/// Then only this season's retiree becomes a manager and a scout candidate.
#[test]
fn only_this_seasons_retirees_become_candidates() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("recent"));
    let long_ago = make_retired_player("longago");
    game.retired_players
        .push(domain::retired_player::RetiredPlayer::from_player(
            &long_ago,
            "2001-06-30",
            2001,
        ));

    process_end_of_season(&mut game);

    assert!(game.managers.iter().any(|m| m.id == "mgr_retired_recent"));
    assert!(
        game.staff
            .iter()
            .any(|s| s.id == "staff_retired_scout_recent")
    );
    assert!(game.managers.iter().all(|m| m.id != "mgr_retired_longago"));
    assert!(
        game.staff
            .iter()
            .all(|s| s.id != "staff_retired_scout_longago")
    );
}

/// Given a retired player whose manager conversion has since retired into the archive
/// When the season ends again
/// Then the conversion does not create the manager a second time.
#[test]
fn an_archived_retiree_manager_is_not_converted_again() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("archived1"));
    let mut archived = domain::manager::Manager::new(
        "mgr_retired_archived1".to_string(),
        "Old".to_string(),
        "Boss".to_string(),
        "1950-01-01".to_string(),
        "England".to_string(),
    );
    archived.reputation = 500;
    game.retired_managers.push(archived);

    process_end_of_season(&mut game);

    let records = game
        .retired_managers
        .iter()
        .filter(|m| m.id == "mgr_retired_archived1")
        .count();
    assert_eq!(records, 1, "the retiree was converted a second time");
    assert!(
        game.managers
            .iter()
            .all(|m| m.id != "mgr_retired_archived1")
    );
}

/// Given an unemployed manager past retirement age
/// When the season ends
/// Then he leaves the active pool for the archive, and the market is topped back up.
#[test]
fn an_unemployed_manager_past_retirement_age_leaves_the_pool_at_season_end() {
    let mut game = make_completed_season_game();
    let mut veteran = domain::manager::Manager::new(
        "veteran".to_string(),
        "Old".to_string(),
        "Boss".to_string(),
        "1900-01-01".to_string(),
        "England".to_string(),
    );
    veteran.reputation = 900;
    game.managers.push(veteran);

    process_end_of_season(&mut game);

    assert!(game.managers.iter().all(|m| m.id != "veteran"));
    assert!(game.retired_managers.iter().any(|m| m.id == "veteran"));
}

#[test]
fn retired_player_with_no_career_is_not_converted() {
    let mut game = make_completed_season_game();
    let mut p = make_retired_player("no_career");
    p.career.clear(); // ineligible
    game.players.push(p);

    process_end_of_season(&mut game);

    assert!(
        !game
            .managers
            .iter()
            .any(|m| m.id == "mgr_retired_no_career"),
        "players with no career entries must not become manager candidates"
    );
}

#[test]
fn manager_pool_is_topped_up_to_floor_after_season() {
    let mut game = make_completed_season_game();
    let team_count = game.teams.len(); // 2 teams → floor = 4

    process_end_of_season(&mut game);

    let user_mgr_id = game.manager.id.clone();
    let unemployed = game
        .managers
        .iter()
        .filter(|m| m.id != user_mgr_id && m.team_id.is_none())
        .count();
    assert!(
        unemployed >= team_count * 2,
        "unemployed manager pool ({}) should be >= floor ({})",
        unemployed,
        team_count * 2
    );
}

#[test]
fn scout_pool_is_topped_up_to_floor_after_season() {
    let mut game = make_completed_season_game();
    let team_count = game.teams.len(); // 2 teams → floor = 4

    process_end_of_season(&mut game);

    let unemployed_scouts = game
        .staff
        .iter()
        .filter(|s| s.team_id.is_none() && matches!(s.role, domain::staff::StaffRole::Scout))
        .count();
    assert!(
        unemployed_scouts >= team_count * 2,
        "unemployed scout pool ({}) should be >= floor ({})",
        unemployed_scouts,
        team_count * 2
    );
}

#[test]
fn retiree_manager_reputation_is_derived_from_ovr_and_career() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("ovr_test"));

    process_end_of_season(&mut game);

    let mgr = game
        .managers
        .iter()
        .find(|m| m.id == "mgr_retired_ovr_test")
        .expect("manager should exist");
    assert!(mgr.reputation >= 200, "reputation should be >= 200");
    assert!(mgr.reputation <= 900, "reputation should be <= 900");
    assert_eq!(mgr.satisfaction, 50);
    assert_eq!(mgr.fan_approval, 50);
}

#[test]
fn retiree_scout_judging_attributes_derived_from_player_attrs() {
    let mut game = make_completed_season_game();
    game.players.push(make_retired_player("attr_test"));

    process_end_of_season(&mut game);

    let scout = game
        .staff
        .iter()
        .find(|s| s.id == "staff_retired_scout_attr_test")
        .expect("scout should exist");
    // The scout is built from the attributes the player retired with, which a last season of
    // ageing has already moved, so the expectation is read off the archived player.
    let retired = game
        .retired_players
        .iter()
        .find(|record| record.id == "attr_test")
        .expect("the player retired into the archive")
        .to_player();
    let (vision, decisions) = (
        u16::from(retired.attributes.vision),
        u16::from(retired.attributes.decisions),
    );
    let (positioning, teamwork) = (
        u16::from(retired.attributes.positioning),
        u16::from(retired.attributes.teamwork),
    );
    assert_eq!(
        u16::from(scout.attributes.judging_ability),
        (vision + decisions) / 2
    );
    assert_eq!(
        u16::from(scout.attributes.judging_potential),
        (positioning + teamwork) / 2
    );
}

#[test]
fn process_end_of_season_refreshes_transfer_budget_from_finance() {
    let mut game = make_completed_season_game();
    // Simulate a season where the user emptied their transfer envelope and
    // another club still has an unspent chunk. Both should be reset to a
    // fresh envelope sized to post-prize finance — the "unspent chunk" is
    // deliberately blown away to match the real-football convention of a
    // new board grant each season.
    let team1_idx = game.teams.iter().position(|t| t.id == "team1").unwrap();
    game.teams[team1_idx].finance = 10_000_000;
    game.teams[team1_idx].transfer_budget = 0;
    let team2_idx = game.teams.iter().position(|t| t.id == "team2").unwrap();
    game.teams[team2_idx].finance = 2_000_000;
    game.teams[team2_idx].transfer_budget = 750_000;

    process_end_of_season(&mut game);

    // Formula matches worldgen (generator/mod.rs:543): 15% of finance.
    // We assert the invariant against post-prize finance so the test stays
    // valid regardless of how much prize money each team receives.
    let team1 = game.teams.iter().find(|t| t.id == "team1").unwrap();
    let team2 = game.teams.iter().find(|t| t.id == "team2").unwrap();
    assert_eq!(team1.transfer_budget, (team1.finance as f64 * 0.15) as i64);
    assert_eq!(team2.transfer_budget, (team2.finance as f64 * 0.15) as i64);
    // Team1 went in with an empty envelope; the refill must have run.
    assert!(team1.transfer_budget > 0);
}

// ---------------------------------------------------------------------------
// advance_to_next_season: the one rollover sequence
// ---------------------------------------------------------------------------

/// The command a player triggers and the season harness both roll a season over
/// with this function, so the order they get is the same order by construction.
/// It used to be inline in the Tauri command, which left the harness to copy it.
#[test]
fn advancing_refuses_a_season_that_is_not_complete_and_touches_nothing() {
    let mut game = make_completed_season_game();
    let league = game.league.as_mut().unwrap();
    league.fixtures[1].status = FixtureStatus::Scheduled;
    league.fixtures[1].result = None;
    assert!(
        !is_season_complete(&game),
        "the precondition: an unplayed fixture holds the season open"
    );
    let satisfaction = game.manager.satisfaction;

    let refusal = advance_to_next_season(&mut game).expect_err("an unfinished season must refuse");

    assert_eq!(refusal, "be.error.seasonNotComplete");
    assert!(
        game.competitions.is_empty(),
        "a refused rollover must not promote the legacy league into competitions"
    );
    assert_eq!(game.league.as_ref().unwrap().season, 1);
    assert_eq!(game.manager.satisfaction, satisfaction);
}

#[test]
fn advancing_a_complete_season_rolls_it_over_and_returns_the_summary() {
    let mut game = make_completed_season_game();
    assert!(is_season_complete(&game));

    let summary = advance_to_next_season(&mut game).expect("a finished season advances");

    assert_eq!(
        summary.season, 1,
        "the summary describes the season just ended"
    );
    assert_eq!(summary.champion_id, "team1");
    let regenerated = game
        .competitions
        .first()
        .expect("the legacy league is promoted into competitions by the rollover");
    assert!(
        regenerated.season > summary.season,
        "the competition moves past the season that just ended, got {}",
        regenerated.season
    );
    assert!(
        regenerated.standings.iter().all(|row| row.played == 0),
        "and starts the new season on a fresh table"
    );
    assert!(
        game.manager.team_id.is_some(),
        "a manager with a healthy board keeps the job"
    );
}

/// Given a finished season (on the 20th, not the 1st, so the monthly sweep cannot be the cause)
///       with read mail from over a year ago, read mail from last week, and unread old mail
/// When the season is rolled over
/// Then the rollover itself archives the old read mail, and leaves the rest in the inbox.
#[test]
fn rolling_a_season_over_archives_old_read_mail() {
    let mut game = make_completed_season_game();
    let mail = |id: &str, date: &str, read: bool| {
        let mut message = domain::message::InboxMessage::new(
            id.to_string(),
            "Subject".to_string(),
            "Body".to_string(),
            "Board".to_string(),
            date.to_string(),
        );
        message.read = read;
        message
    };
    game.messages = vec![
        mail("old-read", "2025-01-01", true),
        mail("old-unread", "2025-01-01", false),
        mail("recent-read", "2026-05-13", true),
    ];

    advance_to_next_season(&mut game).expect("a finished season advances");

    let archived: Vec<&str> = game
        .archived_messages
        .iter()
        .map(|message| message.id.as_str())
        .collect();
    assert_eq!(archived, ["old-read"]);
    for kept in ["old-unread", "recent-read"] {
        assert!(
            game.messages.iter().any(|message| message.id == kept),
            "{kept}"
        );
    }
}

/// Given a finished season rolled over once, when advancing is asked for again,
/// then it is refused and no second youth intake is taken. The intake keeps no
/// marker of its own — like aging, it runs inside the one rollover, and the
/// rollover's completeness check is what makes it once a season.
#[test]
fn a_season_takes_one_youth_intake_however_often_advancing_is_asked_for() {
    let mut game = make_completed_season_game();
    let before = game.players.len();

    advance_to_next_season(&mut game).expect("a finished season advances");
    let after_one = game.players.len();
    assert!(
        after_one > before,
        "the rollover takes the season's youth intake"
    );

    assert!(advance_to_next_season(&mut game).is_err());
    assert_eq!(
        game.players.len(),
        after_one,
        "a second advance took a second intake"
    );
}

/// The rollover itself is what sacks this manager: they are safe at satisfaction
/// 20 going in, and the board's failed objective takes 15 off on the way out,
/// leaving 5 on a standing warning. Checking *before* the rollover would keep
/// them, so this fails if the two steps are ever run in the other order.
#[test]
fn advancing_runs_the_firing_check_after_the_rollover() {
    let mut game = make_completed_season_game();
    game.manager.satisfaction = 20;
    game.manager.warning_stage = 1;
    game.board_objectives.push(BoardObjective {
        id: "obj1".to_string(),
        objective_type: ObjectiveType::LeaguePosition,
        description: "Finish top 1".to_string(),
        target: 1,
        met: false,
    });

    advance_to_next_season(&mut game).expect("a finished season advances");

    assert!(
        game.manager.team_id.is_none(),
        "a manager the rollover pushes past the threshold is sacked by it, not a day later"
    );
}

// ---------------------------------------------------------------------------
// The season review
// ---------------------------------------------------------------------------

/// Given a completed season
/// When the season is rolled over
/// Then one review exists for the club and season, with the table, the club's leaders read before the
///      statistics were reset, the biggest win, and it is sealed; and a second rollover attempt (the
///      season is no longer complete) changes nothing.
#[test]
fn a_rollover_writes_one_review_of_the_season_that_just_ended() {
    let mut game = make_completed_season_game();
    game.board_objectives.push(BoardObjective {
        id: "obj1".into(),
        description: String::new(),
        target: 3,
        objective_type: ObjectiveType::LeaguePosition,
        met: true,
    });
    // The leaders are the club's own, counted match by match by the one result path: the counters
    // on the player (30 appearances, 20 goals) are his season, not the club's, and are not read.
    for (fixture, goals) in [("f1", 2), ("f2", 1)] {
        let line = engine::PlayerMatchStats {
            minutes_played: 90,
            goals,
            assists: 1,
            rating: 7.5,
            ..Default::default()
        };
        let mut report = engine::MatchReport::from_events(vec![], 1, 1, 90);
        report.player_stats.insert("p1".into(), line);
        ofm_core::career_memory::observe_match(&mut game, fixture, &report);
    }
    advance_to_next_season(&mut game).expect("the season is complete");
    let review = game.season_reviews.find("team1", 1).expect("a review");
    assert!(review.sealed);
    // Named as the objectives screen names it, so one translation key words it everywhere.
    assert_eq!(review.objectives[0].objective_type, "LeaguePosition");
    let league = review.league.as_ref().expect("the league line");
    assert_eq!((league.position, league.points, league.won), (1, 6, 2));
    assert_eq!((league.goals_for, league.goals_against), (3, 1));
    assert_eq!(league.champion_id, "team1");
    let scorer = review.top_scorer.as_ref().expect("a top scorer");
    assert_eq!((scorer.player_id.as_str(), scorer.value as u32), ("p1", 3));
    assert_eq!(review.assist_leader.as_ref().unwrap().value as u32, 2);
    assert_eq!(review.leader_matches, 2);
    // Two rated matches are not a season of them.
    assert!(review.best_rated.is_none());
    let win = review.largest_win.as_ref().expect("a biggest win");
    assert_eq!(
        (win.fixture_id.as_str(), win.goals_for, win.goals_against),
        ("f1", 2, 1)
    );
    // His statistics were reset by the rollover; the review kept the season's own.
    assert_eq!(game.players[0].stats.goals, 0);
    let again = advance_to_next_season(&mut game);
    assert!(again.is_err());
    assert_eq!(game.season_reviews.reviews.len(), 1);
}

/// Given a completed season
/// When the review is captured (and nothing else happens)
/// Then nothing in the game but the reviews changed: the review is observation, not a side effect on
///      prizes, finances, rosters or results.
#[test]
fn capturing_a_review_changes_nothing_but_the_reviews() {
    let game = make_completed_season_game();
    let mut with = game.clone();
    let summary = ofm_core::end_of_season::EndOfSeasonSummary {
        season: 1,
        user_position: 1,
        total_teams: 2,
        ..Default::default()
    };
    ofm_core::season_review::capture(&mut with, &summary, "league1");
    assert_eq!(with.season_reviews.reviews.len(), 1);
    let mut stripped = with.clone();
    stripped.season_reviews = Default::default();
    assert_eq!(
        serde_json::to_string(&stripped).unwrap(),
        serde_json::to_string(&game).unwrap()
    );
}

/// Given a manager who took charge of the club part-way through the season
/// Then the review says the tenure is partial and from when, so the club's season is never
///      presented as all his.
#[test]
fn a_manager_who_joined_mid_season_gets_a_scoped_review() {
    let mut game = make_completed_season_game();
    game.season_context.season_start = Some("2025-08-01".into());
    game.manager
        .career_history
        .push(domain::manager::ManagerCareerEntry {
            origin: domain::record_origin::RecordOrigin::Recorded,
            team_id: "team1".into(),
            team_name: "Test FC".into(),
            start_date: "2026-01-10".into(),
            end_date: None,
            matches: 0,
            wins: 0,
            draws: 0,
            losses: 0,
            best_league_position: None,
        });
    advance_to_next_season(&mut game).unwrap();
    let review = game.season_reviews.find("team1", 1).unwrap();
    assert!(review.partial_tenure);
    assert_eq!(review.manager_from.as_deref(), Some("2026-01-10"));
}

/// Given a game that never kept a career memory or development readings
/// Then the review names what it could not establish instead of inventing it.
#[test]
fn a_review_names_the_parts_it_could_not_establish() {
    let mut game = make_completed_season_game();
    advance_to_next_season(&mut game).unwrap();
    let review = game.season_reviews.find("team1", 1).unwrap();
    for part in [
        "academyBreakthrough",
        "mostImproved",
        "transfers",
        "leaders",
    ] {
        assert!(
            review.unavailable.iter().any(|u| u == part),
            "{part}: {:?}",
            review.unavailable
        );
    }
    assert!(review.academy_breakthrough.is_none() && review.most_improved.is_none());
    assert!(review.transfers.is_none());
}

/// Given a club that has been reviewed before
/// Then the new review carries the previous season's position and points for comparison.
#[test]
fn a_review_is_compared_with_the_previous_one_of_the_same_club() {
    let mut game = make_completed_season_game();
    game.season_reviews
        .record(domain::season_review::SeasonReview {
            season: 0,
            club_id: "team1".into(),
            league: Some(domain::season_review::LeagueResult {
                position: 4,
                points: 51,
                goals_for: 40,
                goals_against: 38,
                ..Default::default()
            }),
            ..Default::default()
        });
    advance_to_next_season(&mut game).unwrap();
    let previous = game
        .season_reviews
        .find("team1", 1)
        .unwrap()
        .previous
        .clone()
        .unwrap();
    assert_eq!(
        (previous.season, previous.position, previous.points),
        (0, 4, 51)
    );
}

/// Given a club whose game kept a career memory, development readings and the players' movement
///       ledgers through the season
/// When the season is rolled over
/// Then the review carries the season's milestones with the people's names, the academy
///      breakthrough, the most improved player from the club's own readings, and the registered moves
///      in and out with their fees, and nets only the permanent ones.
#[test]
fn a_review_gathers_what_the_game_kept_through_the_season() {
    use domain::career_memory::{DatePrecision, Milestone, MilestoneKind, SubjectKind};
    use domain::development_history::{DevelopmentSample, SampleKind};
    use domain::player::{PlayerMovementEntry, PlayerMovementKind};
    let sample = |date: &str, ovr: u8| DevelopmentSample {
        date: date.into(),
        kind: SampleKind::Monthly,
        club_id: "team1".into(),
        on_loan: false,
        youth: true,
        ovr,
        technical: ovr,
        mental: ovr,
        physical: ovr,
        attributes: vec![ovr; 19],
        season_minutes: 0,
        season_appearances: 0,
        season_injured_days: 0,
        market_value: 1,
        assessed_ceiling: None,
    };
    let mut game = make_completed_season_game();
    game.season_context.season_start = Some("2025-08-01".into());
    game.career_memory.tracking_since = "2025-08-01".into();
    game.career_memory.record(Milestone {
        key: "player:p1:promoted:team1".into(),
        subject: SubjectKind::Player,
        subject_id: "p1".into(),
        kind: MilestoneKind::FirstTeamPromotion,
        season: 1,
        date: "2025-09-02".into(),
        precision: DatePrecision::Observed,
        club_id: "team1".into(),
        competition_id: String::new(),
        fixture_id: String::new(),
        value: 0,
        detail: String::new(),
        announced: true,
    });
    game.development.tracking_since = "2025-08-01".into();
    game.development.record("p1", sample("2025-09-01", 55));
    game.development.record("p1", sample("2026-05-01", 63));
    {
        let p1 = game.players.iter_mut().find(|p| p.id == "p1").unwrap();
        p1.record_movement(PlayerMovementEntry {
            from_team_id: Some("team2".into()),
            to_team_id: Some("team1".into()),
            fee: Some(4_000_000),
            ..PlayerMovementEntry::new("2025-09-02", PlayerMovementKind::PermanentTransfer)
        })
        .unwrap();
    }
    {
        let p2 = game.players.iter_mut().find(|p| p.id == "p2").unwrap();
        p2.record_movement(PlayerMovementEntry {
            from_team_id: Some("team1".into()),
            to_team_id: Some("team2".into()),
            fee: Some(9_000_000),
            ..PlayerMovementEntry::new("2026-01-15", PlayerMovementKind::PermanentTransfer)
        })
        .unwrap();
    }
    advance_to_next_season(&mut game).unwrap();
    let review = game.season_reviews.find("team1", 1).unwrap();
    let line = review
        .milestones
        .first()
        .expect("a milestone of the season");
    assert_eq!(
        (line.kind.as_str(), line.subject_name.as_str()),
        ("firstTeamPromotion", "Star")
    );
    assert_eq!(review.squad.promoted_from_academy, 1);
    assert!(
        review.unavailable.is_empty() || !review.unavailable.iter().any(|u| u == "mostImproved")
    );
    let improved = review.most_improved.as_ref().expect("most improved");
    assert_eq!(
        (improved.player_id.as_str(), improved.value as i32),
        ("p1", 8)
    );
    let moves = review.transfers.as_ref().expect("transfers");
    assert_eq!((moves.arrivals.len(), moves.departures.len()), (1, 1));
    assert_eq!(moves.net_fees_received, 9_000_000 - 4_000_000);
}
