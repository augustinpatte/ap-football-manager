//! Career continuity in the imported FM24 world: a manager at a club no domestic league lists
//! (AFC Ajax, `fm-c-585`, whose country has no league in the world), unemployment, and a
//! legitimate change of club, each played through the production day and rollover.
//!
//! The world is the player's own file (`APFM_WORLD_JSON`) and is never in the repository, so each
//! test returns at once without it. Run them with
//! `APFM_WORLD_JSON=<file> cargo test --release -p season-harness --test career_continuity`.

use std::collections::BTreeMap;

use db::save_manager::SaveManager;
use domain::league::CompetitionType;
use domain::stats::StatsState;
use domain::team::FinancialTransactionKind;
use ofm_core::end_of_season::{self, EndOfSeasonSummary};
use ofm_core::game::Game;
use ofm_core::job_offers::{self, JobApplicationResult};
use season_harness::driver::{RunOptions, SeasonObserver, play_day, roll_season_over};
use season_harness::fingerprint::{fingerprint, first_difference};
use season_harness::fm24::{build_fm24_career, strand_manager_at, world_path_from_env};

const AJAX: &str = "fm-c-585";
const MAX_DAYS: u32 = 460;

#[derive(Default)]
struct Rollovers {
    summaries: Vec<(EndOfSeasonSummary, Option<String>, String)>,
    /// The World Cup competitions in the world at each rollover, before it ran.
    world_cup: Vec<Vec<String>>,
}

impl SeasonObserver for Rollovers {
    fn on_before_rollover(&mut self, game: &Game, _season: u32) {
        self.world_cup.push(
            game.competitions
                .iter()
                .filter(|c| c.id.starts_with("world-cup"))
                .map(|c| {
                    format!(
                        "{}:{}",
                        c.id,
                        c.fixtures
                            .iter()
                            .filter(|f| f.status == domain::league::FixtureStatus::Scheduled)
                            .count()
                    )
                })
                .collect(),
        );
    }

    fn on_season_end(&mut self, game: &Game, summary: &EndOfSeasonSummary, _season: u32) {
        self.summaries.push((
            summary.clone(),
            game.manager.team_id.clone(),
            game.clock.current_date.format("%Y-%m-%d").to_string(),
        ));
    }
}

fn prize_entries(game: &Game) -> BTreeMap<String, usize> {
    game.teams
        .iter()
        .map(|team| {
            let entries = team
                .financial_ledger
                .iter()
                .filter(|t| matches!(t.kind, FinancialTransactionKind::PrizeMoney))
                .count();
            (team.id.clone(), entries)
        })
        .collect()
}

fn ladder_seasons(game: &Game) -> std::collections::BTreeSet<u32> {
    game.competitions
        .iter()
        .filter(|c| {
            c.kind == CompetitionType::League
                && c.scope == domain::league::CompetitionScope::Domestic
        })
        .map(|c| c.season)
        .collect()
}

/// One season through the production day, up to the point the rollover is offered.
fn play_until_complete(game: &mut Game, season: u32, observer: &mut Rollovers) -> u32 {
    let options = RunOptions::seasons(1);
    let mut day = 0;
    while !end_of_season::is_season_complete(game) {
        day += 1;
        assert!(
            day <= MAX_DAYS,
            "season {season} did not complete in {MAX_DAYS} days"
        );
        play_day(game, options, season, day, observer).expect("a day plays");
    }
    day
}

/// The same day as `advance_one_day`: the unemployed manager's way of passing time.
fn unemployed_day(game: &mut Game) {
    ofm_core::turn::process_day_with_capture(game, &mut |_| {});
}

