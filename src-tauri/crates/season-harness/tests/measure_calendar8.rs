//! CALENDAR8 §B6: how far league fixtures are moved from the date they were generated for, per
//! domestic division and season, and what that cost the calendar.
//!
//! Measurement only, `#[ignore]`d, release mode, the FM24 world named by `APFM_WORLD_JSON`:
//!
//! `APFM_WORLD_JSON=… APFM_SEEDS=1,2,3 APFM_SEASONS=3 cargo test --release -p season-harness --test
//! measure_calendar8 -- --ignored --nocapture`
//!
//! Per season and league it prints (one `CAL8` line): the fixtures, how many were rescheduled (and
//! the share), the median, 90th, 95th percentile and maximum postponement in days among the moved,
//! how many were delayed 14, 30 and 50 days or more, the longest displacement cascade (fixtures
//! linked because one landed inside the rest window of another's generated date) and how many
//! cascades reach three, the pairs of one club's matches closer than the rest rule, the league's
//! last match against its generated last match, the weekdays of every match and of the moved ones,
//! and any league fixture that was lost or never played. A `CAL8_PLANNER` line gives the calendar
//! planner's own runtime and failures for the season. `CAL8_TOTAL` sums a seed's seasons.
//!
//! It uses nothing but the game's public state, so the same file measures any version of the
//! scheduler: build it in a worktree of the commit to be measured.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use domain::league::{Fixture, FixtureCompetition, FixtureStatus};
use ofm_core::calendar_booking::MIN_GAP_DAYS;
use ofm_core::game::Game;
use season_harness::calendar::CalendarStudy;
use season_harness::driver::{RunOptions, SeasonObserver, run_seasons};
use season_harness::fm24::{build_fm24_career, world_path_from_env};

const LENS: &str = "fm-c-501";

struct Study {
    seed: u64,
    study: CalendarStudy,
    planner_base: (u64, u64, u64),
    totals: Totals,
}

#[derive(Default)]
struct Totals {
    fixtures: usize,
    moved: usize,
    over14: usize,
    over30: usize,
    over50: usize,
    max: i64,
    lost: usize,
    rest_pairs: usize,
}

fn date_of(fixture: &Fixture) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&fixture.date, "%Y-%m-%d").ok()
}

fn percentile(sorted: &[i64], p: f64) -> i64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

/// Union-find over indices, for the cascades.
struct Groups(Vec<usize>);

impl Groups {
    fn new(n: usize) -> Self {
        Self((0..n).collect())
    }
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a] = b;
        }
    }
}

/// Pairs of one club's consecutive matches (any competition but the national teams') closer than the
/// rest rule, in the calendar as it stands.
fn rest_violations(game: &Game) -> usize {
    let mut by_club: HashMap<&str, Vec<NaiveDate>> = HashMap::new();
    for competition in &game.competitions {
        for fixture in &competition.fixtures {
            if fixture.competition == FixtureCompetition::InternationalNation {
                continue;
            }
            let Some(date) = date_of(fixture) else {
                continue;
            };
            for club in [&fixture.home_team_id, &fixture.away_team_id] {
                by_club.entry(club.as_str()).or_default().push(date);
            }
        }
    }
    by_club
        .values_mut()
        .map(|dates| {
            dates.sort_unstable();
            dates
                .windows(2)
                .filter(|pair| (pair[1] - pair[0]).num_days() < MIN_GAP_DAYS)
                .count()
        })
        .sum()
}

fn weekdays(dates: impl Iterator<Item = NaiveDate>) -> [usize; 7] {
    let mut counts = [0; 7];
    for date in dates {
        counts[date.weekday().num_days_from_monday() as usize] += 1;
    }
    counts
}

