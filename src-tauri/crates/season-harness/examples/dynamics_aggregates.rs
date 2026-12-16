//! DYNAMICS27 study 2: the aggregate football of whole career seasons, one JSON line per season.
//! Uses only what the pre-mission build also has, so the same file is compiled in both and the two
//! are compared seed by seed (see `docs/validation/squad-dynamics-protocol.md`).
//!
//! ```text
//! cargo run --release -p season-harness --example dynamics_aggregates -- <seed> <seasons> [fm24 club]
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use domain::league::{CompetitionFormat, FixtureCompetition, League};
use domain::player::SquadRole;
use ofm_core::game::Game;
use season_harness::driver::{RunOptions, SeasonObserver, run_seasons};
use season_harness::invariants::Invariants;
use season_harness::worlds::WorldSpec;
use serde_json::json;

struct Watch {
    invariants: Invariants,
    started: Instant,
}

#[derive(Default)]
struct Totals {
    matches: u32,
    goals: u32,
    home_wins: u32,
    draws: u32,
    by_three: u32,
    shots: u32,
    yellows: u32,
    dismissals: u32,
    injuries: u32,
}

fn club_competition(c: &League) -> bool {
    c.fixtures.iter().any(|f| {
        matches!(
            f.competition,
            FixtureCompetition::League
                | FixtureCompetition::Cup
                | FixtureCompetition::ContinentalClub
        )
    })
}

fn totals(game: &Game) -> Totals {
    let mut t = Totals::default();
    for competition in game.competitions.iter().filter(|c| club_competition(c)) {
        for fixture in competition.fixtures.iter().filter(|f| f.is_competitive()) {
            let Some(result) = fixture.result.as_ref() else {
                continue;
            };
            let Some(report) = result.report.as_ref() else {
                continue;
            };
            let (home, away) = (result.home_goals, result.away_goals);
            t.matches += 1;
            t.goals += u32::from(home) + u32::from(away);
            t.home_wins += u32::from(home > away);
            t.draws += u32::from(home == away);
            t.by_three += u32::from(home.abs_diff(away) >= 3);
            t.shots += u32::from(report.home_stats.shots) + u32::from(report.away_stats.shots);
            let mut sent_off = BTreeSet::new();
            for event in &report.events {
                match event.event_type.as_str() {
                    "YellowCard" => t.yellows += 1,
                    "SecondYellow" => {
                        t.yellows += 1;
                        sent_off.insert((event.player_id.clone(), event.side.clone()));
                    }
                    "RedCard" => {
                        sent_off.insert((event.player_id.clone(), event.side.clone()));
                    }
                    "Injury" => t.injuries += 1,
                    _ => {}
                }
            }
            t.dismissals += sent_off.len() as u32;
        }
    }
    t
}

/// The standard deviation of the points of each league table of ten or more, and their mean.
fn points_spread(game: &Game) -> (f64, f64, f64) {
    let (mut sds, mut tops, mut bottoms) = (Vec::new(), Vec::new(), Vec::new());
    for competition in game
        .competitions
        .iter()
        .filter(|c| c.rules.format == CompetitionFormat::LeagueTable && c.standings.len() >= 10)
    {
        let points: Vec<f64> = competition
            .standings
            .iter()
            .filter(|s| s.played > 0)
            .map(|s| f64::from(s.points))
            .collect();
        if points.len() < 10 {
            continue;
        }
        let mean = points.iter().sum::<f64>() / points.len() as f64;
        let var = points.iter().map(|p| (p - mean).powi(2)).sum::<f64>() / points.len() as f64;
        sds.push(var.sqrt());
        tops.push(points.iter().copied().fold(0.0, f64::max));
        bottoms.push(points.iter().copied().fold(f64::MAX, f64::min));
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len().max(1) as f64;
    (mean(&sds), mean(&tops), mean(&bottoms))
}

fn morale_shares(game: &Game) -> BTreeMap<&'static str, f64> {
    let clubs: BTreeSet<&str> = game
        .competitions
        .iter()
        .filter(|c| club_competition(c))
        .flat_map(|c| c.participant_ids.iter().map(String::as_str))
        .collect();
    let morale: Vec<u8> = game
        .players
        .iter()
        .filter(|p| {
            !p.retired
                && p.squad_role == SquadRole::Senior
                && p.team_id.as_deref().is_some_and(|t| clubs.contains(t))
        })
        .map(|p| p.morale)
        .collect();
    let n = morale.len().max(1) as f64;
    BTreeMap::from([
        (
            "high",
            morale.iter().filter(|m| **m > 80).count() as f64 / n,
        ),
        ("low", morale.iter().filter(|m| **m < 45).count() as f64 / n),
        (
            "mean",
            morale.iter().map(|m| f64::from(*m)).sum::<f64>() / n,
        ),
    ])
}

impl SeasonObserver for Watch {
    fn on_day_end(&mut self, game: &Game, season: u32, day: u32) {
        self.invariants.on_day_end(game, season, day);
    }

    fn on_stats_captured(&mut self, stats: &domain::stats::StatsState) {
        self.invariants.on_stats_captured(stats);
    }

    fn on_before_rollover(&mut self, game: &Game, season: u32) {
        self.invariants.on_before_rollover(game, season);
        let t = totals(game);
        let (sd, top, bottom) = points_spread(game);
        let morale = morale_shares(game);
        let per = |v: u32| f64::from(v) / f64::from(t.matches.max(1));
        println!(
            "{}",
            json!({
                "season": season,
                "matches": t.matches,
                "goals": per(t.goals),
                "home": per(t.home_wins),
                "draw": per(t.draws),
                "by_three": per(t.by_three),
                "shots": per(t.shots),
                "yellows": per(t.yellows),
                "dismissals": per(t.dismissals),
                "injuries": per(t.injuries),
                "points_sd": sd,
                "points_top": top,
                "points_bottom": bottom,
                "morale_high": morale["high"],
                "morale_low": morale["low"],
                "morale_mean": morale["mean"],
                "elapsed_seconds": self.started.elapsed().as_secs_f64(),
            })
        );
    }

    fn on_season_end(
        &mut self,
        game: &Game,
        summary: &ofm_core::end_of_season::EndOfSeasonSummary,
        season: u32,
    ) {
        self.invariants.on_season_end(game, summary, season);
    }
}

fn main() {
    let arg = |n: usize, default: u64| {
        std::env::args()
            .nth(n)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let (seed, seasons) = (arg(1, 1), arg(2, 3) as u32);
    // A third argument names a club of the installed FM24 world (`APFM_WORLD_JSON`) to manage.
    let mut game = match std::env::args().nth(3) {
        Some(club) => {
            let world = season_harness::fm24::world_path_from_env().expect("APFM_WORLD_JSON");
            season_harness::fm24::build_fm24_career(&world, &club, seed).expect("fm24 career")
        }
        None => WorldSpec::gate(seed).build().expect("the world builds"),
    };
    let mut watch = Watch {
        invariants: Invariants::new(&game),
        started: Instant::now(),
    };
    run_seasons(&mut game, RunOptions::seasons(seasons), &mut watch).expect("the seasons play");
    println!(
        "{}",
        json!({"seed": seed, "invariants_clean": watch.invariants.is_clean(),
               "invariants_report": watch.invariants.report()})
    );
}