/// Given a save that holds the manager at the club with no league (the Ajax run that never
///       ended its third season),
/// When five seasons are played through the production day and rollover,
/// Then every season ends within a year, season three included; each summary says there was no
///      division of the manager's own and carries no other league's table; the ladders stay on
///      one season; no club is paid twice for a season; and the manager is where they were.
#[test]
fn a_manager_stranded_at_a_club_without_a_league_plays_five_seasons() {
    let Some(path) = world_path_from_env() else {
        eprintln!("SKIPPED: APFM_WORLD_JSON is not set, so this test asserted nothing");
        return;
    };
    let mut game = build_fm24_career(&path, "fm-c-501", 7).expect("the career builds");
    strand_manager_at(&mut game, AJAX);
    let mut observer = Rollovers::default();
    let options = RunOptions::seasons(1);
    let mut dates = Vec::new();

    for season in 1..=5 {
        let before = prize_entries(&game);
        let started = game.clock.current_date.format("%Y-%m-%d").to_string();
        let days = play_until_complete(&mut game, season, &mut observer);
        assert_eq!(
            ladder_seasons(&game).len(),
            1,
            "ladders on different seasons in season {season}"
        );
        roll_season_over(&mut game, options, season, &mut observer).expect("the rollover");
        let after = prize_entries(&game);
        for (club, entries) in &after {
            assert!(
                entries - before.get(club).copied().unwrap_or(0) <= 1,
                "{club} was paid more than once for season {season}"
            );
        }
        dates.push((
            season,
            started,
            game.clock.current_date.format("%Y-%m-%d").to_string(),
            days,
        ));
    }

    eprintln!("seasons (number, started, rolled on, days): {dates:?}");
    let seasons: Vec<u32> = observer
        .summaries
        .iter()
        .map(|(s, _, _)| s.season)
        .collect();
    assert_eq!(
        seasons,
        (0..5).map(|i| seasons[0] + i).collect::<Vec<_>>(),
        "{seasons:?}"
    );
    for (summary, team, _) in &observer.summaries {
        assert!(summary.without_user_division);
        assert_eq!(summary.user_position, 0);
        assert!(summary.league_name.is_empty() && summary.champion_name.is_empty());
        assert!(summary.golden_boot_player.is_empty());
        assert_eq!(
            team.as_deref(),
            Some(AJAX),
            "the manager is never relocated"
        );
    }
    eprintln!(
        "world cup competitions before each rollover: {:?}",
        observer.world_cup
    );
    assert!(
        observer.world_cup.iter().any(|ids| ids
            .iter()
            .any(|id| id.starts_with("world-cup-qualifying-2030"))),
        "the World Cup qualifying cycle crossed a rollover"
    );
}

/// Given a manager stranded at the club with no league,
/// When they apply for jobs and take a playable club, then play two seasons there and reload,
/// Then the appointment is the existing one (history closed, not erased), the new club's division
///      is in scope, the seasons carry the manager's own table, and the reloaded game equals the
///      saved one.
#[test]
fn a_stranded_manager_changes_club_and_plays_on_with_their_own_table() {
    let Some(path) = world_path_from_env() else {
        eprintln!("SKIPPED: APFM_WORLD_JSON is not set, so this test asserted nothing");
        return;
    };
    let mut game = build_fm24_career(&path, "fm-c-501", 7).expect("the career builds");
    strand_manager_at(&mut game, AJAX);
    let history_before = game.manager.career_history.len();
    game.manager.reputation = 700;
    let reputation_before = game.manager.reputation;

    let jobs = job_offers::get_available_jobs(&game);
    assert!(!jobs.is_empty(), "a way out exists");
    assert!(jobs.iter().all(|job| job.team_id != AJAX));
    let mut hired = None;
    'days: for _ in 0..30 {
        for job in &jobs {
            if job_offers::apply_for_job(&mut game, &job.team_id) == JobApplicationResult::Hired {
                hired = Some(job.team_id.clone());
                break 'days;
            }
        }
        unemployed_day(&mut game);
    }
    let club = hired.expect("a playable club takes the manager");
    assert_eq!(game.manager.team_id.as_deref(), Some(club.as_str()));
    assert!(
        game.manager.career_history.len() > history_before,
        "the stay at Ajax is kept"
    );
    assert_eq!(
        game.manager.reputation, reputation_before,
        "reputation is not touched"
    );
    let league = ofm_core::club_playability::club_playability(&game, &club);
    let ofm_core::club_playability::ClubPlayability::Playable { league_id } = league else {
        panic!("hired at an unplayable club");
    };
    assert!(
        game.active_competition_ids.contains(&league_id),
        "the division is in scope"
    );

    let mut observer = Rollovers::default();
    let options = RunOptions::seasons(1);
    for season in 1..=2 {
        play_until_complete(&mut game, season, &mut observer);
        roll_season_over(&mut game, options, season, &mut observer).expect("the rollover");
    }
    for (summary, _, _) in &observer.summaries {
        assert!(
            !summary.without_user_division,
            "{} season {}",
            club, summary.season
        );
        assert!(
            (1..=24).contains(&summary.user_position),
            "position {}",
            summary.user_position
        );
    }

    let dir = tempfile::tempdir().expect("a directory");
    let mut manager = SaveManager::init(dir.path()).expect("a save manager");
    let id = manager
        .create_save_with_stats(&game, &StatsState::default(), "cc")
        .expect("the save");
    let twin = SaveManager::init(dir.path())
        .expect("a fresh manager")
        .load_game(&id)
        .expect("load");
    // Compared as sets of lines, as `fm24_reload` does it. A reload lists the inbox in its own
    // order and keeps one of two messages with the same id (this run is hired twice at the same
    // club on the same day: the build, then the way out of Ajax), and the squad-floor top-up
    // diagnostics are deliberately not persisted.
    let lines = |text: &str| -> std::collections::BTreeSet<String> {
        text.lines()
            .filter(|line| !line.starts_with("top_up "))
            .map(str::to_string)
            .collect()
    };
    let (left, right) = (fingerprint(&game), fingerprint(&twin));
    let (saved, reloaded) = (lines(&left), lines(&right));
    let only_saved: Vec<_> = saved.difference(&reloaded).collect();
    let only_reloaded: Vec<_> = reloaded.difference(&saved).collect();
    assert!(
        only_saved.is_empty() && only_reloaded.is_empty(),
        "reloaded game differs in content: saved only {only_saved:?}, reloaded only {only_reloaded:?} \
         (first as listed: {})",
        first_difference(&left, &right)
    );
}

