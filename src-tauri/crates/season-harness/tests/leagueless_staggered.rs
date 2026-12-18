//! A manager with no division of their own in a world whose ladders run on different calendars.
//!
//! The gate world has England (the manager's own country until they leave it), Portugal (an
//! August–May ladder that finishes in November) and Argentina (a split season, February and July
//! openers), beside an international qualifying table that never starts. The leagueless season ends
//! when every domestic ladder has played out. Daily country renewal is the manager's own countries'
//! business and stops for a manager with none, so the ladders are not staggered afresh by a renewal
//! while the manager waits. These tests play the realistic way in: a manager who is employed until a
//! mid-season day, so that some countries have already been renewed on their own calendars, and then
//! is dismissed or stranded.
//!
//! What must hold in every rollover: the season ends within a year and a half of play; no club is
//! paid twice for one season; every edition is archived once and the archived seasons of a
//! competition are consecutive; fixture ids stay unique; the manager keeps their record.

use std::collections::{BTreeMap, BTreeSet};

use domain::league::{CompetitionScope, CompetitionType};
use domain::team::FinancialTransactionKind;
use ofm_core::end_of_season::{self, EndOfSeasonSummary};
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, play_day};
use season_harness::fm24::strand_manager_at;
use season_harness::lifecycle::fixture_ids_unique;
use season_harness::worlds::WorldSpec;

const MAX_DAYS: u32 = 520;
const ROLLOVERS: u32 = 3;
const EMPLOYED_DAYS: u32 = 200;

struct Quiet;
impl SeasonObserver for Quiet {}

/// What one leagueless season looked like when it ended.
#[derive(Debug)]
struct Rollover {
    season: u32,
    days: u32,
    date: String,
    /// Each domestic ladder table's season and the date its last counted fixture was played.
    ladders: Vec<(String, u32, String)>,
    without_user_division: bool,
}

fn ladder_tables(game: &Game) -> impl Iterator<Item = &domain::league::League> {
    game.competitions.iter().filter(|c| {
        c.scope == CompetitionScope::Domestic
            && c.kind == CompetitionType::League
            && c.country_id.is_some()
    })
}

fn ladder_state(game: &Game) -> Vec<(String, u32, String)> {
    ladder_tables(game)
        .map(|c| {
            let last = c
                .fixtures
                .iter()
                .filter(|f| f.counts_for_league_standings())
                .filter(|f| f.status == domain::league::FixtureStatus::Completed)
                .map(|f| f.date.clone())
                .max()
                .unwrap_or_default();
            (c.id.clone(), c.season, last)
        })
        .collect()
}

/// A club that no domestic league lists, copied from an existing one.
fn add_leagueless_club(game: &mut Game) -> String {
    let mut club = game.teams[0].clone();
    club.id = "stranded-fc".to_string();
    club.name = "Stranded FC".to_string();
    club.manager_id = None;
    game.teams.push(club);
    "stranded-fc".to_string()
}

fn employed_for(game: &mut Game, days: u32) {
    let options = RunOptions::seasons(1);
    for day in 1..=days {
        play_day(game, options, 1, day, &mut Quiet).expect("an employed day plays");
    }
}

fn dismiss(game: &mut Game) {
    let club = game.manager.team_id.clone().expect("employed");
    let today = game.clock.current_date.format("%Y-%m-%d").to_string();
    game.manager.ensure_open_career_entry(&club, &club, &today);
    if let Some(team) = game.teams.iter_mut().find(|team| team.id == club) {
        team.manager_id = None;
    }
    game.manager.fire(&today);
    game.sync_user_manager_record();
}

fn leagueless_day(game: &mut Game) {
    ofm_core::turn::process_day_with_capture(game, &mut |_| {});
}

/// League tables that are not a country's domestic ladder: the international and continental ones
/// the leagueless fallback must not wait for.
fn non_ladder_tables(game: &Game) -> Vec<String> {
    game.competitions
        .iter()
        .filter(|c| c.rules.format == domain::league::CompetitionFormat::LeagueTable)
        .filter(|c| !(c.scope == CompetitionScope::Domestic && c.kind == CompetitionType::League))
        .map(|c| format!("{}:{:?}", c.id, c.scope))
        .collect()
}

