//! What each match engine records, on the same fixtures: shots, passes, tackles, possession,
//! cards and length, per side, and whether the per-player lines add up to the team's totals.
//!
//! ```text
//! cargo run --release -p season-harness --example match_telemetry -- [seeds] [m12-matches]
//! ```

use engine::{MatchReport, TeamStats};
use ofm_core::live_match_manager::{self, MatchMode};
use ofm_core::spatial_match_projection::{SpatialEventKind, SpatialSide};
use ofm_core::spatial_runner;
use season_harness::worlds::WorldSpec;

#[derive(Default)]
struct Sum {
    sides: f64,
    goals: f64,
    shots: f64,
    completed: f64,
    attempted: f64,
    player_attempted: f64,
    tackles: f64,
    player_tackles: f64,
    interceptions: f64,
    player_interceptions: f64,
    fouls: f64,
    yellows: f64,
    reds: f64,
    possession: f64,
    minutes: f64,
}

impl Sum {
    fn add(&mut self, report: &MatchReport, ids: &[String], stats: &TeamStats, goals: u8) {
        let players = || ids.iter().filter_map(|id| report.player_stats.get(id));
        self.sides += 1.0;
        self.goals += f64::from(goals);
        self.shots += f64::from(stats.shots);
        self.completed += f64::from(stats.passes_completed);
        self.attempted += f64::from(stats.passes_completed + stats.passes_intercepted);
        self.player_attempted += players()
            .map(|p| f64::from(p.passes_attempted))
            .sum::<f64>();
        self.tackles += f64::from(stats.tackles);
        self.player_tackles += players().map(|p| f64::from(p.tackles_won)).sum::<f64>();
        self.interceptions += f64::from(stats.interceptions);
        self.player_interceptions += players().map(|p| f64::from(p.interceptions)).sum::<f64>();
        self.fouls += f64::from(stats.fouls);
        self.yellows += f64::from(stats.yellow_cards);
        self.reds += f64::from(stats.red_cards);
        self.minutes += f64::from(report.total_minutes);
    }

    fn print(&self, label: &str) {
        let per = |v: f64| v / self.sides.max(1.0);
        println!(
            "{label}: sides {} | goals {:.2} shots {:.1} | passes {:.1}/{:.1} (players {:.1}) | \
             tackles {:.1} (players {:.1}) | interceptions {:.1} (players {:.1}) | fouls {:.1} \
             yellows {:.2} reds {:.3} | possession {:.1} | minutes {:.1}",
            self.sides,
            per(self.goals),
            per(self.shots),
            per(self.completed),
            per(self.attempted),
            per(self.player_attempted),
            per(self.tackles),
            per(self.player_tackles),
            per(self.interceptions),
            per(self.player_interceptions),
            per(self.fouls),
            per(self.yellows),
            per(self.reds),
            per(self.possession),
            per(self.minutes),
        );
    }
}

fn record(sum: &mut Sum, report: &MatchReport, home: &[String], away: &[String]) {
    sum.add(report, home, &report.home_stats, report.home_goals);
    sum.add(report, away, &report.away_stats, report.away_goals);
    sum.possession += 100.0;
}

fn squad(game: &ofm_core::game::Game, team: &str) -> Vec<String> {
    game.players
        .iter()
        .filter(|p| p.team_id.as_deref() == Some(team))
        .map(|p| p.id.clone())
        .collect()
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().collect();
    let seeds: u64 = args.get(1).and_then(|a| a.parse().ok()).unwrap_or(4);
    let m12_matches: usize = args.get(2).and_then(|a| a.parse().ok()).unwrap_or(12);
    let (mut classic, mut m12) = (Sum::default(), Sum::default());
    let mut m12_events = (0.0, 0.0, 0.0);
    let mut m12_done = 0;
    for seed in 1..=seeds {
        let game = WorldSpec::gate(seed).build()?;
        let league = game.league.as_ref().ok_or("no league")?;
        for index in 0..league.fixtures.len().min(10) {
            let fixture = &league.fixtures[index];
            let (home, away) = (
                squad(&game, &fixture.home_team_id),
                squad(&game, &fixture.away_team_id),
            );
            let mut session =
                live_match_manager::create_live_match(&game, index, MatchMode::Instant, false)?;
            session.user_side = None;
            session.run_to_completion();
            record(
                &mut classic,
                &session.match_state.into_report(),
                &home,
                &away,
            );
            if m12_done < m12_matches {
                m12_done += 1;
                let report = spatial_runner::build_fixture_report(&game, index)
                    .map_err(|e| e.to_string())?;
                record(&mut m12, &report, &home, &away);
                let adapted = live_match_manager::adapt_spatial_fixture(&game, index)?;
                let decoded = spatial_runner::simulate(&adapted).map_err(|e| e.to_string())?;
                for event in &decoded.result.events {
                    let side = if event.side == SpatialSide::Home {
                        1.0
                    } else {
                        1.0
                    };
                    match event.kind {
                        SpatialEventKind::PassCompleted { .. }
                        | SpatialEventKind::PassFailed { .. } => m12_events.0 += side,
                        SpatialEventKind::Tackle { .. } => m12_events.1 += side,
                        SpatialEventKind::Interception { .. } => m12_events.2 += side,
                        _ => {}
                    }
                }
            }
        }
    }
    classic.print("classic");
    m12.print("m12");
    let sides = m12.sides.max(1.0);
    println!(
        "m12 events per side: pass {:.1} tackle {:.1} interception {:.1}",
        m12_events.0 / sides,
        m12_events.1 / sides,
        m12_events.2 / sides
    );
    Ok(())
}