/// Given a manager who has left their club (sacked or resigned) and is unemployed,
/// When two rollovers pass in the world through the daily turn,
/// Then the world rolls over each year on the ladder's season with no manager-attributed
///      summary, the manager's reputation and history are untouched, and they can then be hired.
#[test]
fn an_unemployed_manager_sees_the_world_roll_over_twice_and_can_be_hired() {
    let Some(path) = world_path_from_env() else {
        eprintln!("SKIPPED: APFM_WORLD_JSON is not set, so this test asserted nothing");
        return;
    };
    let mut game = build_fm24_career(&path, "fm-c-501", 7).expect("the career builds");
    let club = game.manager.team_id.clone().expect("employed");
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    game.manager.ensure_open_career_entry(&club, &club, &today);
    if let Some(team) = game.teams.iter_mut().find(|team| team.id == club) {
        team.manager_id = None;
    }
    game.manager.fire(&today);
    game.sync_user_manager_record();
    let (reputation, history) = (game.manager.reputation, game.manager.career_history.clone());

    let mut rollovers = Vec::new();
    for round in 1..=2 {
        let mut day = 0;
        while !end_of_season::is_season_complete(&game) {
            day += 1;
            assert!(day <= MAX_DAYS, "unemployed year {round} did not complete");
            unemployed_day(&mut game);
        }
        assert_eq!(ladder_seasons(&game).len(), 1);
        let summary = end_of_season::advance_to_next_season(&mut game).expect("rolls over");
        assert!(summary.without_user_division);
        rollovers.push((
            summary.season,
            day,
            game.clock.current_date.format("%Y-%m-%d").to_string(),
        ));
        assert!(game.manager.team_id.is_none());
    }
    eprintln!("unemployed rollovers (season, days, date): {rollovers:?}");
    assert_eq!(rollovers[1].0, rollovers[0].0 + 1);
    assert_eq!(game.manager.reputation, reputation);
    assert_eq!(game.manager.career_history.len(), history.len());

    let jobs = job_offers::get_available_jobs(&game);
    assert!(jobs.iter().all(|job| job.team_id != AJAX));
    let mut hired = false;
    'days: for _ in 0..30 {
        for job in &jobs {
            if job_offers::apply_for_job(&mut game, &job.team_id) == JobApplicationResult::Hired {
                hired = true;
                break 'days;
            }
        }
        unemployed_day(&mut game);
    }
    assert!(hired, "an unemployed manager can take a valid job");
}