fn play_leagueless_seasons(game: &mut Game, seasons: u32) -> Vec<Rollover> {
    let others = non_ladder_tables(game);
    assert!(
        others
            .iter()
            .any(|id| id.starts_with("world-cup-qualifying")),
        "the world must hold an international table that never starts, or this test proves nothing: {others:?}"
    );
    (0..seasons).map(|_| play_leagueless_season(game)).collect()
}

/// One leagueless season to its rollover, with no precondition on the world (the international
/// table that never starts is gone after the first rollover).
fn play_leagueless_season(game: &mut Game) -> Rollover {
    let mut days = 0;
    while !end_of_season::is_season_complete(game) {
        days += 1;
        assert!(
            days <= MAX_DAYS,
            "a leagueless season did not end in {MAX_DAYS} days; ladders: {:?}",
            ladder_state(game)
        );
        leagueless_day(game);
    }
    let ladders = ladder_state(game);
    let summary: EndOfSeasonSummary =
        end_of_season::advance_to_next_season(game).expect("the rollover runs");
    Rollover {
        season: summary.season,
        days,
        date: game.clock.current_date.format("%Y-%m-%d").to_string(),
        ladders,
        without_user_division: summary.without_user_division,
    }
}

/// Prize-money entries of one club for one season; a season paid twice shows as a count of two.
fn duplicate_payouts(game: &Game) -> Vec<String> {
    let mut findings = Vec::new();
    for team in &game.teams {
        let mut per_description: BTreeMap<&str, u32> = BTreeMap::new();
        for entry in team
            .financial_ledger
            .iter()
            .filter(|t| matches!(t.kind, FinancialTransactionKind::PrizeMoney))
        {
            *per_description
                .entry(entry.description.as_str())
                .or_default() += 1;
        }
        for (description, count) in per_description.into_iter().filter(|(_, n)| *n > 1) {
            findings.push(format!("{}: {count} payouts of {description}", team.id));
        }
    }
    findings
}

/// Every competition's archived editions are one per season and consecutive.
fn archive_findings(game: &Game) -> Vec<String> {
    let mut by_competition: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for edition in &game.edition_archive {
        by_competition
            .entry(edition.competition_id.as_str())
            .or_default()
            .push(edition.season);
    }
    let mut findings = Vec::new();
    for (competition, mut seasons) in by_competition {
        seasons.sort_unstable();
        let unique: BTreeSet<u32> = seasons.iter().copied().collect();
        if unique.len() != seasons.len() {
            findings.push(format!(
                "{competition}: a season is archived twice: {seasons:?}"
            ));
        }
        if seasons.windows(2).any(|pair| pair[1] > pair[0] + 1) {
            findings.push(format!("{competition}: archived seasons skip: {seasons:?}"));
        }
    }
    findings
}

fn assert_bounded_and_clean(label: &str, game: &Game, rollovers: &[Rollover]) {
    for rollover in rollovers {
        eprintln!(
            "{label}: season {} ended after {} days on {}; summary without own division: {}; ladders {:?}",
            rollover.season,
            rollover.days,
            rollover.date,
            rollover.without_user_division,
            rollover.ladders
        );
        assert!(rollover.without_user_division, "{label}: {rollover:?}");
        assert!(
            rollover.days <= MAX_DAYS,
            "{label}: season {} took {} days",
            rollover.season,
            rollover.days
        );
    }
    let duplicates = duplicate_payouts(game);
    assert!(duplicates.is_empty(), "{label}: {}", duplicates.join("\n"));
    let archive = archive_findings(game);
    assert!(archive.is_empty(), "{label}: {}", archive.join("\n"));
    let ids = fixture_ids_unique(game);
    assert!(ids.is_empty(), "{label}: {}", ids.join("\n"));
}