impl SeasonObserver for Study {
    fn on_before_rollover(&mut self, game: &Game, season: u32) {
        let planned: BTreeMap<&str, NaiveDate> = self.study.generated_dates().into_iter().collect();
        let rest_pairs = rest_violations(game);
        self.totals.rest_pairs += rest_pairs;
        for competition in &game.competitions {
            if competition
                .fixtures
                .iter()
                .all(|f| f.competition != FixtureCompetition::League)
            {
                continue;
            }
            let rows: Vec<(&Fixture, NaiveDate, NaiveDate)> = competition
                .fixtures
                .iter()
                .filter(|f| f.competition == FixtureCompetition::League)
                .filter_map(|f| Some((f, *planned.get(f.id.as_str())?, date_of(f)?)))
                .collect();
            if rows.is_empty() {
                continue;
            }
            let mut moved: Vec<i64> = rows
                .iter()
                .map(|(_, generated, actual)| (*actual - *generated).num_days())
                .filter(|delay| *delay != 0)
                .collect();
            moved.sort_unstable();
            let over = |days: i64| moved.iter().filter(|d| **d >= days).count();
            // A cascade: moved fixtures of one club where one landed inside the rest window of the
            // other's generated date.
            let moved_rows: Vec<&(&Fixture, NaiveDate, NaiveDate)> =
                rows.iter().filter(|(_, g, a)| g != a).collect();
            let mut groups = Groups::new(moved_rows.len());
            let mut by_club: HashMap<&str, Vec<usize>> = HashMap::new();
            for (index, (fixture, _, _)) in moved_rows.iter().map(|r| &**r).enumerate() {
                for club in [&fixture.home_team_id, &fixture.away_team_id] {
                    by_club.entry(club.as_str()).or_default().push(index);
                }
            }
            for indices in by_club.values() {
                for (i, &a) in indices.iter().enumerate() {
                    for &b in &indices[i + 1..] {
                        let (_, ga, aa) = *moved_rows[a];
                        let (_, gb, ab) = *moved_rows[b];
                        if (aa - gb).num_days().abs() < MIN_GAP_DAYS
                            || (ab - ga).num_days().abs() < MIN_GAP_DAYS
                        {
                            groups.join(a, b);
                        }
                    }
                }
            }
            let mut sizes: HashMap<usize, usize> = HashMap::new();
            for index in 0..moved_rows.len() {
                let root = groups.find(index);
                *sizes.entry(root).or_default() += 1;
            }
            let longest_cascade = sizes.values().copied().max().unwrap_or(0);
            let cascades_of_three = sizes.values().filter(|n| **n >= 3).count();
            let lost = rows
                .iter()
                .filter(|(f, _, _)| f.status != FixtureStatus::Completed)
                .count()
                + planned
                    .iter()
                    .filter(|(id, _)| {
                        competition.fixtures.iter().all(|f| f.id.as_str() != **id)
                            && self.study.competition_of(id) == Some(competition.id.as_str())
                    })
                    .count();
            let last_played = rows.iter().map(|(_, _, a)| *a).max();
            let last_generated = rows.iter().map(|(_, g, _)| *g).max();
            println!(
                "CAL8 seed {} season {season} {} {}: fixtures {} rescheduled {} ({:.1}%) | delay days median {} p90 {} p95 {} max {} | >=14d {} >=30d {} >=50d {} | longest cascade {longest_cascade} cascades>=3 {cascades_of_three} | not completed or lost {lost} | last match {} (generated {}) | weekdays all {:?} moved {:?}",
                self.seed,
                competition.id,
                competition.name,
                rows.len(),
                moved.len(),
                100.0 * moved.len() as f64 / rows.len() as f64,
                percentile(&moved, 0.5),
                percentile(&moved, 0.9),
                percentile(&moved, 0.95),
                moved.last().copied().unwrap_or(0),
                over(14),
                over(30),
                over(50),
                last_played.map_or("-".into(), |d| d.to_string()),
                last_generated.map_or("-".into(), |d| d.to_string()),
                weekdays(rows.iter().map(|(_, _, a)| *a)),
                weekdays(rows.iter().filter(|(_, g, a)| g != a).map(|(_, _, a)| *a)),
            );
            self.totals.fixtures += rows.len();
            self.totals.moved += moved.len();
            self.totals.over14 += over(14);
            self.totals.over30 += over(30);
            self.totals.over50 += over(50);
            self.totals.max = self.totals.max.max(moved.last().copied().unwrap_or(0));
            self.totals.lost += lost;
        }
        let stats = ofm_core::calendar_reconcile::planner_stats();
        println!(
            "CAL8_PLANNER seed {} season {season}: plans {} planner time {:.3}s failures {} | pairs of one club's matches closer than {MIN_GAP_DAYS} days {rest_pairs}",
            self.seed,
            stats.plans - self.planner_base.0,
            (stats.nanos - self.planner_base.1) as f64 / 1e9,
            stats.failures - self.planner_base.2,
        );
        self.planner_base = (stats.plans, stats.nanos, stats.failures);
    }

    fn on_season_end(
        &mut self,
        game: &Game,
        _summary: &ofm_core::end_of_season::EndOfSeasonSummary,
        _season: u32,
    ) {
        // The next season's fixtures exist now, generated and not yet moved.
        self.study = CalendarStudy::new(game);
    }
}

#[test]
#[ignore = "measurement: CALENDAR8 section B6 over the FM24 world"]
fn calendar8_per_league_and_season() {
    let Some(path) = world_path_from_env() else {
        println!("SKIPPED: APFM_WORLD_JSON is not set");
        return;
    };
    let seeds: Vec<u64> = std::env::var("APFM_SEEDS")
        .unwrap_or_else(|_| "1,2,3".to_string())
        .split(',')
        .filter_map(|s| s.trim().parse().ok())
        .collect();
    let seasons: u32 = std::env::var("APFM_SEASONS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(3);
    // GAMEPLAY9 A4: `APFM_LEGACY_CUP_PREDICTION=1` dates the undrawn cup rounds by the rule before
    // the correction, so one binary measures both.
    ofm_core::calendar_reconcile::set_legacy_cup_prediction(
        std::env::var_os("APFM_LEGACY_CUP_PREDICTION").is_some(),
    );
    for seed in seeds {
        let mut game = build_fm24_career(&path, LENS, seed).expect("the career builds");
        let stats = ofm_core::calendar_reconcile::planner_stats();
        let mut study = Study {
            seed,
            study: CalendarStudy::new(&game),
            planner_base: (stats.plans, stats.nanos, stats.failures),
            totals: Totals::default(),
        };
        run_seasons(&mut game, RunOptions::seasons(seasons), &mut study).expect("seasons play");
        let t = &study.totals;
        println!(
            "CAL8_TOTAL seed {seed}: league fixtures {} rescheduled {} >=14d {} >=30d {} >=50d {} max {} not completed or lost {} rest-rule pairs {}",
            t.fixtures, t.moved, t.over14, t.over30, t.over50, t.max, t.lost, t.rest_pairs
        );
    }
}