/// Given a manager employed until a day on which Portugal and Argentina have already been renewed
///       on their own calendars and England has not, who is then dismissed,
/// When three seasons are played through the daily turn and the rollover,
/// Then each season ends in bounded time, no club is paid twice for a season, every edition is
///      archived once and in sequence, and the manager's record is untouched.
#[test]
fn a_dismissed_manager_in_a_world_of_staggered_ladders_sees_three_bounded_seasons() {
    let mut game = WorldSpec::gate(3).build().expect("the world builds");
    employed_for(&mut game, EMPLOYED_DAYS);
    dismiss(&mut game);
    let (reputation, history) = (game.manager.reputation, game.manager.career_history.len());
    let rollovers = play_leagueless_seasons(&mut game, ROLLOVERS);
    assert_bounded_and_clean("dismissed", &game, &rollovers);
    assert_eq!(game.manager.reputation, reputation);
    assert_eq!(game.manager.career_history.len(), history);
    assert!(game.manager.team_id.is_none());
}

/// Given the same world and a manager stranded at a club no league lists,
/// When three seasons are played,
/// Then the same holds, and the manager is where they were put.
#[test]
fn a_stranded_manager_in_a_world_of_staggered_ladders_sees_three_bounded_seasons() {
    let mut game = WorldSpec::gate(3).build().expect("the world builds");
    employed_for(&mut game, EMPLOYED_DAYS);
    let club = add_leagueless_club(&mut game);
    strand_manager_at(&mut game, &club);
    let rollovers = play_leagueless_seasons(&mut game, ROLLOVERS);
    assert_bounded_and_clean("stranded", &game, &rollovers);
    assert_eq!(game.manager.team_id.as_deref(), Some(club.as_str()));
}

/// Given a manager dismissed on the very first day (every ladder still at its opening state),
/// When three seasons are played,
/// Then the same holds.
#[test]
fn a_manager_unemployed_from_the_first_day_sees_three_bounded_seasons() {
    let mut game = WorldSpec::gate(5).build().expect("the world builds");
    dismiss(&mut game);
    let rollovers = play_leagueless_seasons(&mut game, ROLLOVERS);
    assert_bounded_and_clean("day-one", &game, &rollovers);
}

/// Given a manager dismissed on the first day and a run to a date two years away,
/// When the existing fast-forward plays it with the target-date policy,
/// Then it crosses the rollovers by itself, every summary says there was no division of the
///      manager's own, the run is never reported as a dismissal, and the date is reached.
#[test]
fn an_unemployed_run_to_a_date_crosses_the_rollovers_without_reporting_a_firing() {
    use ofm_core::fast_forward::{FastForwardRequest, InterruptPolicy, StopReason, run};
    let mut game = WorldSpec::gate(5).build().expect("the world builds");
    dismiss(&mut game);
    let start = game.clock.current_date.date_naive();
    let target = (start + chrono::Duration::days(700))
        .format("%Y-%m-%d")
        .to_string();
    let summary = run(
        &mut game,
        &FastForwardRequest {
            target_date: target,
            policy: InterruptPolicy::ToTargetDate,
        },
        &mut |_| Vec::new(),
        &mut |_| {},
    )
    .expect("the run is accepted");
    assert_eq!(summary.stop, StopReason::TargetReached);
    assert!(
        summary.season_summaries.len() >= 2,
        "two years should cross at least two rollovers: {}",
        summary.season_summaries.len()
    );
    assert!(
        summary
            .season_summaries
            .iter()
            .all(|s| s.without_user_division),
        "an unemployed manager's rollover must carry no table of theirs"
    );
    assert!(game.manager.team_id.is_none());
    assert!(duplicate_payouts(&game).is_empty());
    assert!(archive_findings(&game).is_empty());
}

/// Given the same manager and a run that stops for decisions,
/// When the season is over,
/// Then the run stops there with `SeasonComplete`, between days and without having rolled the
///      season over, so the player reads its summary; resuming after the rollover goes on.
#[test]
fn an_unemployed_run_for_decisions_stops_at_the_season_end_and_resumes() {
    use ofm_core::fast_forward::{FastForwardRequest, InterruptPolicy, StopReason, run};
    let mut game = WorldSpec::gate(5).build().expect("the world builds");
    dismiss(&mut game);
    let start = game.clock.current_date.date_naive();
    let request = |days: i64| FastForwardRequest {
        target_date: (game_date(&start, days)).format("%Y-%m-%d").to_string(),
        policy: InterruptPolicy::StopForDecisions,
    };
    // An unemployed manager is offered jobs on the way, and each one is a stop; the run is
    // resumed past them (the player has seen the offer) until the season is over.
    let mut stops = Vec::new();
    let first = loop {
        let summary = run(&mut game, &request(700), &mut |_| Vec::new(), &mut |_| {})
            .expect("the run is accepted");
        match &summary.stop {
            StopReason::Decisions { decisions } => {
                assert!(
                    decisions
                        .iter()
                        .all(|d| d.kind == ofm_core::fast_forward::DecisionKind::JobOffer),
                    "an unemployed run stops only for job offers: {decisions:?}"
                );
                stops.push("job offer");
                assert!(stops.len() < 60, "the run never reached the season end");
            }
            _ => break summary,
        }
    };
    eprintln!(
        "stopped for {} job offer(s) before the season ended",
        stops.len()
    );
    assert_eq!(first.stop, StopReason::SeasonComplete);
    assert!(
        end_of_season::is_season_complete(&game),
        "it stopped when the season was over"
    );
    assert!(
        first.season_summaries.is_empty(),
        "the player's rollover was not taken for them"
    );
    end_of_season::advance_to_next_season(&mut game).expect("the player rolls it over");
    let resume_from = game.clock.current_date.date_naive();
    let target = (resume_from + chrono::Duration::days(30))
        .format("%Y-%m-%d")
        .to_string();
    let mut offers_met = 0;
    let resumed = loop {
        let summary = run(
            &mut game,
            &FastForwardRequest {
                target_date: target.clone(),
                policy: InterruptPolicy::StopForDecisions,
            },
            &mut |_| Vec::new(),
            &mut |_| {},
        )
        .expect("the run is accepted");
        match summary.stop {
            StopReason::Decisions { .. } => {
                offers_met += 1;
                assert!(offers_met < 20, "job offers kept stopping the run");
            }
            _ => break summary,
        }
    };
    assert_eq!(resumed.stop, StopReason::TargetReached);
}

fn game_date(start: &chrono::NaiveDate, days: i64) -> chrono::NaiveDate {
    *start + chrono::Duration::days(days)
}

/// One ladder tier's edition as the calendar holds it: the competition, its season label and the
/// first and last date of its league fixtures.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Window {
    id: String,
    season: u32,
    first: String,
    last: String,
}

fn ladder_windows(game: &Game) -> Vec<Window> {
    let mut windows: Vec<Window> = ladder_tables(game)
        .filter_map(|c| {
            let dates: Vec<&String> = c
                .fixtures
                .iter()
                .filter(|f| f.counts_for_league_standings())
                .map(|f| &f.date)
                .collect();
            Some(Window {
                id: c.id.clone(),
                season: c.season,
                first: (*dates.iter().min()?).clone(),
                last: (*dates.iter().max()?).clone(),
            })
        })
        .collect();
    windows.sort_by(|a, b| a.id.cmp(&b.id));
    windows
}

fn print_windows(label: &str, stage: &str, game: &Game) {
    for window in ladder_windows(game) {
        eprintln!(
            "CAL {label} | {stage} | {} season {} | {} .. {}",
            window.id, window.season, window.first, window.last
        );
    }
}

/// What each ladder edition looked like after each rollover of a trajectory.
type Trajectory = Vec<(String, Vec<Window>)>;

/// Three rollovers of a manager who is dismissed after [`EMPLOYED_DAYS`] days.
fn dismissed_trajectory() -> (Game, Trajectory) {
    let mut game = WorldSpec::gate(3).build().expect("the world builds");
    employed_for(&mut game, EMPLOYED_DAYS);
    dismiss(&mut game);
    let mut trajectory = Vec::new();
    for n in 1..=ROLLOVERS {
        let rollover = if n == 1 {
            play_leagueless_seasons(&mut game, 1).remove(0)
        } else {
            play_leagueless_season(&mut game)
        };
        eprintln!("CAL dismissed | rollover{n} on {}", rollover.date);
        print_windows("dismissed", &format!("rollover{n}"), &game);
        trajectory.push((format!("rollover{n}"), ladder_windows(&game)));
    }
    (game, trajectory)
}

/// The matched run: the same world and seed, the manager kept in post for the same three seasons.
fn employed_trajectory() -> Trajectory {
    let mut game = WorldSpec::gate(3).build().expect("the world builds");
    employed_for(&mut game, EMPLOYED_DAYS);
    let options = RunOptions::seasons(1);
    let mut trajectory = Vec::new();
    let mut day = EMPLOYED_DAYS;
    for season in 1..=ROLLOVERS {
        while !end_of_season::is_season_complete(&game) {
            day += 1;
            play_day(&mut game, options, season, day, &mut Quiet).expect("a day plays");
        }
        season_harness::driver::roll_season_over(&mut game, options, season, &mut Quiet)
            .expect("the rollover runs");
        eprintln!(
            "CAL employed | rollover{season} on {}",
            game.clock.current_date.format("%Y-%m-%d")
        );
        print_windows("employed", &format!("rollover{season}"), &game);
        trajectory.push((format!("rollover{season}"), ladder_windows(&game)));
    }
    trajectory
}

/// The month and day each ladder tier's opener was authored on: its first fixture in the world as
/// built.
fn authored_openers(game: &Game) -> BTreeMap<String, chrono::NaiveDate> {
    ladder_windows(game)
        .into_iter()
        .filter_map(|w| {
            chrono::NaiveDate::parse_from_str(&w.first, "%Y-%m-%d")
                .ok()
                .map(|date| (w.id, date))
        })
        .collect()
}

/// Days between an edition's first fixture and the authored opener in the nearest year.
fn days_off_the_authored_opener(first: &str, authored: chrono::NaiveDate) -> i64 {
    use chrono::Datelike;
    let first = chrono::NaiveDate::parse_from_str(first, "%Y-%m-%d").expect("a fixture date");
    (first.year() - 1..=first.year() + 1)
        .filter_map(|year| authored.with_year(year))
        .map(|opener| (first - opener).num_days().abs())
        .min()
        .expect("a year to compare in")
}

/// Given a manager dismissed after 200 employed days and a matched run that keeps the post,
/// When three seasons are played through the daily turn and the rollover,
/// Then every ladder edition of the dismissed run opens on its authored month and day, as the
///      employed run's does, in every rollover: a dismissal moves no calendar for good.
///
/// The drift this pins: England (August to May) was renewed from the leagueless rollover anchor in
/// October, so for the rest of the career its season ran from mid-November to August.
#[test]
fn a_dismissal_does_not_move_a_ladders_calendar_for_good() {
    let authored = authored_openers(&WorldSpec::gate(3).build().expect("the world builds"));
    let employed = employed_trajectory();
    let (_, dismissed) = dismissed_trajectory();

    assert_eq!(
        dismissed.len(),
        ROLLOVERS as usize,
        "every rollover was observed"
    );
    assert_eq!(
        employed.len(),
        dismissed.len(),
        "both runs observed the same rollovers"
    );
    let mut findings = Vec::new();
    for ((stage, dismissed_windows), (_, employed_windows)) in dismissed.iter().zip(&employed) {
        for window in dismissed_windows {
            let off = days_off_the_authored_opener(&window.first, authored[&window.id]);
            if off > 7 {
                findings.push(format!(
                    "{stage}: {} season {} opens {} ({off} days off its authored opener)",
                    window.id, window.season, window.first
                ));
            }
            let matched = employed_windows.iter().find(|w| w.id == window.id);
            if matched.map(|w| (&w.first, w.season)) != Some((&window.first, window.season)) {
                findings.push(format!(
                    "{stage}: {} is {} season {} against {:?} when the manager keeps the post",
                    window.id,
                    window.first,
                    window.season,
                    matched.map(|w| (&w.first, w.season))
                ));
            }
        }
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
}
